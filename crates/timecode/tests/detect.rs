//! Finding the record, its speed and cable faults from generated timecode.

use std::sync::{Arc, Mutex};

use opendj_timecode::{
    detect, Decoder, Fault, Format, Generator, Lookup, RecordSpeed, Settings, Side, Wiring,
};

const RATE: u32 = 48_000;

/// Each format's table, built once for all the tests.
fn table(format: Format) -> Arc<Lookup> {
    static TABLES: Mutex<Vec<Arc<Lookup>>> = Mutex::new(Vec::new());
    let mut tables = TABLES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = tables.iter().find(|t| t.format() == format) {
        return t.clone();
    }
    let t = Arc::new(Lookup::build(format));
    tables.push(t.clone());
    t
}

/// A second and a half of `format` at `speed` times normal speed, as it
/// comes off the record, at `rate` with `noise` times its level of noise.
fn record_at(format: Format, speed: f64, level: f32, rate: u32, noise: f32) -> Vec<f32> {
    let mut tone = Generator::new(table(format), rate);
    tone.set_position_ms(60_000.0);
    tone.level = level;
    tone.noise = level * noise;
    let mut out = vec![0.0f32; 2 * rate as usize * 3 / 2];
    tone.render(speed, &mut out);
    out
}

fn record(format: Format, speed: f64, level: f32) -> Vec<f32> {
    record_at(format, speed, level, RATE, 0.01)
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
    detect(frames, RATE, table)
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

#[test]
fn a_noisy_record_is_found_at_every_sample_rate() {
    // As much noise as the decoder itself still reads a position through:
    // at 96 kHz and up it loses it sooner (noise in every sample).
    for (rate, noise) in [
        (44_100, 0.05),
        (44_100, 0.1),
        (48_000, 0.1),
        (96_000, 0.05),
        (192_000, 0.02),
    ] {
        for format in [Format::SeratoA, Format::TraktorA] {
            let frames = record_at(format, 1.0, 0.5, rate, noise);
            let found = detect(&frames, rate, table)
                .unwrap_or_else(|e| panic!("{format:?} {rate} {noise}: {e:?}"));
            assert_eq!(
                (found.format, found.speed, found.wiring),
                (format, RecordSpeed::Rpm33, Wiring::STRAIGHT),
                "{format:?} {rate} {noise}"
            );
        }
    }
}

#[test]
fn a_needle_lowered_late_is_still_found() {
    // Nothing for the first 0.3 s, then the record.
    let mut frames = record(Format::SeratoA, 1.0, 0.5);
    frames[..2 * RATE as usize * 3 / 10].fill(0.0);
    let found = find(&frames).expect("found");
    assert_eq!(found.format, Format::SeratoA);
    assert_eq!(found.wiring, Wiring::STRAIGHT);
}

#[test]
fn a_plain_tone_at_a_carrier_s_pitch_is_no_timecode() {
    // The two sides a quarter turn apart, as a record's are, but no code.
    for hz in [1000.0, 2000.0] {
        let frames: Vec<f32> = (0..RATE as usize * 3 / 2)
            .flat_map(|i| {
                let t = i as f64 / RATE as f64 * hz * std::f64::consts::TAU;
                [0.4 * t.sin() as f32, 0.4 * t.cos() as f32]
            })
            .collect();
        assert_eq!(find(&frames), Err(Fault::Unknown), "{hz}");
    }
}
