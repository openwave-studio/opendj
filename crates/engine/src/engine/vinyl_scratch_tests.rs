//! How far a deck ends up from its record after scratching: the drift a DJ
//! sees as the cue sticker no longer lining up with the sound.
//!
//! A hand moves the record through strokes that end where they began, with
//! the needle's level following the record's speed as a cartridge's does
//! (a slow drag is quiet, a held record silent; the needle alone, without
//! the bass a phono stage gives back) and some surface noise.
//! Afterwards the record plays on, and the deck should be as far into the
//! track as before the strokes plus the time played. What it is off by is
//! the drift.
//!
//! The bound is some ten times what the decoder and follower do today on
//! this signal, so a change that makes drift worse fails here. A generated signal is
//! cleaner than a record: these say nothing about a real turntable.

use super::vinyl_tests::{control, rig, set, Turntable, BUFFER, SR};
use super::*;
use crate::vinyl::{MODE_RELATIVE, STATUS_OK};

/// The most either mode may be off by after a stroke, in seconds. Before
/// relative mode made up lost motion from the record's position it was off
/// by 29, 27, 73 and 143 ms over the four strokes; both modes now measure
/// under 1 ms.
const MOST: f64 = 0.01;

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

/// Where the needle starts, in milliseconds. The drift of one run turns on
/// where in the carrier each stroke turns round, so every stroke is played
/// from each of these and the worst counts.
const STARTS: [f64; 3] = [10_000.0, 10_000.37, 23_456.7];

/// The most the deck is off by, in seconds, after `seconds` of `hand` with
/// the record playing before and after, over [`STARTS`]. `relative` picks
/// the mode, which the deck must still be in at the end, reading the
/// record's position.
fn drift(hand: Hand, seconds: f64, relative: bool) -> f64 {
    let mode = if relative { MODE_RELATIVE as f64 } else { 0.0 };
    let mut worst = 0.0f64;
    for start in STARTS {
        let (reg, mut engine, _input, mut tt) = rig();
        tt.generator.set_position_ms(start);
        tt.generator.cartridge = true;
        // The fastest stroke, at three times the speed, stays under full
        // scale.
        tt.generator.level = 0.3;
        tt.generator.noise = 0.003;
        set(&reg, "vinylcontrol_mode", mode);
        play(&mut engine, &mut tt, 2.0);
        let ahead = engine.decks[0].seconds() - tt.seconds();
        scratch(&mut engine, &mut tt, hand, seconds);
        // In relative mode, half a second after the hand lets go the tune
        // is at the record's speed to within 1 %, whatever is still being
        // made up. Absolute mode pulls onto the record faster.
        play(&mut engine, &mut tt, 0.5);
        let speed = engine.decks[0].velocity;
        assert!(!relative || (speed - 1.0).abs() < 0.0105, "speed {speed}");
        play(&mut engine, &mut tt, 1.5);
        assert_eq!(control(&reg, "vinylcontrol_mode"), mode);
        assert_eq!(control(&reg, "vinylcontrol_status"), STATUS_OK);
        let off = engine.decks[0].seconds() - tt.seconds() - ahead;
        eprintln!("  from {start} ms: {:+.1} ms", off * 1000.0);
        worst = worst.max(off.abs());
    }
    worst
}

/// Every stroke with its name and the seconds to play it for: whole cycles
/// to within a buffer, so the record ends about where it began. The drift
/// is counted from where it does end.
const STROKES: [(&str, Hand, f64); 4] = [
    ("baby", baby, 15.0),
    ("fast", fast, 15.0),
    ("slow drag", slow_drag, 16.5),
    ("hold", hold, 15.0),
];

#[test]
fn absolute_mode_comes_back_to_the_record_after_scratching() {
    for (name, hand, seconds) in STROKES {
        let off = drift(hand, seconds, false);
        eprintln!("absolute, {name}: {:.1} ms", off * 1000.0);
        assert!(off < MOST, "{name}: {off}");
    }
}

#[test]
fn relative_mode_keeps_the_sticker_through_scratching() {
    for (name, hand, seconds) in STROKES {
        let off = drift(hand, seconds, true);
        eprintln!("relative, {name}: {:.1} ms", off * 1000.0);
        assert!(off < MOST, "{name}: {off}");
    }
}
