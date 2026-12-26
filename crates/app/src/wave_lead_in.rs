//! Settings › Appearance › Waveforms › Grid before first beat: Full, Dimmed
//! or Hidden.
//!
//! On a track whose beat grid starts after a quiet pickup (see
//! `BeatGrid::start`), the large waveform's beat and bar lines before the
//! first beat draw in full, dimmed, or not at all. Dimmed shows where the
//! music's grid starts while keeping the bars to set a cue or loop in the
//! lead-in. Every other track draws all its lines in full.

use opendj_i18n::tr_static_in;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use crate::settings;

pub const KEY: &str = "waveform_lead_in";
pub const LABELS: [&str; 3] = [
    tr_static_in!("lead-in", "Full"),
    tr_static_in!("lead-in", "Dimmed"),
    tr_static_in!("lead-in", "Hidden"),
];
const DIMMED: usize = 1;
/// How strongly each choice draws the lines before the first beat.
const STRENGTH: [f32; 3] = [1.0, 0.35, 0.0];

static CHOICE: AtomicUsize = AtomicUsize::new(DIMMED);

/// Reads the saved choice; once at start.
pub fn load() {
    let i = settings::number(KEY, DIMMED as f64).max(0.0) as usize;
    CHOICE.store(i.min(LABELS.len() - 1), Ordering::Relaxed);
}

/// Which of [`LABELS`] is picked.
pub fn choice() -> usize {
    CHOICE.load(Ordering::Relaxed)
}

/// Picks one of [`LABELS`] and saves it.
pub fn choose(index: usize) {
    let index = index.min(LABELS.len() - 1);
    CHOICE.store(index, Ordering::Relaxed);
    settings::set(KEY, json!(index));
}

/// What a large waveform draws before `start`, a track's first beat after
/// a pickup: its lines at the picked strength; none (all in full) for a
/// grid that runs back to the start, or while the grid is edited.
pub fn lead_in(start: Option<f64>, grid_edit: bool) -> Option<(f64, f32)> {
    let strength = STRENGTH[choice().min(STRENGTH.len() - 1)];
    start
        .filter(|_| !grid_edit && strength < 1.0)
        .map(|s| (s, strength))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_pickup_start_dims_and_never_while_editing() {
        CHOICE.store(DIMMED, Ordering::Relaxed);
        assert_eq!(lead_in(None, false), None);
        assert_eq!(lead_in(Some(0.75), false), Some((0.75, 0.35)));
        assert_eq!(lead_in(Some(0.75), true), None);
        CHOICE.store(0, Ordering::Relaxed);
        assert_eq!(lead_in(Some(0.75), false), None);
        CHOICE.store(2, Ordering::Relaxed);
        assert_eq!(lead_in(Some(0.75), false), Some((0.75, 0.0)));
        CHOICE.store(DIMMED, Ordering::Relaxed);
    }
}
