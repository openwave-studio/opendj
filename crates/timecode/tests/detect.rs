//! Finding the record, its speed and cable faults from generated timecode.

use std::sync::Arc;

use opendj_timecode::{
    detect, Decoder, Fault, Format, Generator, Lookup, RecordSpeed, Settings, Side, Wiring,
};

const RATE: u32 = 48_000;

/// A second and a half of `format` at `speed` times normal speed, as it
/// comes off the record.
fn record(format: Format, speed: f64, level: f32) -> Vec<f32> {
    let mut tone = Generator::new(Arc::new(Lookup::build(format)), RATE);
    tone.set_position_ms(60_000.0);
    tone.level = level;
    tone.noise = level * 0.01;
    let mut out = vec![0.0f32; 2 * RATE as usize * 3 / 2];
    tone.render(speed, &mut out);
    out
}

/// `frames` as they arrive through crossed cables, with the left or the
/// right side's wires the wrong way round, or both.
fn through(frames: &mut [f32], swapped: bool, left: bool, right: bool) {
    for f in frames.as_chunks_mut::<2>().0 {
        let (mut l, mut r) = (f[0], f[1]);
        if left {
            l = -l;
        }
        if right {
            r = -r;
        }
        *f = if swapped { [r, l] } else { [l, r] };
    }
}

fn find(frames: &[f32]) -> Result<opendj_timecode::Detection, Fault> {
    detect(frames, RATE, |f| Arc::new(Lookup::build(f)))
}

/// The formats the generator renders, but for the MixVibes 7-inch, which
/// is the start of the 12-inch and found as that.
fn formats() -> impl Iterator<Item = Format> {
    Format::ALL
        .into_iter()
        .filter(|f| !f.is_traktor_mk2() && *f != Format::Mixvibes7Inch)
}

#[test]
fn every_record_is_found_at_33_and_45() {
    for format in formats() {
        for (speed, factor) in [(RecordSpeed::Rpm33, 1.0), (RecordSpeed::Rpm45, 1.35)] {
            for pitch in [0.92, 1.0, 1.08] {
                let found = find(&record(format, factor * pitch, 0.5))
                    .unwrap_or_else(|e| panic!("{format:?} {speed:?} {pitch}: {e:?}"));
                assert_eq!(
                    (found.format, found.speed, found.wiring),
                    (format, speed, Wiring::STRAIGHT),
                    "{format:?} {speed:?} {pitch}"
                );
                assert!((found.pitch - pitch).abs() < 0.01, "{}", found.pitch);
                assert!(!found.phono);
            }
        }
    }
}

#[test]
fn cable_faults_are_found_and_put_right() {
    for format in formats() {
        for n in 0..8 {
            let (swapped, left, right) = (n & 1 != 0, n & 2 != 0, n & 4 != 0);
            let mut frames = record(format, 1.0, 0.5);
            through(&mut frames, swapped, left, right);
            let found = find(&frames)
                .unwrap_or_else(|e| panic!("{format:?} {swapped} {left} {right}: {e:?}"));
            // Both sides reversed reads as neither.
            let wiring = Wiring {
                swapped,
                reversed: left != right,
            };
            assert_eq!(
                (found.format, found.wiring),
                (format, wiring),
                "{swapped} {left} {right}"
            );
            assert!((found.pitch - 1.0).abs() < 0.01);
            // Put right as found, the record's own decoder reads it.
            let lookup = Arc::new(Lookup::build(format));
            let mut settings = Settings::new(RATE);
            settings.wiring = found.wiring;
            let mut decoder = Decoder::new(lookup, settings);
            decoder.submit_f32(&frames);
            let at = decoder.position().expect("position").ms;
            assert!((at - 61_500).abs() < 50, "{at}");
        }
    }
}

#[test]
fn a_mixvibes_seven_inch_is_found_as_the_twelve_inch() {
    let found = find(&record(Format::Mixvibes7Inch, 1.0, 0.5)).unwrap();
    assert_eq!(found.format, Format::MixvibesV2);
}

#[test]
fn phono_level_is_found() {
    let found = find(&record(Format::SeratoA, 1.0, 0.008)).unwrap();
    assert!(found.phono);
    assert_eq!(found.format, Format::SeratoA);
}

#[test]
fn level_faults_are_named() {
    assert_eq!(
        find(&vec![0.0; 2 * RATE as usize * 2]),
        Err(Fault::NoSignal)
    );
    // A line source on a phono input: forty times too loud, cut off.
    let mut loud = record(Format::SeratoA, 1.0, 0.5);
    for v in &mut loud {
        *v = (*v * 40.0).clamp(-1.0, 1.0);
    }
    assert_eq!(find(&loud), Err(Fault::TooLoud));
    // The right side hanging by a thread.
    let mut weak = record(Format::SeratoA, 1.0, 0.5);
    for f in weak.as_chunks_mut::<2>().0 {
        f[1] *= 0.1;
    }
    assert_eq!(find(&weak), Err(Fault::Weak(Side::Right)));
    // Music.
    let music: Vec<f32> = (0..2 * RATE as usize * 2)
        .map(|i| ((i / 2) as f32 * 0.03).sin() * 0.3)
        .collect();
    assert_eq!(find(&music), Err(Fault::Unknown));
}
