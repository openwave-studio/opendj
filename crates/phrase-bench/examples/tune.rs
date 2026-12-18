//! Interactive tuner for openDJ's beat grid and phrase detection, plus a
//! static snapshot of the current state.
//!
//! Live tuning:
//!   cargo run --profile fast -p phrase-bench --example tune -- [DIR_OR_FILE...]
//!     [--port 8765]
//!
//! Opens an HTTP server on 127.0.0.1 (default port 8765) that serves a page
//! with sliders for the beat-grid, meter, bar-phase and phrase variables.
//! Tracks are decoded and analysed lazily, once; dragging a slider re-runs
//! the grid and/or phrase calculation from the cached analysis and redraws
//! the waveform, grid, phrases and evidence curves immediately.
//!
//! Static gallery of the current default state:
//!   cargo run --profile fast -p phrase-bench --example tune -- --gallery OUT_DIR
//!     [DIR_OR_FILE...]
//!
//! Beat This! grids come from the models in `OPENDJ_MODELS` when present.
//! Nothing is written beside the audio; `--gallery` writes only into OUT_DIR.

use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use opendj_engine::beats::{BeatGrid, GridEdit};
use opendj_engine::gridfit::{self, GridMode};
use opendj_engine::phrases::{self, BarFeatures, Params as PhraseParams};
use opendj_engine::track::{Audio, Source, Track, Waveform};
use opendj_engine::{analysis, beatphase, beatthis, decode};
use serde_json::{json, Value};

#[derive(Clone)]
struct Prepared {
    name: String,
    path: PathBuf,
    duration: f64,
    dsp: analysis::Analysis,
    raw_beats: Vec<f64>,
    raw_downbeats: Vec<f64>,
    has_neural: bool,
}

fn collect_audio(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
            .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        entries.sort();
        for p in entries {
            collect_audio(&p, out);
        }
        return;
    }
    let ok = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["wav", "flac", "aiff", "aif", "mp3", "m4a", "ogg"].contains(&e.to_lowercase().as_str())
    });
    if ok {
        out.push(path.to_path_buf());
    }
}

fn prepare_track(path: &Path) -> Result<(Prepared, Audio), String> {
    let audio = decode::decode(path)?;
    let name = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let dsp = analysis::analyse(&audio, None);
    let mut beat = dsp.clone();
    let raw = match beatthis::refine_with_beats(&mut beat, &audio, None) {
        Ok(raw) => raw,
        Err(e) => {
            eprintln!("no Beat This! beats for {name}: {e}");
            (Vec::new(), Vec::new())
        }
    };
    let has_neural = !raw.0.is_empty();
    Ok((
        Prepared {
            name,
            path: path.to_path_buf(),
            duration: audio.duration(),
            dsp,
            raw_beats: raw.0,
            raw_downbeats: raw.1,
            has_neural,
        },
        audio,
    ))
}

struct GridRequest {
    use_beat_this: bool,
    mode: GridMode,
    apply_pickup: bool,
    apply_beatphase: bool,
    apply_barphase: bool,
    manual_bpm: f64,
    shift_ms: f64,
    bar_shift: i32,
    meter: f64,
    params: beatthis::Params,
}

impl Default for GridRequest {
    fn default() -> Self {
        GridRequest {
            use_beat_this: true,
            mode: GridMode::Auto,
            apply_pickup: true,
            apply_beatphase: true,
            apply_barphase: true,
            manual_bpm: 0.0,
            shift_ms: 0.0,
            bar_shift: 0,
            meter: 0.0,
            params: beatthis::Params::default(),
        }
    }
}

struct GridComputed {
    grid_json: Value,
    track: Track,
    features: BarFeatures,
}

fn num(v: &Value, key: &str, default: f64) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(default)
}
fn flag(v: &Value, key: &str, default: bool) -> bool {
    match v.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        _ => default,
    }
}
fn uint(v: &Value, key: &str, default: usize) -> usize {
    v.get(key)
        .and_then(Value::as_f64)
        .map(|x| x.round().max(0.0) as usize)
        .unwrap_or(default)
}
fn int(v: &Value, key: &str, default: i32) -> i32 {
    v.get(key)
        .and_then(Value::as_f64)
        .map(|x| x.round() as i32)
        .unwrap_or(default)
}
fn opt_index(v: &Value, key: &str) -> Option<usize> {
    match v.get(key) {
        Some(Value::String(s)) if s == "auto" => None,
        Some(Value::String(s)) => {
            s.parse::<i64>()
                .ok()
                .and_then(|i| if i < 0 { None } else { Some(i as usize) })
        }
        Some(Value::Number(n)) => {
            let i = n.as_i64().unwrap_or(-1);
            (i >= 0).then_some(i as usize)
        }
        _ => None,
    }
}

fn parse_grid_request(v: &Value) -> GridRequest {
    let mut d = GridRequest::default();
    d.use_beat_this = flag(v, "grid.use_beat_this", d.use_beat_this);
    d.mode = match v.get("grid.mode").and_then(Value::as_str) {
        Some("fixed") => GridMode::Fixed,
        Some("flexible") => GridMode::Flexible,
        _ => GridMode::Auto,
    };
    d.apply_pickup = flag(v, "grid.apply_pickup", d.apply_pickup);
    d.apply_beatphase = flag(v, "grid.apply_beatphase", d.apply_beatphase);
    d.apply_barphase = flag(v, "grid.apply_barphase", d.apply_barphase);
    d.manual_bpm = num(v, "grid.manual_bpm", d.manual_bpm);
    d.shift_ms = num(v, "grid.shift_ms", d.shift_ms);
    d.bar_shift = int(v, "grid.bar_shift", d.bar_shift);
    d.meter = num(v, "grid.meter", d.meter);

    let p = &mut d.params;
    p.apply_pickup = d.apply_pickup;
    p.apply_beatphase = d.apply_beatphase;
    p.apply_barphase = d.apply_barphase;
    p.max_meter = uint(v, "beatthis.max_meter", p.max_meter);
    p.low_weight = num(v, "beatthis.low_weight", p.low_weight);
    p.min_ac = num(v, "beatthis.min_ac", p.min_ac);
    p.fundamental = num(v, "beatthis.fundamental", p.fundamental);
    p.phase_contrast = num(v, "beatthis.phase_contrast", p.phase_contrast);
    p.downbeat_trust = num(v, "beatthis.downbeat_trust", p.downbeat_trust);
    p.align_beat_tolerance = num(v, "beatthis.align_beat_tolerance", p.align_beat_tolerance);
    p.min_downbeats = uint(v, "beatthis.min_downbeats", p.min_downbeats);
    p.dense_ratio = num(v, "beatthis.dense_ratio", p.dense_ratio);
    p.span_coverage = num(v, "beatthis.span_coverage", p.span_coverage);
    p.downbeat_gap_share = num(v, "beatthis.downbeat_gap_share", p.downbeat_gap_share);
    p.usable_meter_max = uint(v, "beatthis.usable_meter_max", p.usable_meter_max);

    let bp = &mut p.beatphase;
    bp.rate = num(v, "beatphase.rate", bp.rate);
    bp.low_hz = num(v, "beatphase.low_hz", f64::from(bp.low_hz)) as f32;
    bp.high_hz = num(v, "beatphase.high_hz", f64::from(bp.high_hz)) as f32;
    bp.near = num(v, "beatphase.near", bp.near);
    bp.onset_share = num(v, "beatphase.onset_share", f64::from(bp.onset_share)) as f32;
    bp.pickup_min = num(v, "beatphase.pickup_min", bp.pickup_min);
    bp.pickup_max = num(v, "beatphase.pickup_max", bp.pickup_max);
    bp.phase_near = num(v, "beatphase.phase_near", bp.phase_near);
    bp.phase_change = num(v, "beatphase.phase_change", bp.phase_change);
    bp.pickup_phase = num(v, "beatphase.pickup_phase", bp.pickup_phase);
    bp.decay = uint(v, "beatphase.decay", bp.decay);
    bp.decay_share = num(v, "beatphase.decay_share", f64::from(bp.decay_share)) as f32;
    bp.off_ratio = num(v, "beatphase.off_ratio", bp.off_ratio);
    bp.off_ratio_agreed = num(v, "beatphase.off_ratio_agreed", bp.off_ratio_agreed);
    bp.high_share = num(v, "beatphase.high_share", bp.high_share);
    bp.half_away = num(v, "beatphase.half_away", bp.half_away);
    bp.half_spread = num(v, "beatphase.half_spread", bp.half_spread);
    bp.half_share = num(v, "beatphase.half_share", bp.half_share);

    let br = &mut p.barphase;
    br.rate = num(v, "barphase.rate", br.rate);
    br.low_hz = num(v, "barphase.low_hz", f64::from(br.low_hz)) as f32;
    br.high_hz = num(v, "barphase.high_hz", f64::from(br.high_hz)) as f32;
    br.split = num(v, "barphase.split", br.split);
    br.peak_reach = uint(v, "barphase.peak_reach", br.peak_reach);
    br.peak_over_median = num(v, "barphase.peak_over_median", br.peak_over_median);
    br.win = num(v, "barphase.win", br.win);
    br.duplicate_downbeat = num(v, "barphase.duplicate_downbeat", br.duplicate_downbeat);
    br.span_bars = uint(v, "barphase.span_bars", br.span_bars);

    let g = &mut p.grid;
    g.tolerance = num(v, "gridfit.tolerance", g.tolerance);
    g.run = uint(v, "gridfit.run", g.run);
    g.min_section = uint(v, "gridfit.min_section", g.min_section);
    g.min_beats = uint(v, "gridfit.min_beats", g.min_beats);
    g.unsure_rms = num(v, "gridfit.unsure_rms", g.unsure_rms);
    g.unsure_downbeats = num(v, "gridfit.unsure_downbeats", g.unsure_downbeats);
    g.round_range = num(v, "gridfit.round_range", g.round_range);
    g.round_slack = num(v, "gridfit.round_slack", g.round_slack);
    g.same_tempo = num(v, "gridfit.same_tempo", g.same_tempo);
    g.steady_span = num(v, "gridfit.steady_span", g.steady_span);
    g.steady_slack = num(v, "gridfit.steady_slack", g.steady_slack);
    g.sections_tolerance = num(v, "gridfit.sections_tolerance", g.sections_tolerance);
    g.sections_same_tempo = num(v, "gridfit.sections_same_tempo", g.sections_same_tempo);
    g.well_fitted = num(v, "gridfit.well_fitted", g.well_fitted);
    g.faster_gain = num(v, "gridfit.faster_gain", g.faster_gain);
    g.flex_tolerance = num(v, "gridfit.flex_tolerance", g.flex_tolerance);
    g.flex_min_bars = uint(v, "gridfit.flex_min_bars", g.flex_min_bars);
    g.local_beats = uint(v, "gridfit.local_beats", g.local_beats);
    d
}

fn parse_phrase_params(v: &Value) -> PhraseParams {
    let mut p = PhraseParams::default();
    let f = |key: &str, default: f32| num(v, key, f64::from(default)) as f32;
    p.per_section = f("phrases.per_section", p.per_section);
    p.novelty_weight = f("phrases.novelty_weight", p.novelty_weight);
    p.not_eight = f("phrases.not_eight", p.not_eight);
    p.band_weight = [
        f("phrases.band_weight.0", p.band_weight[0]),
        f("phrases.band_weight.1", p.band_weight[1]),
        f("phrases.band_weight.2", p.band_weight[2]),
    ];
    p.snap = flag(v, "phrases.snap", p.snap);
    p.phase = opt_index(v, "phrases.phase");
    p.period = opt_index(v, "phrases.period").filter(|&n| n > 0);
    p.min_bars = uint(v, "phrases.min_bars", p.min_bars);
    p.max_bars = uint(v, "phrases.max_bars", p.max_bars);
    p.min_edge_bars = uint(v, "phrases.min_edge_bars", p.min_edge_bars);
    p.fallback_period = uint(v, "phrases.fallback_period", p.fallback_period);
    p.fallback_grid = uint(v, "phrases.fallback_grid", p.fallback_grid);
    p.snap_bars = uint(v, "phrases.snap_bars", p.snap_bars);
    p.snap_jump = f("phrases.snap_jump", p.snap_jump);
    p.kick_jump = f("phrases.kick_jump", p.kick_jump);
    p.kick_ratio = f("phrases.kick_ratio", p.kick_ratio);
    p.drop_share = f("phrases.drop_share", p.drop_share);
    p.chorus_low_share = f("phrases.chorus_low_share", p.chorus_low_share);
    p.chorus_level_share = f("phrases.chorus_level_share", p.chorus_level_share);
    p.chorus_again_share = f("phrases.chorus_again_share", p.chorus_again_share);
    p.novelty_bars = uint(v, "phrases.novelty_bars", p.novelty_bars);
    p.novelty_floor = f("phrases.novelty_floor", p.novelty_floor);
    p.repeat_sim = f("phrases.repeat_sim", p.repeat_sim);
    p.repeat_shift = uint(v, "phrases.repeat_shift", p.repeat_shift);
    p.band_apart = f("phrases.band_apart", p.band_apart);
    p.chroma_share = f("phrases.chroma_share", p.chroma_share);
    p.chroma_floor = f("phrases.chroma_floor", p.chroma_floor);
    p.verse_low_share = f("phrases.verse_low_share", p.verse_low_share);
    p.verse_level_share = f("phrases.verse_level_share", p.verse_level_share);
    p.rising_ratio = f("phrases.rising_ratio", p.rising_ratio);
    p.period_score = f("phrases.period_score", p.period_score);
    p.period_near = f("phrases.period_near", p.period_near);
    p.period_changes = uint(v, "phrases.period_changes", p.period_changes);
    p.period_peak = f("phrases.period_peak", p.period_peak);
    p.phase_margin = f("phrases.phase_margin", p.phase_margin);
    p.phase_min_peaks = uint(v, "phrases.phase_min_peaks", p.phase_min_peaks);
    p
}

fn r4(x: f64) -> f64 {
    (x * 10_000.0).round() / 10_000.0
}

fn grid_lines(grid: &BeatGrid, duration: f64) -> (Vec<f64>, Vec<f64>) {
    if grid.is_empty() || duration <= 0.0 {
        return (Vec::new(), Vec::new());
    }
    let meter = grid.beats_per_bar().round().max(1.0) as i64;
    let first = grid.start().map_or_else(
        || grid.beat_at(0.0).ceil(),
        |start| grid.beat_at(start).ceil(),
    ) as i64;
    let last = grid.beat_at(duration).floor() as i64;
    let mut beats = Vec::new();
    let mut bars = Vec::new();
    for k in first..=last {
        let s = grid.seconds_at(k as f64);
        if s < -1e-6 || s > duration + 1e-6 {
            continue;
        }
        let s = r4(s.max(0.0));
        beats.push(s);
        if k.rem_euclid(meter) == 0 {
            bars.push(s);
        }
    }
    (beats, bars)
}

fn compute_grid(prep: &Prepared, audio: &Audio, req: &GridRequest) -> Result<GridComputed, String> {
    let beatphase_diag = if req.use_beat_this && prep.has_neural && !prep.raw_beats.is_empty() {
        let d = beatphase::diagnose_with(
            audio,
            Some(&prep.dsp.grid),
            &prep.raw_beats,
            &req.params.beatphase,
        );
        Some(json!({
            "low_on": r4(d.on),
            "low_off": r4(d.off),
            "low_ratio": r4(if d.on > 0.0 { d.off / d.on } else { 0.0 }),
            "high_on": r4(d.high_on),
            "high_off": r4(d.high_off),
            "high_ratio": r4(if d.high_on > 0.0 { d.high_off / d.high_on } else { 0.0 }),
            "threshold": d.ratio,
            "standard_half": d.standard_half,
            "bass_only": d.bass_only,
            "moved": d.moved,
        }))
    } else {
        None
    };
    let mut a = prep.dsp.clone();
    if req.use_beat_this && prep.has_neural {
        let mut p = req.params;
        p.apply_pickup = req.apply_pickup;
        p.apply_beatphase = req.apply_beatphase;
        p.apply_barphase = req.apply_barphase;
        beatthis::refine_from_beats(
            &mut a,
            audio,
            None,
            &prep.raw_beats,
            &prep.raw_downbeats,
            &p,
        )?;
    }
    let mut grid = a.grid.clone();
    if !grid.is_empty() && req.manual_bpm > 0.0 {
        let main = grid.main_bpm(prep.duration);
        if main > 0.0 {
            grid = grid.edited(GridEdit::Scale(req.manual_bpm / main), 0.0);
        }
    }
    if req.shift_ms != 0.0 {
        grid = grid.shifted(req.shift_ms / 1000.0);
    }
    if req.bar_shift != 0 {
        grid = grid.with_bar_shifted(req.bar_shift);
    }
    if req.meter >= 1.0 {
        grid = grid.with_beats_per_bar(req.meter);
    }
    let mut t = Track {
        id: 0,
        artist: String::new(),
        title: prep.name.clone(),
        album: String::new(),
        genre: String::new(),
        rating: 0,
        bpm: 0.0,
        key: String::new(),
        duration: prep.duration,
        first_beat: 0.0,
        grid: Default::default(),
        source: Source::File(prep.path.clone()),
        waveform: Arc::new(prep.dsp.waveform.clone()),
        audio: None,
        cover: None,
        info: Default::default(),
    };
    t.set_grid(grid.clone());
    let features = phrases::bar_features(&t).ok_or("no bars (tempo or waveform missing)")?;
    let (beats, bars) = grid_lines(&grid, prep.duration);
    let (db, ddb): (&[f64], &[f64]) = if !a.beats.is_empty() {
        (&a.beats, &a.downbeats)
    } else if !prep.raw_beats.is_empty() {
        (&prep.raw_beats, &prep.raw_downbeats)
    } else {
        (&[], &[])
    };
    let diag = (!db.is_empty()).then(|| {
        let d = gridfit::diagnose(&grid, db, ddb);
        json!({
            "beats_per_bar": d.beats_per_bar,
            "beats": d.beats,
            "downbeats": d.downbeats,
            "on_grid": d.on_grid,
            "median_error": d.median_error,
            "downbeat_phase": d.downbeat_phase,
            "phase_share": d.phase_share,
            "downbeats_per_beat": d.downbeats_per_beat,
            "duplicate_downbeats": d.duplicate_downbeats,
        })
    });
    let source = if req.use_beat_this && prep.has_neural {
        if a.neural_beats {
            "Beat This!"
        } else {
            "Beat This! (failed)"
        }
    } else if req.use_beat_this {
        "DSP (no Beat This! models)"
    } else {
        "DSP"
    };
    let markers: Vec<Value> = grid
        .markers()
        .iter()
        .map(|m| json!({"seconds": r4(m.seconds), "bpm": r4(m.bpm)}))
        .collect();
    let grid_json = json!({
        "source": source,
        "bpm": r4(t.bpm),
        "first_beat": r4(t.first_beat),
        "first_bar_beat": r4(t.seconds_at(t.first_bar_beat())),
        "start": grid.start().map(r4),
        "meter": t.beats_per_bar(),
        "unsure": a.grid_unsure,
        "mode": req.mode.name(),
        "neural_beats": a.neural_beats,
        "has_neural": prep.has_neural,
        "raw_beats": prep.raw_beats.len(),
        "raw_downbeats": prep.raw_downbeats.len(),
        "markers": markers,
        "beats": beats,
        "bars": bars,
        "diag": diag,
        "beatphase": beatphase_diag,
    });
    Ok(GridComputed {
        grid_json,
        track: t,
        features,
    })
}

fn phrase_bar(f: &BarFeatures, start: f64, first: bool) -> usize {
    if first || start <= 0.0 {
        return 0;
    }
    let mut best = 0;
    let mut best_d = f64::INFINITY;
    for (i, &s) in f.starts.iter().enumerate() {
        let d = (s - start).abs();
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

fn compute_phrases(f: &BarFeatures, duration: f64, p: &PhraseParams) -> Value {
    let d = phrases::diagnose_bars(f, p);
    let found = phrases::detect_bars(f, p);
    let mut out = Vec::new();
    let mut cut_bars = Vec::new();
    for (i, ph) in found.iter().enumerate() {
        let end = found.get(i + 1).map_or(duration, |n| n.start);
        let bar = phrase_bar(f, ph.start, i == 0);
        cut_bars.push(bar);
        out.push(json!({
            "start": r4(ph.start),
            "end": r4(end),
            "kind": ph.kind.name(),
            "energy": ph.energy,
            "bar": bar,
        }));
    }
    json!({
        "phrases": out,
        "cuts": cut_bars,
        "diagnostics": {
            "harmony": d.harmony.iter().map(|&x| r4(f64::from(x))).collect::<Vec<_>>(),
            "boundary": d.boundary.iter().map(|&x| r4(f64::from(x))).collect::<Vec<_>>(),
            "measured": {
                "period": d.measured.period,
                "confidence": r4(f64::from(d.measured.confidence)),
                "candidates": d.measured.candidates.iter().map(|c| json!({
                    "period": c.period,
                    "score": r4(f64::from(c.score)),
                })).collect::<Vec<_>>(),
            },
            "period": d.period,
            "grid": d.grid,
            "phase_estimate": d.phase_estimate,
            "phase": d.phase,
        },
        "features": {
            "starts": f.starts.iter().map(|&x| r4(x)).collect::<Vec<_>>(),
            "levels": f.levels.iter().map(|l| json!([r4(f64::from(l[0])), r4(f64::from(l[1])), r4(f64::from(l[2]))])).collect::<Vec<_>>(),
            "kicks": f.kicks.iter().map(|&x| r4(f64::from(x))).collect::<Vec<_>>(),
            "chroma": f.chroma.is_some(),
        },
        "duration": r4(duration),
    })
}

fn wave_columns(wave: &Waveform, from: f64, to: f64, cols: usize) -> Vec<[u8; 4]> {
    let mut out = vec![[0u8; 4]; cols];
    let Some(finest) = wave.levels.first() else {
        return out;
    };
    let bps = wave.bins_per_second;
    if finest.is_empty() || bps <= 0.0 || cols == 0 || to <= from {
        return out;
    }
    let len = finest.len();
    let a = ((from.max(0.0) * bps) as usize).min(len);
    let b = ((to.max(from) * bps) as usize).min(len);
    if a >= b || a >= len {
        return out;
    }
    let span = b - a;
    for (col, slot) in out.iter_mut().enumerate() {
        let i = a + span * col / cols;
        let j = (a + span * (col + 1) / cols).max(i + 1).min(b);
        for bin in &finest[i..j] {
            for (k, m) in slot.iter_mut().enumerate() {
                *m = (*m).max(bin[4 + k]);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Parameter schema for the page.
// ---------------------------------------------------------------------------

fn schema_json() -> Value {
    let bt = beatthis::Params::default();
    let ph = PhraseParams::default();
    let mut rows = Vec::new();
    macro_rules! row {
        ($group:expr, $key:expr, $label:expr, $value:expr, $lo:expr, $hi:expr, $step:expr) => {
            rows.push(json!({
                "group": $group, "key": $key, "label": $label,
                "value": $value as f64, "min": $lo as f64, "max": $hi as f64,
                "step": $step as f64, "kind": "range"
            }))
        };
    }
    macro_rules! flag {
        ($group:expr, $key:expr, $label:expr, $value:expr) => {
            rows.push(json!({
                "group": $group, "key": $key, "label": $label,
                "value": $value, "kind": "bool"
            }))
        };
    }
    macro_rules! select {
        ($group:expr, $key:expr, $label:expr, $value:expr, $options:expr) => {
            rows.push(json!({
                "group": $group, "key": $key, "label": $label,
                "value": $value, "options": $options, "kind": "select"
            }))
        };
    }

    let g_grid = "Grid: controls";
    flag!(g_grid, "grid.use_beat_this", "use Beat This!", true);
    select!(
        g_grid,
        "grid.mode",
        "fit mode",
        "auto",
        json!(["auto", "fixed", "flexible"])
    );
    flag!(g_grid, "grid.apply_pickup", "pickup start", true);
    flag!(g_grid, "grid.apply_beatphase", "beat-phase check", true);
    flag!(g_grid, "grid.apply_barphase", "bar-phase settle", true);
    row!(
        g_grid,
        "grid.manual_bpm",
        "manual BPM (0=auto)",
        0.0,
        0.0,
        250.0,
        0.01
    );
    row!(
        g_grid,
        "grid.shift_ms",
        "grid shift (ms)",
        0.0,
        -500.0,
        500.0,
        1.0
    );
    row!(
        g_grid,
        "grid.bar_shift",
        "bar shift (beats)",
        0.0,
        -16.0,
        16.0,
        1.0
    );
    row!(
        g_grid,
        "grid.meter",
        "meter override (0=auto)",
        0.0,
        0.0,
        16.0,
        1.0
    );

    let g_bp = "Grid: beat phase";
    row!(
        g_bp,
        "beatphase.rate",
        "rate (fps)",
        bt.beatphase.rate,
        50.0,
        400.0,
        1.0
    );
    row!(
        g_bp,
        "beatphase.low_hz",
        "low-pass Hz",
        bt.beatphase.low_hz,
        20.0,
        300.0,
        1.0
    );
    row!(
        g_bp,
        "beatphase.high_hz",
        "high-pass Hz",
        bt.beatphase.high_hz,
        200.0,
        8000.0,
        10.0
    );
    row!(
        g_bp,
        "beatphase.near",
        "near (s)",
        bt.beatphase.near,
        0.0,
        0.2,
        0.001
    );
    row!(
        g_bp,
        "beatphase.onset_share",
        "pickup onset share",
        bt.beatphase.onset_share,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_bp,
        "beatphase.pickup_min",
        "pickup min (beats)",
        bt.beatphase.pickup_min,
        0.0,
        2.0,
        0.01
    );
    row!(
        g_bp,
        "beatphase.pickup_max",
        "pickup max (beats)",
        bt.beatphase.pickup_max,
        0.0,
        4.0,
        0.01
    );
    row!(
        g_bp,
        "beatphase.phase_near",
        "pickup phase near",
        bt.beatphase.phase_near,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_bp,
        "beatphase.phase_change",
        "pickup phase change",
        bt.beatphase.phase_change,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_bp,
        "beatphase.pickup_phase",
        "pickup phase periods",
        bt.beatphase.pickup_phase,
        1.0,
        32.0,
        1.0
    );
    row!(
        g_bp,
        "beatphase.decay",
        "kick decay (frames)",
        bt.beatphase.decay,
        0.0,
        40.0,
        1.0
    );
    row!(
        g_bp,
        "beatphase.decay_share",
        "kick decay share",
        bt.beatphase.decay_share,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_bp,
        "beatphase.off_ratio",
        "off ratio",
        bt.beatphase.off_ratio,
        0.5,
        3.0,
        0.01
    );
    row!(
        g_bp,
        "beatphase.off_ratio_agreed",
        "off ratio agreed",
        bt.beatphase.off_ratio_agreed,
        0.5,
        3.0,
        0.01
    );
    row!(
        g_bp,
        "beatphase.high_share",
        "bass-only high share",
        bt.beatphase.high_share,
        0.0,
        2.0,
        0.01
    );
    row!(
        g_bp,
        "beatphase.half_away",
        "half away",
        bt.beatphase.half_away,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_bp,
        "beatphase.half_spread",
        "half spread",
        bt.beatphase.half_spread,
        0.0,
        0.5,
        0.005
    );
    row!(
        g_bp,
        "beatphase.half_share",
        "half share",
        bt.beatphase.half_share,
        0.0,
        1.0,
        0.01
    );

    let g_meter = "Grid: meter (Beat This!)";
    row!(
        g_meter,
        "beatthis.max_meter",
        "max meter",
        bt.max_meter,
        2.0,
        16.0,
        1.0
    );
    row!(
        g_meter,
        "beatthis.low_weight",
        "low weight",
        bt.low_weight,
        0.0,
        2.0,
        0.05
    );
    row!(
        g_meter,
        "beatthis.min_ac",
        "min autocorrelation",
        bt.min_ac,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_meter,
        "beatthis.fundamental",
        "fundamental share",
        bt.fundamental,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_meter,
        "beatthis.phase_contrast",
        "phase contrast",
        bt.phase_contrast,
        0.0,
        2.0,
        0.01
    );
    row!(
        g_meter,
        "beatthis.downbeat_trust",
        "downbeat trust",
        bt.downbeat_trust,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_meter,
        "beatthis.align_beat_tolerance",
        "align beat tolerance",
        bt.align_beat_tolerance,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_meter,
        "beatthis.min_downbeats",
        "min downbeats",
        bt.min_downbeats,
        0.0,
        20.0,
        1.0
    );
    row!(
        g_meter,
        "beatthis.dense_ratio",
        "dense ratio",
        bt.dense_ratio,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_meter,
        "beatthis.span_coverage",
        "span coverage",
        bt.span_coverage,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_meter,
        "beatthis.downbeat_gap_share",
        "downbeat gap share",
        bt.downbeat_gap_share,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_meter,
        "beatthis.usable_meter_max",
        "usable meter max",
        bt.usable_meter_max,
        2.0,
        16.0,
        1.0
    );

    let g_fit = "Grid: fit";
    row!(
        g_fit,
        "gridfit.tolerance",
        "tolerance (s)",
        bt.grid.tolerance,
        0.0,
        0.2,
        0.001
    );
    row!(
        g_fit,
        "gridfit.run",
        "run (beats)",
        bt.grid.run,
        1.0,
        32.0,
        1.0
    );
    row!(
        g_fit,
        "gridfit.min_section",
        "min section (beats)",
        bt.grid.min_section,
        2.0,
        200.0,
        1.0
    );
    row!(
        g_fit,
        "gridfit.min_beats",
        "min beats",
        bt.grid.min_beats,
        2.0,
        100.0,
        1.0
    );
    row!(
        g_fit,
        "gridfit.unsure_rms",
        "unsure RMS",
        bt.grid.unsure_rms,
        0.0,
        0.2,
        0.001
    );
    row!(
        g_fit,
        "gridfit.unsure_downbeats",
        "unsure downbeats",
        bt.grid.unsure_downbeats,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_fit,
        "gridfit.round_range",
        "round range",
        bt.grid.round_range,
        0.0,
        1.0,
        0.001
    );
    row!(
        g_fit,
        "gridfit.round_slack",
        "round slack",
        bt.grid.round_slack,
        0.0,
        0.05,
        0.0005
    );
    row!(
        g_fit,
        "gridfit.same_tempo",
        "same tempo",
        bt.grid.same_tempo,
        0.0,
        0.05,
        0.0005
    );
    row!(
        g_fit,
        "gridfit.steady_span",
        "steady span",
        bt.grid.steady_span,
        0.0,
        0.5,
        0.005
    );
    row!(
        g_fit,
        "gridfit.steady_slack",
        "steady slack",
        bt.grid.steady_slack,
        0.0,
        0.5,
        0.005
    );
    row!(
        g_fit,
        "gridfit.sections_tolerance",
        "sections tolerance",
        bt.grid.sections_tolerance,
        0.0,
        0.2,
        0.001
    );
    row!(
        g_fit,
        "gridfit.sections_same_tempo",
        "sections same tempo",
        bt.grid.sections_same_tempo,
        0.0,
        0.01,
        0.0001
    );
    row!(
        g_fit,
        "gridfit.well_fitted",
        "well fitted",
        bt.grid.well_fitted,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_fit,
        "gridfit.faster_gain",
        "faster gain",
        bt.grid.faster_gain,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_fit,
        "gridfit.flex_tolerance",
        "flex tolerance",
        bt.grid.flex_tolerance,
        0.0,
        0.1,
        0.001
    );
    row!(
        g_fit,
        "gridfit.flex_min_bars",
        "flex min bars",
        bt.grid.flex_min_bars,
        1.0,
        16.0,
        1.0
    );
    row!(
        g_fit,
        "gridfit.local_beats",
        "local beats",
        bt.grid.local_beats,
        2.0,
        64.0,
        1.0
    );

    let g_bar = "Grid: bar phase";
    row!(
        g_bar,
        "barphase.rate",
        "rate (fps)",
        bt.barphase.rate,
        50.0,
        400.0,
        1.0
    );
    row!(
        g_bar,
        "barphase.low_hz",
        "low Hz",
        bt.barphase.low_hz,
        20.0,
        500.0,
        1.0
    );
    row!(
        g_bar,
        "barphase.high_hz",
        "high Hz",
        bt.barphase.high_hz,
        200.0,
        8000.0,
        10.0
    );
    row!(
        g_bar,
        "barphase.split",
        "split share",
        bt.barphase.split,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_bar,
        "barphase.peak_reach",
        "peak reach",
        bt.barphase.peak_reach,
        1.0,
        16.0,
        1.0
    );
    row!(
        g_bar,
        "barphase.peak_over_median",
        "peak over median",
        bt.barphase.peak_over_median,
        0.0,
        10.0,
        0.05
    );
    row!(
        g_bar,
        "barphase.win",
        "win ratio",
        bt.barphase.win,
        0.0,
        10.0,
        0.05
    );
    row!(
        g_bar,
        "barphase.duplicate_downbeat",
        "duplicate downbeat",
        bt.barphase.duplicate_downbeat,
        0.0,
        0.5,
        0.001
    );
    row!(
        g_bar,
        "barphase.span_bars",
        "span bars",
        bt.barphase.span_bars,
        1.0,
        8.0,
        1.0
    );

    let g_period = "Phrases: period & phase";
    row!(
        g_period,
        "phrases.period_score",
        "min period score",
        ph.period_score,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_period,
        "phrases.period_near",
        "near-period share",
        ph.period_near,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_period,
        "phrases.period_changes",
        "min changes on phase",
        ph.period_changes,
        1.0,
        20.0,
        1.0
    );
    row!(
        g_period,
        "phrases.period_peak",
        "boundary peak threshold",
        ph.period_peak,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_period,
        "phrases.phase_margin",
        "phase margin",
        ph.phase_margin,
        0.0,
        2.0,
        0.01
    );
    row!(
        g_period,
        "phrases.phase_min_peaks",
        "phase min peaks",
        ph.phase_min_peaks,
        0.0,
        10.0,
        1.0
    );
    row!(
        g_period,
        "phrases.novelty_bars",
        "novelty half-width (bars)",
        ph.novelty_bars,
        1.0,
        32.0,
        1.0
    );
    row!(
        g_period,
        "phrases.novelty_floor",
        "novelty floor",
        ph.novelty_floor,
        0.0,
        0.5,
        0.005
    );
    row!(
        g_period,
        "phrases.fallback_period",
        "fallback period (bars)",
        ph.fallback_period,
        1.0,
        32.0,
        1.0
    );
    row!(
        g_period,
        "phrases.fallback_grid",
        "fallback grid (bars)",
        ph.fallback_grid,
        1.0,
        16.0,
        1.0
    );
    let phases: Vec<String> = std::iter::once("auto".to_string())
        .chain((0..32).map(|p| p.to_string()))
        .collect();
    let periods: Vec<String> = std::iter::once("auto".to_string())
        .chain((1..=32).map(|p| p.to_string()))
        .collect();
    select!(
        g_period,
        "phrases.phase",
        "phase override",
        "auto",
        json!(phases)
    );
    select!(
        g_period,
        "phrases.period",
        "period override",
        "auto",
        json!(periods)
    );

    let g_seg = "Phrases: segmentation";
    row!(
        g_seg,
        "phrases.per_section",
        "per section price",
        ph.per_section,
        0.0,
        10.0,
        0.01
    );
    row!(
        g_seg,
        "phrases.novelty_weight",
        "novelty weight",
        ph.novelty_weight,
        0.0,
        20.0,
        0.1
    );
    row!(
        g_seg,
        "phrases.not_eight",
        "not-period price",
        ph.not_eight,
        0.0,
        2.0,
        0.01
    );
    row!(
        g_seg,
        "phrases.band_weight.0",
        "band weight low",
        ph.band_weight[0],
        0.0,
        5.0,
        0.05
    );
    row!(
        g_seg,
        "phrases.band_weight.1",
        "band weight mid",
        ph.band_weight[1],
        0.0,
        5.0,
        0.05
    );
    row!(
        g_seg,
        "phrases.band_weight.2",
        "band weight high",
        ph.band_weight[2],
        0.0,
        5.0,
        0.05
    );
    row!(
        g_seg,
        "phrases.min_bars",
        "min section bars",
        ph.min_bars,
        1.0,
        32.0,
        1.0
    );
    row!(
        g_seg,
        "phrases.max_bars",
        "max section bars",
        ph.max_bars,
        4.0,
        64.0,
        1.0
    );
    row!(
        g_seg,
        "phrases.min_edge_bars",
        "min edge bars",
        ph.min_edge_bars,
        1.0,
        32.0,
        1.0
    );
    flag!(g_seg, "phrases.snap", "snap to bass", ph.snap);
    row!(
        g_seg,
        "phrases.snap_bars",
        "snap bars",
        ph.snap_bars,
        0.0,
        16.0,
        1.0
    );
    row!(
        g_seg,
        "phrases.snap_jump",
        "snap jump",
        ph.snap_jump,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_seg,
        "phrases.kick_jump",
        "kick jump",
        ph.kick_jump,
        0.0,
        0.5,
        0.005
    );
    row!(
        g_seg,
        "phrases.kick_ratio",
        "kick ratio",
        ph.kick_ratio,
        0.0,
        5.0,
        0.05
    );
    row!(
        g_seg,
        "phrases.rising_ratio",
        "rising ratio",
        ph.rising_ratio,
        0.0,
        3.0,
        0.01
    );

    let g_lab = "Phrases: labels & repeats";
    row!(
        g_lab,
        "phrases.drop_share",
        "drop share",
        ph.drop_share,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_lab,
        "phrases.chorus_low_share",
        "chorus low share",
        ph.chorus_low_share,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_lab,
        "phrases.chorus_level_share",
        "chorus level share",
        ph.chorus_level_share,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_lab,
        "phrases.chorus_again_share",
        "chorus again share",
        ph.chorus_again_share,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_lab,
        "phrases.repeat_sim",
        "repeat similarity",
        ph.repeat_sim,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_lab,
        "phrases.repeat_shift",
        "repeat shift (bars)",
        ph.repeat_shift,
        0.0,
        8.0,
        1.0
    );
    row!(
        g_lab,
        "phrases.band_apart",
        "band apart",
        ph.band_apart,
        0.0,
        2.0,
        0.01
    );
    row!(
        g_lab,
        "phrases.chroma_share",
        "chroma share",
        ph.chroma_share,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_lab,
        "phrases.chroma_floor",
        "chroma floor",
        ph.chroma_floor,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_lab,
        "phrases.verse_low_share",
        "verse low share",
        ph.verse_low_share,
        0.0,
        1.0,
        0.01
    );
    row!(
        g_lab,
        "phrases.verse_level_share",
        "verse level share",
        ph.verse_level_share,
        0.0,
        1.0,
        0.01
    );

    Value::Array(rows)
}

// ---------------------------------------------------------------------------
// Server state.
// ---------------------------------------------------------------------------

struct TrackEntry {
    path: PathBuf,
    name: String,
    prepared: Option<Prepared>,
}

struct Cache {
    id: usize,
    grid_key: String,
    grid_json: Value,
    features: BarFeatures,
    duration: f64,
}

struct App {
    tracks: Vec<TrackEntry>,
    audio: Option<(usize, Audio)>,
    cache: Option<Cache>,
}

impl App {
    fn new(files: Vec<PathBuf>) -> Self {
        let tracks = files
            .into_iter()
            .map(|path| {
                let name = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                TrackEntry {
                    path,
                    name,
                    prepared: None,
                }
            })
            .collect();
        App {
            tracks,
            audio: None,
            cache: None,
        }
    }

    fn ensure_prepared(&mut self, id: usize) -> Result<(), String> {
        if id >= self.tracks.len() {
            return Err("bad track id".into());
        }
        if self.tracks[id].prepared.is_none() {
            let name = self.tracks[id].name.clone();
            eprintln!("analysing {name}...");
            let (prep, audio) = prepare_track(&self.tracks[id].path)?;
            self.tracks[id].prepared = Some(prep);
            self.audio = Some((id, audio));
        } else if self.audio.as_ref().is_none_or(|(a, _)| *a != id) {
            let audio = decode::decode(&self.tracks[id].path)?;
            self.audio = Some((id, audio));
        }
        Ok(())
    }

    fn track_json(&self, id: usize) -> Value {
        let prep = self.tracks[id].prepared.as_ref().expect("prepared");
        json!({
            "name": prep.name,
            "path": prep.path.display().to_string(),
            "duration": prep.duration,
            "has_neural": prep.has_neural,
        })
    }

    fn compute(&mut self, body: &Value) -> Result<Value, String> {
        let id = uint(body, "id", 0);
        self.ensure_prepared(id)?;
        let phrase_params = parse_phrase_params(body);
        let grid_req = parse_grid_request(body);
        let grid_key = {
            let mut map = serde_json::Map::new();
            for (k, v) in body.as_object().into_iter().flatten() {
                if k != "id" && !k.starts_with("phrases.") {
                    map.insert(k.clone(), v.clone());
                }
            }
            Value::Object(map).to_string()
        };
        if self
            .cache
            .as_ref()
            .is_none_or(|c| c.id != id || c.grid_key != grid_key)
        {
            let computed = {
                let prep = self.tracks[id].prepared.as_ref().expect("prepared");
                let (aid, audio) = self.audio.as_ref().ok_or("no audio loaded")?;
                if *aid != id {
                    return Err("audio loaded for another track".into());
                }
                compute_grid(prep, audio, &grid_req)?
            };
            self.cache = Some(Cache {
                id,
                grid_key,
                grid_json: computed.grid_json,
                features: computed.features,
                duration: computed.track.duration,
            });
        }
        let cache = self.cache.as_ref().expect("cache");
        let phrase_json = compute_phrases(&cache.features, cache.duration, &phrase_params);
        let mut out = self.track_json(id);
        out["grid"] = cache.grid_json.clone();
        if let Some(p) = phrase_json.as_object() {
            for (k, v) in p {
                out[k] = v.clone();
            }
        }
        Ok(out)
    }
}

fn query_get(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<(String, String, String, Vec<u8>)> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let mut end = None;
    loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            end = Some(pos + 4);
            break;
        }
        if buf.len() > 64 * 1024 {
            break;
        }
    }
    let Some(end) = end else {
        return Ok((String::new(), String::new(), String::new(), Vec::new()));
    };
    let head = String::from_utf8_lossy(&buf[..end]).to_string();
    let mut first = head.lines().next().unwrap_or("").split_whitespace();
    let method = first.next().unwrap_or("").to_string();
    let target = first.next().unwrap_or("/").to_string();
    let content_length = head
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k.eq_ignore_ascii_case("content-length") {
                v.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);
    let mut body = buf[end..].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
    }
    body.truncate(content_length);
    Ok((method, target, head, body))
}

fn parse_range(value: &str, len: u64) -> Option<(u64, u64)> {
    if len == 0 {
        return None;
    }
    let spec = value.trim().strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    let start = if a.trim().is_empty() {
        let n: u64 = b.trim().parse().ok()?;
        len.saturating_sub(n)
    } else {
        a.trim().parse().ok()?
    };
    let end = if b.trim().is_empty() {
        len - 1
    } else {
        b.trim().parse::<u64>().ok()?.min(len - 1)
    };
    (start <= end && start < len).then_some((start, end))
}

fn audio_content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("mp3") => "audio/mpeg",
        Some("wav") | Some("wave") => "audio/wav",
        Some("flac") => "audio/flac",
        Some("ogg") | Some("oga") => "audio/ogg",
        Some("m4a") | Some("mp4") | Some("aac") => "audio/mp4",
        Some("aif") | Some("aiff") => "audio/aiff",
        _ => "application/octet-stream",
    }
}

fn serve_audio(stream: &mut TcpStream, method: &str, headers: &str, path: &Path) {
    let len = match std::fs::metadata(path) {
        Ok(m) => m.len(),
        Err(e) => {
            respond(
                stream,
                "404 Not Found",
                "text/plain; charset=utf-8",
                e.to_string().as_bytes(),
            );
            return;
        }
    };
    let range = headers.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.eq_ignore_ascii_case("range")
            .then(|| parse_range(v, len))
            .flatten()
    });
    let (status, start, end, partial) = match range {
        Some((s, e)) => ("206 Partial Content", s, e, true),
        None => ("200 OK", 0, len.saturating_sub(1), false),
    };
    let content_length = if len == 0 { 0 } else { end - start + 1 };
    let mut head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {}\r\nContent-Length: {content_length}\r\nAccept-Ranges: bytes\r\n",
        audio_content_type(path)
    );
    if partial {
        head.push_str(&format!("Content-Range: bytes {start}-{end}/{len}\r\n"));
    }
    head.push_str("Connection: close\r\n\r\n");
    if stream.write_all(head.as_bytes()).is_err() || method == "HEAD" {
        return;
    }
    if let Ok(mut file) = std::fs::File::open(path) {
        if file.seek(SeekFrom::Start(start)).is_ok() {
            let _ = std::io::copy(&mut file.take(content_length), stream);
        }
    }
}

fn handle_connection(
    mut stream: TcpStream,
    app: &Arc<Mutex<App>>,
    paths: &Arc<Vec<(PathBuf, String)>>,
) {
    let (method, target, head, body) = match read_request(&mut stream) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("read: {e}");
            return;
        }
    };
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    match (method.as_str(), path) {
        ("GET", "/") | ("GET", "/index.html") => {
            respond(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                include_str!("tune.html").as_bytes(),
            );
        }
        ("GET", "/favicon.ico") => respond(&mut stream, "204 No Content", "text/plain", b""),
        ("GET", "/api/schema") => {
            let body = schema_json().to_string();
            respond(&mut stream, "200 OK", "application/json", body.as_bytes());
        }
        ("GET", "/api/tracks") => {
            let list: Vec<Value> = paths
                .iter()
                .enumerate()
                .map(|(i, (p, name))| {
                    let rel = p
                        .strip_prefix(std::env::current_dir().unwrap_or_default())
                        .unwrap_or(p);
                    json!({"id": i, "name": name, "path": rel.display().to_string()})
                })
                .collect();
            let body = Value::Array(list).to_string();
            respond(&mut stream, "200 OK", "application/json", body.as_bytes());
        }
        ("GET", "/api/audio") | ("HEAD", "/api/audio") => {
            let id = query_get(query, "id")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            match paths.get(id) {
                Some((p, _)) => serve_audio(&mut stream, &method, &head, p),
                None => respond(&mut stream, "404 Not Found", "text/plain", b"no track"),
            }
        }
        ("GET", "/api/wave") => {
            let id = query_get(query, "id")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            let from: f64 = query_get(query, "from")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0);
            let to: f64 = query_get(query, "to")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0);
            let cols: usize = query_get(query, "cols")
                .and_then(|s| s.parse().ok())
                .unwrap_or(1400)
                .min(4000);
            let res: Result<Value, String> = (|| {
                let mut app = app.lock().unwrap_or_else(|e| e.into_inner());
                app.ensure_prepared(id)?;
                let prep = app.tracks[id].prepared.as_ref().ok_or("not prepared")?;
                let cols = wave_columns(&prep.dsp.waveform, from, to, cols);
                Ok(json!({"from": from, "to": to, "cols": cols}))
            })();
            write_result(&mut stream, res);
        }
        ("POST", "/api/compute") => {
            let res: Result<Value, String> = serde_json::from_slice::<Value>(&body)
                .map_err(|e| format!("bad JSON: {e}"))
                .and_then(|v| {
                    let mut app = app.lock().unwrap_or_else(|e| e.into_inner());
                    app.compute(&v)
                });
            write_result(&mut stream, res);
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}

fn serve(app: App, port: u16) -> Result<(), String> {
    let listener =
        TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("bind port {port}: {e}"))?;
    let paths: Arc<Vec<(PathBuf, String)>> = Arc::new(
        app.tracks
            .iter()
            .map(|t| (t.path.clone(), t.name.clone()))
            .collect(),
    );
    eprintln!(
        "tuner listening on http://127.0.0.1:{port}/ ({} tracks)",
        paths.len()
    );
    let app = Arc::new(Mutex::new(app));
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(s) => s,
            Err(e) => {
                eprintln!("connection: {e}");
                continue;
            }
        };
        let app = Arc::clone(&app);
        let paths = Arc::clone(&paths);
        std::thread::spawn(move || handle_connection(stream, &app, &paths));
    }
    Ok(())
}

fn write_result(stream: &mut TcpStream, res: Result<Value, String>) {
    match res {
        Ok(v) => respond(
            stream,
            "200 OK",
            "application/json",
            v.to_string().as_bytes(),
        ),
        Err(e) => respond(
            stream,
            "500 Internal Server Error",
            "text/plain; charset=utf-8",
            e.as_bytes(),
        ),
    }
}

// ---------------------------------------------------------------------------
// Static gallery of the current default state.
// ---------------------------------------------------------------------------

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn kind_color(kind: &str) -> &'static str {
    match kind {
        "Intro" | "Outro" => "#245a78",
        "Build" => "#9472d5",
        "Drop" => "#ca4b68",
        "Breakdown" => "#e99b68",
        "Chorus" => "#48c5a1",
        "Verse" => "#c9a94e",
        _ => "#6b7280",
    }
}

fn gallery_waveform_svg(
    wave_cols: &[[u8; 4]],
    duration: f64,
    grid_json: &Value,
    phrase_json: &Value,
) -> String {
    let (w, h) = (1400.0f64, 170.0f64);
    let mid = h / 2.0;
    let n = wave_cols.len().max(1) as f64;
    let x_of = |t: f64| (t / duration.max(1e-6) * w).clamp(0.0, w);
    let mut svg = format!(
        "<svg viewBox=\"0 0 {w} {h}\" width=\"100%\" preserveAspectRatio=\"none\" style=\"background:#0d0d0e;border-radius:4px\">"
    );
    // Phrase tinted background.
    if let Some(phrases) = phrase_json.get("phrases").and_then(Value::as_array) {
        for p in phrases {
            let start = p["start"].as_f64().unwrap_or(0.0);
            let end = p["end"].as_f64().unwrap_or(start);
            let kind = p["kind"].as_str().unwrap_or("");
            let x = x_of(start);
            let bw = (x_of(end) - x).max(0.0);
            svg.push_str(&format!(
                "<rect x=\"{x:.1}\" y=\"0\" width=\"{bw:.1}\" height=\"{h}\" fill=\"{}\" opacity=\"0.16\"/>",
                kind_color(kind)
            ));
        }
    }
    // Three band traces, mirrored around the centre.
    for (band, color) in [(0usize, "#e05252"), (1, "#4bbf73"), (2, "#4f8de8")] {
        let mut d = String::new();
        for (i, col) in wave_cols.iter().enumerate() {
            let x = (i as f64 + 0.5) / n * w;
            let amp = (f64::from(col[band]) / 255.0) * (h * 0.48);
            if amp < 0.15 {
                continue;
            }
            d.push_str(&format!("M{x:.1} {:.1}V{:.1}", mid - amp, mid + amp));
        }
        svg.push_str(&format!(
            "<path d=\"{d}\" stroke=\"{color}\" stroke-width=\"{:.2}\" opacity=\"0.75\" fill=\"none\"/>",
            w / n + 0.2
        ));
    }
    // Faint beats and brighter bar lines.
    if let Some(beats) = grid_json.get("beats").and_then(Value::as_array) {
        for b in beats {
            let Some(t) = b.as_f64() else { continue };
            let x = x_of(t);
            svg.push_str(&format!(
                "<line x1=\"{x:.1}\" y1=\"0\" x2=\"{x:.1}\" y2=\"{h}\" stroke=\"#e8e8ea\" stroke-width=\"0.5\" opacity=\"0.10\"/>"
            ));
        }
    }
    if let Some(bars) = grid_json.get("bars").and_then(Value::as_array) {
        for (i, b) in bars.iter().enumerate() {
            let Some(t) = b.as_f64() else { continue };
            let x = x_of(t);
            let op = if i % 4 == 0 { 0.55 } else { 0.28 };
            svg.push_str(&format!(
                "<line x1=\"{x:.1}\" y1=\"0\" x2=\"{x:.1}\" y2=\"{h}\" stroke=\"#f0b35b\" stroke-width=\"1\" opacity=\"{op}\"/>"
            ));
        }
    }
    // Cuts.
    if let Some(cuts) = phrase_json.get("cuts").and_then(Value::as_array) {
        for c in cuts.iter().skip(1) {
            let bar = c.as_u64().unwrap_or(0) as usize;
            let starts = phrase_json
                .pointer("/features/starts")
                .and_then(Value::as_array);
            let t = starts
                .and_then(|a| a.get(bar))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let x = x_of(t);
            svg.push_str(&format!(
                "<line x1=\"{x:.1}\" y1=\"0\" x2=\"{x:.1}\" y2=\"{h}\" stroke=\"#ffffff\" stroke-width=\"1.5\" opacity=\"0.8\"/>"
            ));
        }
    }
    svg.push_str("</svg>");
    svg
}

fn gallery(out: &Path, files: Vec<PathBuf>) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut html = String::from(
        "<!doctype html><meta charset=utf-8><title>openDJ current beat grids and phrases</title>\n\
         <style>\n\
         body { background:#0d0d0e; color:#e8e8ea; font:14px system-ui,sans-serif; margin:24px; max-width:1500px; }\n\
         h1 { font-size:20px; font-weight:600; }\n\
         h2 { font-size:16px; margin-top:36px; border-top:1px solid #2c2c2f; padding-top:16px; }\n\
         .meta { color:#a8a8ad; font-size:12px; margin:4px 0 12px; line-height:1.5; }\n\
         .bar { display:flex; height:18px; margin:8px 0 4px; gap:2px; }\n\
         .block { display:flex; align-items:center; justify-content:center; min-width:0; border-radius:2px; font-size:10px; font-weight:600; white-space:nowrap; overflow:hidden; }\n\
         .block span { padding:0 4px; }\n\
         table { border-collapse:collapse; font-size:12px; margin:8px 0 0; width:100%; }\n\
         th, td { text-align:left; padding:3px 10px 3px 0; border-bottom:1px solid #1f1f22; }\n\
         th { color:#a8a8ad; font-weight:500; }\n\
         .caption { color:#a8a8ad; font-size:12px; margin:2px 0 10px; }\n\
         </style>\n\
         <h1>openDJ current beat grids and phrases</h1>\n\
         <div class=caption>Default Params (the app's analyzer): Beat This! grids where its models are present, inferred meter, bar/phrase cuts and labels. Beat lines faint, bar lines amber, cuts white, phrases tinted. Bars count from the track's first whole bar.</div>\n",
    );
    for (idx, path) in files.iter().enumerate() {
        let (prep, audio) = match prepare_track(path) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("skipped {}: {e}", path.display());
                continue;
            }
        };
        let computed = compute_grid(&prep, &audio, &GridRequest::default())?;
        let phrase_json =
            compute_phrases(&computed.features, prep.duration, &PhraseParams::default());
        let cols = wave_columns(&prep.dsp.waveform, 0.0, prep.duration, 1400);
        let grid = &computed.grid_json;
        let diag = grid
            .get("diag")
            .filter(|d| !d.is_null())
            .map(|d| {
                format!(
                    " &middot; on-grid {:.0}% &middot; median beat error {:.0} ms &middot; bar 1 share {:.0}%",
                    100.0 * d["on_grid"].as_f64().unwrap_or(0.0),
                    1000.0 * d["median_error"].as_f64().unwrap_or(0.0),
                    100.0 * d["phase_share"].as_f64().unwrap_or(0.0),
                )
            })
            .unwrap_or_default();
        html.push_str(&format!(
            "<h2>{}</h2>\n<div class=meta>{:.2} BPM &middot; {} beats/bar &middot; first beat {:.3} s &middot; {:.1} s &middot; {} bars &middot; grid {} ({}) &middot; unsure {}{}</div>\n",
            html_escape(&prep.name),
            grid["bpm"].as_f64().unwrap_or(0.0),
            grid["meter"].as_f64().unwrap_or(4.0) as i64,
            grid["first_beat"].as_f64().unwrap_or(0.0),
            prep.duration,
            computed.features.levels.len(),
            grid["source"].as_str().unwrap_or("?"),
            grid["mode"].as_str().unwrap_or("?"),
            grid["unsure"].as_bool().unwrap_or(false),
            diag,
        ));
        let phrase_d = phrase_json
            .get("diagnostics")
            .cloned()
            .unwrap_or(Value::Null);
        let measured = &phrase_d["measured"];
        let period = measured["period"].as_u64().map_or_else(
            || "none (8/16 fallback)".to_string(),
            |p| format!("{p} bars"),
        );
        let cands: Vec<String> = measured["candidates"]
            .as_array()
            .into_iter()
            .flatten()
            .take(4)
            .map(|c| {
                format!(
                    "{} ({:.2})",
                    c["period"].as_u64().unwrap_or(0),
                    c["score"].as_f64().unwrap_or(0.0)
                )
            })
            .collect();
        let phrase_count = phrase_json["phrases"].as_array().map_or(0, Vec::len);
        html.push_str(&format!(
            "<div class=meta>phrases {} &middot; period {} &middot; phase {} (est {}) &middot; candidates {}</div>\n",
            phrase_count,
            period,
            phrase_d["phase"].as_u64().unwrap_or(0),
            phrase_d["phase_estimate"].as_u64().unwrap_or(0),
            if cands.is_empty() { "none".to_string() } else { cands.join(", ") },
        ));
        html.push_str(&gallery_waveform_svg(
            &cols,
            prep.duration,
            grid,
            &phrase_json,
        ));
        // Phrase bar.
        html.push_str("<div class=bar>");
        let phrases = phrase_json["phrases"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        for (i, p) in phrases.iter().enumerate() {
            let start = p["start"].as_f64().unwrap_or(0.0);
            let end = p["end"].as_f64().unwrap_or(start);
            let kind = p["kind"].as_str().unwrap_or("");
            let pct = (end - start).max(0.0) / prep.duration.max(1e-6) * 100.0;
            let color = kind_color(kind);
            let bg = if i == 0 {
                color.to_string()
            } else {
                format!("{color}55")
            };
            html.push_str(&format!(
                "<div class=block style=\"width:{pct:.3}%;background:{bg};color:#e8e8ea\" title=\"bar {} ({}) &middot; {:.1}-{:.1} s &middot; energy {}\"><span>{}</span></div>",
                p["bar"].as_u64().unwrap_or(0) + 1,
                kind,
                start,
                end,
                p["energy"].as_u64().unwrap_or(0),
                kind
            ));
        }
        html.push_str("</div>\n");
        html.push_str("<table><tr><th>#</th><th>bar</th><th>start</th><th>end</th><th>kind</th><th>bars</th><th>energy</th></tr>\n");
        for (i, p) in phrases.iter().enumerate() {
            let bar = p["bar"].as_u64().unwrap_or(0) as usize;
            let start = p["start"].as_f64().unwrap_or(0.0);
            let end = p["end"].as_f64().unwrap_or(start);
            let bars = p
                .get("bar")
                .and_then(Value::as_u64)
                .map(|b| {
                    let next = phrases
                        .get(i + 1)
                        .and_then(|n| n["bar"].as_u64())
                        .unwrap_or(computed.features.levels.len() as u64);
                    next.saturating_sub(b)
                })
                .unwrap_or(0);
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{:.1} s</td><td>{:.1} s</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                i + 1,
                bar + 1,
                start,
                end,
                p["kind"].as_str().unwrap_or(""),
                bars,
                p["energy"].as_u64().unwrap_or(0),
            ));
        }
        html.push_str("</table>\n");
        eprintln!(
            "[{}/{}] {}: {:.2} BPM, {} beats/bar, {} phrases",
            idx + 1,
            files.len(),
            prep.name,
            grid["bpm"].as_f64().unwrap_or(0.0),
            grid["meter"].as_f64().unwrap_or(4.0) as i64,
            phrase_count
        );
    }
    let index = out.join("index.html");
    std::fs::write(&index, html).map_err(|e| format!("{}: {e}", index.display()))?;
    eprintln!("wrote {}", index.display());
    Ok(())
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut port = 8765u16;
    let mut gallery_dir: Option<PathBuf> = None;
    let mut paths: Vec<PathBuf> = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => {
                port = args.next().and_then(|s| s.parse().ok()).unwrap_or_else(|| {
                    eprintln!("--port needs a number");
                    std::process::exit(2);
                });
            }
            "--gallery" => {
                gallery_dir = Some(PathBuf::from(args.next().unwrap_or_else(|| {
                    eprintln!("--gallery needs an output folder");
                    std::process::exit(2);
                })));
            }
            "-h" | "--help" => {
                eprintln!(
                    "usage: tune [--port PORT] [DIR_OR_FILE...]\n       tune --gallery OUT_DIR [DIR_OR_FILE...]"
                );
                return;
            }
            _ => paths.push(PathBuf::from(a)),
        }
    }
    if paths.is_empty() {
        if let Some(home) = std::env::var_os("HOME") {
            paths.push(PathBuf::from(home).join("music"));
        } else {
            paths.push(PathBuf::from("."));
        }
    }
    let mut files = Vec::new();
    for p in &paths {
        collect_audio(p, &mut files);
    }
    if files.is_empty() {
        eprintln!("no audio files found in the given paths");
        std::process::exit(1);
    }
    files.sort();
    files.dedup();
    if let Some(out) = gallery_dir {
        if let Err(e) = gallery(&out, files) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let app = App::new(files);
    if let Err(e) = serve(app, port) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
