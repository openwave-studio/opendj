//! Per-note expression for live keys (MPE): how far a held note bends,
//! its slide (CC74) and its pressure, set from any thread by
//! [`crate::control::Controls::note_expression`] and read by the audio
//! thread once a block.
//!
//! Moves don't go on the command queue, which launches share: a finger
//! sliding sends 60 to 120 of them a second. Each track has a slot per
//! pitch holding the latest values and a bit saying it changed; a flood of
//! moves costs the audio thread one read per changed pitch per block.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::clip::MAX_TRACKS;

/// What a held note is doing: bend in semitones from its pitch, slide and
/// pressure 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Expression {
    pub bend: f32,
    pub slide: f32,
    pub pressure: f32,
}

impl Expression {
    /// A note at rest: no bend, slide in the middle, no pressure.
    pub const REST: Expression = Expression {
        bend: 0.0,
        slide: 0.5,
        pressure: 0.0,
    };

    fn pack(self) -> u64 {
        let unit = |v: f32| (v.clamp(0.0, 1.0) * 65535.0).round() as u64;
        u64::from(self.bend.to_bits()) | unit(self.slide) << 32 | unit(self.pressure) << 48
    }

    fn unpack(v: u64) -> Expression {
        let unit = |v: u64| (v & 0xFFFF) as f32 / 65535.0;
        Expression {
            bend: f32::from_bits(v as u32),
            slide: unit(v >> 32),
            pressure: unit(v >> 48),
        }
    }
}

struct Track {
    values: [AtomicU64; 128],
    /// Pitches whose values changed since the audio thread last looked.
    changed: [AtomicU64; 2],
}

/// Every track's pitches.
pub struct Expressions {
    tracks: [Track; MAX_TRACKS],
}

impl Default for Expressions {
    fn default() -> Expressions {
        Expressions {
            tracks: std::array::from_fn(|_| Track {
                values: std::array::from_fn(|_| AtomicU64::new(Expression::REST.pack())),
                changed: [AtomicU64::new(0), AtomicU64::new(0)],
            }),
        }
    }
}

impl Expressions {
    /// Sets `pitch` on `track`; the audio thread takes it up with its next
    /// block.
    pub fn set(&self, track: usize, pitch: u8, e: Expression) {
        let Some(t) = self.tracks.get(track) else {
            return;
        };
        let p = usize::from(pitch & 0x7F);
        let e = Expression {
            bend: if e.bend.is_finite() { e.bend } else { 0.0 },
            ..e
        };
        t.values[p].store(e.pack(), Ordering::Relaxed);
        t.changed[p / 64].fetch_or(1 << (p % 64), Ordering::Release);
    }

    /// Calls `each` with every pitch on `track` that changed since the
    /// last call, and its values now.
    pub fn take(&self, track: usize, mut each: impl FnMut(u8, Expression)) {
        let Some(t) = self.tracks.get(track) else {
            return;
        };
        for (word, bits) in t.changed.iter().enumerate() {
            let mut bits = bits.swap(0, Ordering::Acquire);
            while bits != 0 {
                let b = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let p = word * 64 + b;
                each(
                    p as u8,
                    Expression::unpack(t.values[p].load(Ordering::Relaxed)),
                );
            }
        }
    }

    /// Puts `track`'s pitches back at rest, without reporting them (a
    /// track moved, or every note on it ended).
    pub fn clear(&self, track: usize) {
        let Some(t) = self.tracks.get(track) else {
            return;
        };
        for c in &t.changed {
            c.store(0, Ordering::Relaxed);
        }
        for v in &t.values {
            v.store(Expression::REST.pack(), Ordering::Relaxed);
        }
    }

    /// `pitch`'s values on `track` now.
    pub fn get(&self, track: usize, pitch: u8) -> Expression {
        self.tracks.get(track).map_or(Expression::REST, |t| {
            Expression::unpack(t.values[usize::from(pitch & 0x7F)].load(Ordering::Relaxed))
        })
    }
}

/// The bend range of a channel's pitch bend without MPE, in semitones
/// either way (the MIDI default).
pub const CHANNEL_BEND_RANGE: f32 = 2.0;

/// `semitones` as a 14-bit pitch bend over `range` either way: the two
/// data bytes, least significant first.
pub fn bend_bytes(semitones: f32, range: f32) -> [u8; 2] {
    let v = (8192.0 + semitones / range * 8192.0)
        .round()
        .clamp(0.0, 16383.0) as u16;
    [(v & 0x7F) as u8, (v >> 7) as u8]
}

/// `v` (0..1) as a 7-bit MIDI value.
pub fn seven_bit(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 127.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_come_back_and_only_changes_are_reported() {
        let x = Expressions::default();
        let e = Expression {
            bend: -1.5,
            slide: 0.25,
            pressure: 1.0,
        };
        x.set(2, 64, e);
        x.set(2, 127, Expression::REST);
        let mut seen = Vec::new();
        x.take(2, |p, v| seen.push((p, v)));
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].0, 64);
        assert_eq!(seen[0].1.bend, -1.5);
        assert!((seen[0].1.slide - 0.25).abs() < 1e-4);
        assert_eq!(seen[0].1.pressure, 1.0);
        assert_eq!(seen[1].0, 127);
        let mut again = 0;
        x.take(2, |_, _| again += 1);
        assert_eq!(again, 0, "nothing changed since");
        assert_eq!(x.get(2, 64), seen[0].1);
        x.take(99, |_, _| panic!("no such track"));
    }

    #[test]
    fn bend_bytes_centre_and_ends() {
        assert_eq!(bend_bytes(0.0, 2.0), [0, 64]);
        assert_eq!(bend_bytes(2.0, 2.0), [127, 127]);
        assert_eq!(bend_bytes(-2.0, 2.0), [0, 0]);
        assert_eq!(bend_bytes(9.0, 2.0), [127, 127]);
    }
}
