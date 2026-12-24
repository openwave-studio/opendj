//! `opendj plugins check`: every scanned plug-in through loading, playing,
//! and saving and reloading its sound, with a table of what happened.
//!
//! Each plug-in runs in helpers of its own, as it does in the app, and
//! every wait has a limit: a plug-in that crashes, hangs or waits for an
//! answer in a window ends its own row and nothing else. No plug-in
//! window is opened, and nothing of the user's is written.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

use crate::{spawn, Connection, Helper, Midi, Options, Outcome, Plugin, Transport};

const RATE: u32 = 48_000;
const FRAMES: usize = 256;
/// Silence before the test signal, so a plug-in's delay can be told.
const LEAD: usize = RATE as usize / 10;
/// The test signal: two seconds of noise for an effect, a held note for
/// an instrument.
const SOUND: usize = 2 * RATE as usize;
/// What rings on after it.
const TAIL: usize = RATE as usize;
/// How long one block may take. Offline, so generous: a first block can
/// load samples.
const BLOCK: Duration = Duration::from_secs(5);
/// Blocks that may come late before the plug-in counts as hung.
const LATE_LIMIT: u32 = 3;
/// Louder than this (+24 dBFS) is a fault, not a sound.
const TOO_LOUD: f32 = 15.85;
/// Quieter than this (-90 dBFS) is silence.
const SILENT: f32 = 3.2e-5;
/// How far apart two renders may be and still count as the same.
const SAME: f32 = 1e-4;
/// How far the output is looked for behind the input.
const MAX_LAG: usize = 8_192;

/// One plug-in of the scan list.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub name: String,
    pub vendor: String,
    /// "CLAP", "VST3" or "AU".
    pub format: &'static str,
    pub plugin: Plugin,
    pub instrument: bool,
}

/// The plug-ins a scan list (`audio-plugins.json`) holds, by name. Pure
/// Data patches aren't in it.
pub fn targets(list: &Value) -> Vec<Target> {
    let mut out = Vec::new();
    let rows = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let target = |d: &Value, format: &'static str, plugin: Plugin| {
        let s = |k: &str| d[k].as_str().unwrap_or_default().to_string();
        Target {
            name: s("name"),
            vendor: s("vendor"),
            format,
            plugin,
            instrument: d["features"]
                .as_array()
                .is_some_and(|a| a.iter().any(|f| f.as_str() == Some("instrument"))),
        }
    };
    for f in rows(&list["files"]) {
        let Some(file) = f["path"].as_str().map(PathBuf::from) else {
            continue;
        };
        let vst3 = crate::client::is_vst3(&file);
        for d in rows(&f["found"]) {
            let Some(id) = d["id"].as_str().map(String::from) else {
                continue;
            };
            let file = file.clone();
            out.push(if vst3 {
                target(&d, "VST3", Plugin::Vst3 { file, id })
            } else {
                target(&d, "CLAP", Plugin::Clap { file, id })
            });
        }
    }
    for d in rows(&list["audio_units"]) {
        if let Some(id) = d["id"].as_str() {
            out.push(target(&d, "AU", Plugin::Au { id: id.into() }));
        }
    }
    out.sort_by_key(|t| (t.name.to_lowercase(), t.format));
    out
}

/// How a step ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Pass,
    /// Passed, with something worth knowing.
    Note(String),
    Fail(String),
    TimedOut,
    Crashed,
    /// An earlier step failed.
    Skipped,
}

impl Step {
    pub fn ok(&self) -> bool {
        matches!(self, Step::Pass | Step::Note(_))
    }

    fn word(&self) -> String {
        match self {
            Step::Pass => "pass".into(),
            Step::Note(n) => format!("pass ({n})"),
            Step::Fail(why) => format!("FAIL: {why}"),
            Step::TimedOut => "TIMED OUT".into(),
            Step::Crashed => "CRASHED".into(),
            Step::Skipped => "-".into(),
        }
    }
}

/// One plug-in's results.
#[derive(Clone, Debug)]
pub struct Row {
    pub target: Target,
    pub load: Step,
    pub play: Step,
    /// Its sound saved, loaded into a fresh helper and played again.
    pub reload: Step,
    pub params: usize,
    /// Frames of delay the plug-in reports.
    pub latency: u32,
    /// Frames its output lies behind its input, where that can be told
    /// (an effect whose output still resembles its input).
    pub measured: Option<usize>,
    /// The helper's last lines, when a step failed.
    pub log: Vec<String>,
}

impl Row {
    pub fn ok(&self) -> bool {
        self.load.ok() && self.play.ok() && self.reload.ok()
    }
}

/// The test signal for an effect: silence, then steady noise at -12 dBFS,
/// the same every time.
fn noise() -> Vec<f32> {
    let mut seed = 0x2545_f491u32;
    (0..LEAD + SOUND + TAIL)
        .map(|i| {
            if (LEAD..LEAD + SOUND).contains(&i) {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((seed >> 8) as f32 / 8_388_608.0 - 1.0) * 0.25
            } else {
                0.0
            }
        })
        .collect()
}

enum Played {
    Sound(Vec<f32>),
    TimedOut,
    Crashed,
}

/// Plays the test through the plug-in; the left channel comes back.
fn play(conn: &mut Connection, instrument: bool) -> Played {
    let input = if instrument {
        vec![0.0; LEAD + SOUND + TAIL]
    } else {
        noise()
    };
    let mut out = vec![0.0f32; input.len()];
    let mut right = vec![0.0f32; FRAMES];
    let mut late = 0;
    let mut at = 0;
    while at < input.len() {
        let n = FRAMES.min(input.len() - at);
        let block = &input[at..at + n];
        let mut events = Vec::new();
        if instrument {
            if (at..at + n).contains(&LEAD) {
                events.push(Midi::note_on((LEAD - at) as u32, 0, 60, 100));
            }
            let off = LEAD + SOUND / 2;
            if (at..at + n).contains(&off) {
                events.push(Midi {
                    frame: (off - at) as u32,
                    data: [0x80, 60, 0],
                });
            }
        }
        let transport = Transport {
            bpm: 120.0,
            beat: at as f64 / RATE as f64 * 2.0,
            playing: true,
        };
        let outcome = conn.process_events(
            [block, block],
            [&mut out[at..at + n], &mut right[..n]],
            transport,
            &events,
            BLOCK,
        );
        match outcome {
            Outcome::Wet => late = 0,
            Outcome::Gone => return Played::Crashed,
            Outcome::Late | Outcome::Busy => {
                late += 1;
                if late >= LATE_LIMIT {
                    return Played::TimedOut;
                }
                // A late block came back dry: not the plug-in's sound.
                out[at..at + n].fill(0.0);
            }
        }
        at += n;
    }
    Played::Sound(out)
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

/// Judges a render: broken numbers, a fault's loudness, or an instrument
/// that makes no sound.
fn judge(sound: &[f32], instrument: bool) -> Step {
    if sound.iter().any(|s| !s.is_finite()) {
        return Step::Fail("not-a-number in its output".into());
    }
    let peak = peak(sound);
    if peak > TOO_LOUD {
        return Step::Fail(format!("output over +24 dBFS (peak {peak:.1})"));
    }
    if peak < SILENT {
        return if instrument {
            Step::Fail("silent on a note".into())
        } else {
            Step::Note("silent".into())
        };
    }
    Step::Pass
}

/// Frames `output` lies behind the noise that went in, when it still
/// resembles it.
fn lag(output: &[f32]) -> Option<usize> {
    let input = noise();
    let window = &input[LEAD..LEAD + RATE as usize / 4];
    let energy: f32 = window.iter().map(|s| s * s).sum();
    let mut best = (0usize, 0.0f32);
    for lag in 0..MAX_LAG {
        let out = &output[LEAD + lag..LEAD + lag + window.len()];
        let dot: f32 = window.iter().zip(out).map(|(a, b)| a * b).sum();
        let out_energy: f32 = out.iter().map(|s| s * s).sum();
        let alike = dot.abs() / (energy * out_energy).sqrt().max(1e-12);
        if alike > best.1 {
            best = (lag, alike);
        }
    }
    (best.1 > 0.5).then_some(best.0)
}

fn last_lines(helper: &Helper) -> Vec<String> {
    let all: Vec<String> = helper.messages().collect();
    all[all.len().saturating_sub(5)..].to_vec()
}

fn options(helper: &Path, target: &Target, state: Option<Vec<u8>>) -> Options {
    Options {
        helper: helper.to_path_buf(),
        plugin: target.plugin.clone(),
        sample_rate: RATE,
        max_frames: FRAMES,
        title: None,
        state,
        picks: Vec::new(),
    }
}

/// How a helper that didn't come up ended.
fn load_failure(e: &std::io::Error) -> Step {
    match e.kind() {
        std::io::ErrorKind::TimedOut => Step::TimedOut,
        std::io::ErrorKind::UnexpectedEof | std::io::ErrorKind::BrokenPipe => Step::Crashed,
        _ => Step::Fail(e.to_string()),
    }
}

/// Runs one plug-in through the steps, with `helper` (the
/// `opendj-plugin-host` binary).
pub fn check(helper: &Path, target: &Target) -> Row {
    let mut row = Row {
        target: target.clone(),
        load: Step::Skipped,
        play: Step::Skipped,
        reload: Step::Skipped,
        params: 0,
        latency: 0,
        measured: None,
        log: Vec::new(),
    };
    // Load.
    let (mut conn, mut first) = match spawn(&options(helper, target, None)) {
        Ok(started) => started,
        Err(e) => {
            row.load = load_failure(&e);
            return row;
        }
    };
    row.load = Step::Pass;
    row.params = first.info().all.len().max(first.info().params.len());
    row.latency = first.info().latency;
    // Play.
    let sound = match play(&mut conn, target.instrument) {
        Played::Sound(sound) => sound,
        Played::TimedOut => {
            row.play = Step::TimedOut;
            row.log = last_lines(&first);
            first.kill();
            return row;
        }
        Played::Crashed => {
            row.play = Step::Crashed;
            row.log = last_lines(&first);
            return row;
        }
    };
    row.play = judge(&sound, target.instrument);
    if !target.instrument {
        row.measured = lag(&sound);
    }
    if !row.play.ok() {
        row.log = last_lines(&first);
        first.kill();
        return row;
    }
    // Save, and play again from the saved sound in a fresh helper.
    let state = first.save_state();
    drop(conn);
    first.kill();
    let state = match state {
        Ok(state) => state,
        Err(e) => {
            row.reload = Step::Fail(format!("can't save its sound: {e}"));
            row.log = last_lines(&first);
            return row;
        }
    };
    let (mut conn, mut second) = match spawn(&options(helper, target, Some(state))) {
        Ok(started) => started,
        Err(e) => {
            row.reload = match load_failure(&e) {
                Step::Fail(why) => Step::Fail(format!("can't load its saved sound: {why}")),
                other => other,
            };
            return row;
        }
    };
    row.reload = match play(&mut conn, target.instrument) {
        Played::TimedOut => Step::TimedOut,
        Played::Crashed => Step::Crashed,
        Played::Sound(again) => match judge(&again, target.instrument) {
            Step::Pass | Step::Note(_) => {
                let apart = sound
                    .iter()
                    .zip(&again)
                    .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
                if peak(&sound) >= SILENT && peak(&again) < SILENT {
                    Step::Fail("silent after loading its saved sound".into())
                } else if apart > SAME {
                    // Free-running modulation and noise differ between
                    // two runs of a healthy plug-in, so this is no fault.
                    Step::Note("sounds different".into())
                } else {
                    Step::Pass
                }
            }
            fault => fault,
        },
    };
    if !row.reload.ok() {
        row.log = last_lines(&second);
    }
    drop(conn);
    second.kill();
    row
}

/// The results as a Markdown table, with the failures' log lines after.
pub fn markdown(rows: &[Row]) -> String {
    let failed = rows.iter().filter(|r| !r.ok()).count();
    let mut out = format!(
        "# Plug-in check\n\n{} plug-ins, {} with a problem.\n\n",
        rows.len(),
        failed
    );
    out += "| Plug-in | Maker | Format | Load | Play | Save and reload | Parameters | Latency reported | Latency measured |\n";
    out += "|---|---|---|---|---|---|---:|---:|---:|\n";
    let cell = |s: &str| s.replace('|', "/").replace('\n', " ");
    for r in rows {
        let measured = r.measured.map_or("-".to_string(), |m| m.to_string());
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            cell(&r.target.name),
            cell(&r.target.vendor),
            r.target.format,
            cell(&r.load.word()),
            cell(&r.play.word()),
            cell(&r.reload.word()),
            r.params,
            r.latency,
            measured
        );
    }
    for r in rows.iter().filter(|r| !r.log.is_empty()) {
        let _ = writeln!(out, "\n## {} ({})\n\n```", r.target.name, r.target.format);
        for line in &r.log {
            let _ = writeln!(out, "{line}");
        }
        out += "```\n";
    }
    out
}

/// The results as JSON.
pub fn json(rows: &[Row]) -> Value {
    Value::Array(
        rows.iter()
            .map(|r| {
                json!({
                    "name": r.target.name,
                    "vendor": r.target.vendor,
                    "format": r.target.format,
                    "instrument": r.target.instrument,
                    "ok": r.ok(),
                    "load": r.load.word(),
                    "play": r.play.word(),
                    "reload": r.reload.word(),
                    "parameters": r.params,
                    "latency_reported": r.latency,
                    "latency_measured": r.measured,
                    "log": r.log,
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scan_list_gives_each_format() {
        let list = json!({
            "files": [
                {"path": "/p/Synth.clap", "found": [
                    {"id": "com.x.synth", "name": "Synth", "vendor": "X", "features": ["instrument"]}
                ]},
                {"path": "/p/Verb.vst3", "found": [
                    {"id": "ABCDEF", "name": "Verb", "vendor": "Y", "features": ["audio-effect"]}
                ]},
                {"path": "/p/Broken.clap", "found": [], "error": "crashed"}
            ],
            "audio_units": [{"id": "aufx:dely:appl", "name": "AUDelay", "vendor": "Apple"}]
        });
        let found = targets(&list);
        assert_eq!(
            found
                .iter()
                .map(|t| (t.name.as_str(), t.format))
                .collect::<Vec<_>>(),
            [("AUDelay", "AU"), ("Synth", "CLAP"), ("Verb", "VST3")]
        );
        assert!(found[1].instrument && !found[2].instrument);
    }

    #[test]
    fn a_delayed_copy_is_measured_and_a_stranger_is_not() {
        let input = noise();
        let mut late = vec![0.0; input.len()];
        late[64..].copy_from_slice(&input[..input.len() - 64]);
        assert_eq!(lag(&late), Some(64));
        assert_eq!(lag(&input), Some(0));
        assert_eq!(lag(&vec![0.0; input.len()]), None);
    }

    #[test]
    fn renders_are_judged() {
        assert_eq!(judge(&noise(), false), Step::Pass);
        assert!(matches!(judge(&[0.0; 64], true), Step::Fail(_)));
        assert!(matches!(judge(&[0.0; 64], false), Step::Note(_)));
        assert!(matches!(judge(&[0.1, f32::NAN], false), Step::Fail(_)));
        assert!(matches!(judge(&[20.0], false), Step::Fail(_)));
    }

    #[test]
    fn the_table_marks_failures_and_keeps_its_columns() {
        let target = Target {
            name: "Bad | Verb".into(),
            vendor: "Y".into(),
            format: "VST3",
            plugin: Plugin::Test("gain".into()),
            instrument: false,
        };
        let rows = [Row {
            target,
            load: Step::Pass,
            play: Step::TimedOut,
            reload: Step::Skipped,
            params: 3,
            latency: 0,
            measured: None,
            log: vec!["waiting for a licence".into()],
        }];
        let text = markdown(&rows);
        assert!(text.contains("1 plug-ins, 1 with a problem"));
        assert!(text.contains("| Bad / Verb | Y | VST3 | pass | TIMED OUT | - | 3 | 0 | - |"));
        assert!(text.contains("waiting for a licence"));
        assert_eq!(json(&rows)[0]["ok"], false);
    }
}
