//! Shows the grid each mode fits to Beat This!'s beats for audio files,
//! next to a reference tempo when one is given:
//! `cargo run --release -p opendj-engine --example grid_check -- FILE[=BPM]...`
//! (models from `OPENDJ_MODELS`). For each mode: the tempo sections, the
//! main tempo and how far it is from the reference, and the share of the
//! detected beats that fall on the grid.

use std::path::Path;

use opendj_engine::analysis::{self, TempoHint};
use opendj_engine::gridfit::{self, GridMode};
use opendj_engine::{beatthis, decode};

fn main() {
    for arg in std::env::args().skip(1) {
        let (path, reference) = match arg.rsplit_once('=') {
            Some((p, b)) => (p.to_string(), b.parse::<f64>().ok()),
            None => (arg.clone(), None),
        };
        let audio = match decode::decode(Path::new(&path)) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("{path}: {e}");
                continue;
            }
        };
        let mut a = analysis::analyse(&audio, None);
        let dsp = (a.bpm, a.grid.markers().len());
        if let Err(e) = beatthis::refine(&mut a, &audio, None) {
            eprintln!("{path}: {e}");
            continue;
        }
        let name = Path::new(&path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        if let Ok(dir) = std::env::var("GRID_DUMP") {
            let text = |v: &[f64]| v.iter().map(|t| format!("{t:.4}\n")).collect::<String>();
            let _ = std::fs::write(format!("{dir}/{name}.beats"), text(&a.beats));
            let _ = std::fs::write(format!("{dir}/{name}.downbeats"), text(&a.downbeats));
        }
        println!(
            "\n{name}  ({:.0} s, {} beats, {} downbeats; standard {:.2} BPM in {} sections){}",
            audio.duration(),
            a.beats.len(),
            a.downbeats.len(),
            dsp.0,
            dsp.1,
            reference.map_or(String::new(), |r| format!("; reference {r} BPM"))
        );
        for mode in [GridMode::Auto, GridMode::Fixed, GridMode::Flexible] {
            let hint = TempoHint {
                mode,
                ..TempoHint::from(None)
            };
            let mut b = a.clone();
            if beatthis::refit(&mut b, audio.duration(), hint).is_err() {
                continue;
            }
            let share = gridfit::share_on(&a.beats, &b.grid);
            let err = reference.map_or(String::new(), |r| {
                let ratio = b.bpm / r;
                let near = [0.5, 2.0 / 3.0, 0.75, 1.0, 4.0 / 3.0, 1.5, 2.0]
                    .into_iter()
                    .min_by(|x, y| (ratio / x - 1.0).abs().total_cmp(&(ratio / y - 1.0).abs()))
                    .unwrap();
                format!("  tempo {:+.1}% (x{near:.2})", 100.0 * (ratio / near - 1.0))
            });
            let sections: Vec<String> = b
                .grid
                .markers()
                .iter()
                .take(8)
                .map(|m| format!("{:.0}s@{:.1}", m.seconds, m.bpm))
                .collect();
            println!(
                "  {:<8} {:>7.2} BPM  first beat {:>6.3}  on grid {:>3.0}%  unsure {:<5}{}  [{}{}]",
                mode.name(),
                b.bpm,
                b.first_beat,
                100.0 * share,
                b.grid_unsure,
                err,
                sections.join(" "),
                if b.grid.markers().len() > 8 {
                    " …"
                } else {
                    ""
                }
            );
        }
    }
}
