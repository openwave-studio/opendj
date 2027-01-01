//! Working out what is on a deck's timecode input from a second or two of
//! it: which record, at 33 or 45, through which cable fault, and whether
//! the level is usable.
//!
//! The record has to be playing forwards near normal speed meanwhile. Its
//! carrier's frequency leaves a few formats and speeds to try, and each is
//! decoded through each way two cables can be wrong. Whatever reads a
//! position that moves forward at about normal speed is the answer; with
//! several, the one with the fewest faults.
//!
//! Playing forwards is assumed because the signal can't say: a Serato
//! record's side A through swapped cables is, bit for bit, its side B
//! playing backwards.
//!
//! Two formats can't be told apart: a MixVibes 7-inch carries the start of
//! the 12-inch's code, and is found as the 12-inch.
//!
//! This allocates and takes tens of milliseconds: not for the audio thread.

use std::sync::Arc;

use crate::decoder::{Decoder, RecordSpeed, Settings};
use crate::format::Format;
use crate::lut::Lookup;

/// How an input's two sides have to be changed to read as the record was
/// cut. Which of the two sides is reversed the signal doesn't say, nor
/// whether both are (that reads as neither), so there are four ways.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Wiring {
    /// Left and right are swapped: a crossed cable, or plugs in each
    /// other's sockets.
    pub swapped: bool,
    /// One side's two wires are the wrong way round, at the headshell
    /// mostly.
    pub reversed: bool,
}

impl Wiring {
    /// Nothing wrong.
    pub const STRAIGHT: Wiring = Wiring {
        swapped: false,
        reversed: false,
    };

    /// Every way to be wired, fewest faults first.
    pub const ALL: [Wiring; 4] = [
        Wiring::STRAIGHT,
        Wiring {
            swapped: true,
            reversed: false,
        },
        Wiring {
            swapped: false,
            reversed: true,
        },
        Wiring {
            swapped: true,
            reversed: true,
        },
    ];

    /// Whether anything has to be changed.
    pub fn is_straight(self) -> bool {
        self == Wiring::STRAIGHT
    }

    /// A frame as it arrives, put right. Safe on the audio thread.
    #[inline]
    pub fn apply(self, left: f32, right: f32) -> (f32, f32) {
        let left = if self.reversed { -left } else { left };
        if self.swapped {
            (right, left)
        } else {
            (left, right)
        }
    }

    fn faults(self) -> u32 {
        self.swapped as u32 + self.reversed as u32
    }
}

/// One side of a stereo input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// What an input was found to carry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detection {
    pub format: Format,
    pub speed: RecordSpeed,
    /// The input is at phono level.
    pub phono: bool,
    pub wiring: Wiring,
    /// The record's speed while it was heard, 1.0 being normal.
    pub pitch: f64,
}

/// Why nothing was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Nothing on the input: the needle is up, the record is still, or
    /// nothing is plugged in.
    NoSignal,
    /// The signal's tops are cut off: a line-level source on a phono
    /// input, or too much gain.
    TooLoud,
    /// One side is much quieter than the other: a loose headshell wire,
    /// cartridge pin or plug on that side.
    Weak(Side),
    /// A signal, but no timecode this build reads, or not playing forwards
    /// near normal speed.
    Unknown,
}

/// The loudest an input's signal gets before its tops count as cut off,
/// and the share of frames that have to be up there.
const CLIPPED: f32 = 0.985;
const CLIPPED_SHARE: f64 = 0.02;
/// Under this (RMS, full scale 1.0: -66 dB) nothing is on the input, and
/// under [`PHONO`] (-30 dB) it is at phono level.
const SILENT: f64 = 0.0005;
const PHONO: f64 = 0.03;
/// The most one side may be louder than the other: about 9.5 dB. A healthy
/// cartridge is within a dB or two.
const IMBALANCE: f64 = 3.0;
/// How far the record may be from normal speed and still be found: a
/// pitch fader's ±8 % and some.
const PITCH: std::ops::Range<f64> = 0.88..1.12;
/// The least to hear, in seconds.
pub const SECONDS: f64 = 1.0;

/// RMS of each side and the share of frames at full scale.
fn levels(frames: &[f32]) -> ([f64; 2], f64) {
    let mut sum = [0.0f64; 2];
    let mut clipped = 0usize;
    let mut n = 0usize;
    for f in frames.as_chunks::<2>().0 {
        sum[0] += (f[0] as f64).powi(2);
        sum[1] += (f[1] as f64).powi(2);
        clipped += (f[0].abs() >= CLIPPED || f[1].abs() >= CLIPPED) as usize;
        n += 1;
    }
    let n = n.max(1) as f64;
    (
        [(sum[0] / n).sqrt(), (sum[1] / n).sqrt()],
        clipped as f64 / n,
    )
}

/// The carrier's frequency in Hz: the louder side's upward zero crossings.
fn carrier(frames: &[f32], sample_rate: u32, side: usize) -> f64 {
    let mut mean = 0.0f64;
    let frames = frames.as_chunks::<2>().0;
    for f in frames {
        mean += f[side] as f64;
    }
    mean /= frames.len().max(1) as f64;
    let mut crossings = 0usize;
    let mut below = true;
    for f in frames {
        let v = f[side] as f64 - mean;
        if below && v > 0.0 {
            crossings += 1;
        }
        below = v <= 0.0;
    }
    crossings as f64 * sample_rate as f64 / frames.len().max(1) as f64
}

/// Decodes `frames` as `format` at `speed` through `wiring`; the speed read,
/// if a position was read that moved forward with it.
fn reads(frames: &[f32], lookup: &Arc<Lookup>, settings: Settings, wiring: Wiring) -> Option<f64> {
    let mut decoder = Decoder::new(lookup.clone(), settings);
    let frames = frames.as_chunks::<2>().0;
    // The position two thirds of the way in, and at the end.
    let mark = frames.len() * 2 / 3;
    let mut at_mark = None;
    for (i, f) in frames.iter().enumerate() {
        let (l, r) = wiring.apply(f[0], f[1]);
        decoder.submit_frame(l, r);
        if i == mark {
            at_mark = decoder.position().map(|p| p.ms as f64 + p.age * 1000.0);
        }
    }
    let pitch = decoder.pitch();
    let end = decoder.position()?;
    let end = end.ms as f64 + end.age * 1000.0;
    let moved = (end - at_mark?) / 1000.0;
    let played = (frames.len() - mark) as f64 / settings.sample_rate as f64;
    // The position went on by what the speed says: a wrong code reads
    // positions all over the record.
    let follows = (moved - played * pitch).abs() < 0.1 * played;
    (PITCH.contains(&pitch) && follows).then_some(pitch)
}

/// Works out what `frames` (interleaved stereo at `sample_rate`, at least
/// [`SECONDS`] of a record playing forwards near normal speed) carry.
/// `lookup` gives each format's table, so a cache can be shared.
pub fn detect(
    frames: &[f32],
    sample_rate: u32,
    mut lookup: impl FnMut(Format) -> Arc<Lookup>,
) -> Result<Detection, Fault> {
    let (rms, clipped) = levels(frames);
    let loud = rms[0].max(rms[1]);
    let quiet = rms[0].min(rms[1]);
    if loud < SILENT || (frames.len() as f64) < SECONDS * 2.0 * sample_rate as f64 {
        return Err(Fault::NoSignal);
    }
    if clipped > CLIPPED_SHARE {
        return Err(Fault::TooLoud);
    }
    if loud > quiet * IMBALANCE {
        return Err(Fault::Weak(if rms[0] < rms[1] {
            Side::Left
        } else {
            Side::Right
        }));
    }
    let phono = loud < PHONO;
    let hz = carrier(frames, sample_rate, (rms[1] > rms[0]) as usize);
    let mut best: Option<Detection> = None;
    for format in Format::ALL {
        for speed in [RecordSpeed::Rpm33, RecordSpeed::Rpm45] {
            let nominal = format.resolution() as f64 * speed.factor();
            if !PITCH.contains(&(hz / nominal)) {
                continue;
            }
            let table = lookup(format);
            let mut settings = Settings::new(sample_rate);
            settings.speed = speed;
            settings.phono = phono;
            for wiring in Wiring::ALL {
                if best.is_some_and(|b| b.wiring.faults() <= wiring.faults()) {
                    break;
                }
                if let Some(pitch) = reads(frames, &table, settings, wiring) {
                    best = Some(Detection {
                        format,
                        speed,
                        phono,
                        wiring,
                        pitch,
                    });
                    break;
                }
            }
        }
    }
    best.ok_or(Fault::Unknown)
}
