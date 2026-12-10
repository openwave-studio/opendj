//! Settings › Analysis: storage policy and a small comparison of both modes.

use super::*;
use opendj_engine::background;

pub(crate) fn apply_analysis_cache_settings() {
    cache::set_compact_analysis(settings::flag("compact_analysis_cache", false));
}

#[derive(Default)]
pub(super) struct AnalysisCache {
    result: Option<Receiver<String>>,
    note: String,
    armed: bool,
}

impl AnalysisCache {
    pub(super) fn disarm(&mut self) {
        self.armed = false;
    }

    pub(super) fn poll(&mut self) -> bool {
        let Some(result) = &self.result else {
            return false;
        };
        let note = match result.try_recv() {
            Ok(note) => note,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => "The analysis task did not finish.".into(),
        };
        self.result = None;
        self.note = note;
        true
    }

    pub(super) fn items(&self) -> Vec<PrefItem> {
        let compact = cache::compact_analysis_enabled();
        let mut rows = vec![
            PrefItem {
                choices: strings(&["Fast loading", "Save space"]),
                chosen: i32::from(compact),
                ..item(
                    "compact_analysis_cache",
                    SEGMENTED,
                    "Analysis cache",
                    "Fast loading keeps the detailed waveform on disk. Save space keeps a small \
                     waveform and the musical results, and rebuilds the detail when a track loads.",
                )
            },
            PrefItem {
                action: if self.result.is_some() { "" } else { "Run" }.into(),
                ..item(
                    "analysis_cache_benchmark",
                    BUTTON,
                    "Compare both modes",
                    "Measures the size and waveform loading time for a 20-second sample.",
                )
            },
        ];
        if compact {
            rows.push(PrefItem {
                action: if self.result.is_some() {
                    ""
                } else if self.armed {
                    "Confirm"
                } else {
                    "Compact…"
                }
                .into(),
                ..item(
                    "analysis_cache_compact",
                    BUTTON,
                    "Compact existing cache",
                    if self.armed {
                        "Replace detailed waveforms with smaller copies. Detail will be rebuilt as tracks load."
                    } else {
                        "Reclaim disk space from tracks already analysed. Tempos, grids, keys and stems stay."
                    },
                )
            });
        }
        if !self.note.is_empty() {
            rows.push(item("", NOTE, "Analysis cache result", &self.note));
        }
        rows
    }
}

impl Prefs {
    pub(super) fn analysis_cache_pressed(&mut self, id: &str) -> bool {
        let compact = id == "analysis_cache_compact";
        if !compact && id != "analysis_cache_benchmark" {
            return false;
        }
        let state = &mut self.analysis_cache;
        if state.result.is_some() || (compact && !cache::compact_analysis_enabled()) {
            return true;
        }
        if compact && !state.armed {
            state.armed = true;
            self.refresh();
            return true;
        }
        state.disarm();
        if background::playing_anywhere() {
            state.note = "Stop playback before running this task.".into();
        } else {
            let (tx, rx) = mpsc::channel();
            state.result = Some(rx);
            state.note = if compact {
                "Compacting…"
            } else {
                "Measuring…"
            }
            .into();
            std::thread::spawn(move || {
                background::lower_priority();
                let note = if compact {
                    compact_cache()
                } else {
                    benchmark()
                };
                let _ = tx.send(note);
            });
        }
        self.refresh();
        true
    }
}

fn compact_cache() -> String {
    match cache::compact_existing_analysis(|| {
        cache::compact_analysis_enabled() && !background::playing_anywhere()
    }) {
        Ok((count, bytes, skipped)) => {
            let mut note = format!("Compacted {count} entries and saved {}.", size(bytes));
            if skipped > 0 {
                note.push_str(&format!(
                    " Left {skipped} unreadable or older entries as they were."
                ));
            }
            if background::playing_anywhere() || !cache::compact_analysis_enabled() {
                note.push_str(" Stopped early. Run it again to continue.");
            }
            note
        }
        Err(error) => format!("Couldn't compact the analysis cache: {error}"),
    }
}

fn benchmark() -> String {
    match cache::benchmark_analysis_cache() {
        Ok(sample) => format!(
            "Fast loading: {:.1} KiB, {:.1} ms. Save space: {:.1} KiB, {:.1} ms. Fresh analysis: {:.1} ms. \
             Times are for the sample in memory.",
            sample.full_bytes as f64 / 1024.0,
            sample.full_read.as_secs_f64() * 1000.0,
            sample.compact_bytes as f64 / 1024.0,
            sample.compact_read_and_restore.as_secs_f64() * 1000.0,
            sample.fresh_analysis.as_secs_f64() * 1000.0,
        ),
        Err(error) => format!("Couldn't run the analysis benchmark: {error}"),
    }
}
