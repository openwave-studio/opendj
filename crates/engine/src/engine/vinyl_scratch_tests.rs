//! How far a deck ends up from its record after scratching: the drift a DJ
//! sees as the cue sticker no longer lining up with the sound.
//!
//! A hand moves the record through strokes that end where they began, with
//! the needle's level following the record's speed as a cartridge's does
//! (a slow drag is quiet, a held record silent) and some surface noise.
//! Afterwards the record plays on, and the deck should be as far into the
//! track as before the strokes plus the time played. What it is off by is
//! the drift.
//!
//! The bounds are what the decoder and follower do today on this signal,
//! with room to spare, so a change that makes drift worse fails here and
//! one that makes it better can tighten them. A generated signal is
//! cleaner than a record: these say nothing about a real turntable.

use super::vinyl_tests::{rig, set, Turntable, BUFFER, SR};
use super::*;
use crate::vinyl::MODE_RELATIVE;

/// Frames the hand's speed is held for: 1.3 ms.
const STEP: usize = 64;

/// The record's speed `t` seconds into a stroke cycle.
type Hand = fn(f64) -> f64;

/// A baby scratch: forward and back twice a second, up to 1.5× speed.
fn baby(t: f64) -> f64 {
    1.5 * (std::f64::consts::TAU * 2.0 * t).sin()
}

/// Fast cuts: four a second, up to 3× speed.
fn fast(t: f64) -> f64 {
    3.0 * (std::f64::consts::TAU * 4.0 * t).sin()
}

/// A quick push forward, then a slow drag back over a second, which a
/// cartridge barely hears.
fn slow_drag(t: f64) -> f64 {
    let t = t % 1.1;
    if t < 0.1 {
        2.0
    } else {
        -0.2
    }
}

/// A stroke out, the record held still for half a second, and back.
fn hold(t: f64) -> f64 {
    let t = t % 1.0;
    if t < 0.25 {
        1.0
    } else if t < 0.75 {
        0.0
    } else {
        -1.0
    }
}

/// Plays `seconds` with the hand on the record, a buffer at a time with the
/// speed changing inside it.
fn scratch(engine: &mut Engine, tt: &mut Turntable, hand: Hand, seconds: f64) {
    let mut out = vec![0.0f32; BUFFER * 2];
    let mut buf = vec![0.0f32; BUFFER * 2];
    let mut frame = 0usize;
    for _ in 0..(seconds * SR / BUFFER as f64).round() as usize {
        for chunk in buf.chunks_mut(STEP * 2) {
            tt.generator.render(hand(frame as f64 / SR), chunk);
            frame += STEP;
        }
        for &v in &buf {
            let _ = tt.tx.push(v);
        }
        engine.process(&mut out, 2);
    }
}

/// Plays the record untouched for `seconds`.
fn play(engine: &mut Engine, tt: &mut Turntable, seconds: f64) {
    scratch(engine, tt, |_| 1.0, seconds);
}

/// Seconds the deck is off by after `seconds` of `hand`, with
/// the record playing before and after. `relative` picks the mode.
fn drift(hand: Hand, seconds: f64, relative: bool) -> f64 {
    let (reg, mut engine, _input, mut tt) = rig();
    tt.generator.cartridge = true;
    tt.generator.noise = 0.003;
    if relative {
        set(&reg, "vinylcontrol_mode", MODE_RELATIVE as f64);
    }
    play(&mut engine, &mut tt, 2.0);
    let ahead = engine.decks[0].seconds() - tt.seconds();
    scratch(&mut engine, &mut tt, hand, seconds);
    play(&mut engine, &mut tt, 2.0);
    engine.decks[0].seconds() - tt.seconds() - ahead
}

/// Every stroke with its name, the seconds to play it for (whole cycles, so
/// the record ends where it began) and the most relative mode may drift
/// over them, in seconds. Measured 2027-01-01: 4, 35, 74 and 117 ms.
const STROKES: [(&str, Hand, f64, f64); 4] = [
    ("baby", baby, 15.0, 0.015),
    ("fast", fast, 15.0, 0.06),
    ("slow drag", slow_drag, 16.5, 0.11),
    ("hold", hold, 15.0, 0.17),
];

#[test]
fn absolute_mode_comes_back_to_the_record_after_scratching() {
    for (name, hand, seconds, _) in STROKES {
        let off = drift(hand, seconds, false);
        eprintln!("absolute, {name}: {:+.1} ms", off * 1000.0);
        assert!(off.abs() < 0.03, "{name}: {off}");
    }
}

#[test]
fn relative_mode_drift_after_scratching_stays_within_todays() {
    for (name, hand, seconds, most) in STROKES {
        let off = drift(hand, seconds, true);
        eprintln!("relative, {name}: {:+.1} ms", off * 1000.0);
        assert!(off.abs() < most, "{name}: {off}");
    }
}
