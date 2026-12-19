//! Checks a beat tracker's beats against the kick before a grid is fitted
//! through them, so they sit on the beat and not between beats.
//!
//! A neural tracker hears the whole mix, so a strong part between the beats
//! (off-beat chord stabs, a ride on the off-beat) can pull every beat half a
//! beat late. The kick lives in the lowest band and starts with a sharp rise
//! in its level. Where those rises come clearly more often half a beat after
//! the tracker's beats than on them, the beats move by half a beat. When the
//! standard detector's grid also sits half a beat away from the tracker, a
//! smaller margin is enough.
//!
//! This is the usual low-band onset measure from music information
//! retrieval; the margins were set on openDJ's beat bench.

use crate::beats::BeatGrid;
use crate::track::Audio;

/// Frames a second the low band is measured at.
const RATE: f64 = 200.0;
/// Corner (Hz) of the low band (kick and bass).
const LOW_HZ: f32 = 100.0;
/// Corner (Hz) above which the high band starts (a kick's click, hats,
/// snare), as in [`crate::barphase`].
const HIGH_HZ: f32 = 1500.0;
/// How far (seconds) either side of a beat a rise counts as on it.
const NEAR: f64 = 0.025;
/// How long (frames) after a rise the low band must have fallen below
/// [`DECAY_SHARE`] of its peak: a kick decays quickly, a bass note under it
/// stays up.
const DECAY: usize = 12;
const DECAY_SHARE: f32 = 0.6;
/// How many times stronger the rises half a beat after the beats must be,
/// summed over the track, for the beats to move there.
const OFF_RATIO: f64 = 1.4;
/// With the standard detector's grid half a beat away from the tracker's
/// beats as well, the rises half a beat after them need only be this many
/// times stronger.
const OFF_RATIO_AGREED: f64 = 1.05;
/// A low-band off-beat rise counts as a bassline note rather than a kick
/// when the high band's rises there are less than this share of the ones on
/// the beats, while the standard grid agrees with the beats.
const HIGH_SHARE: f64 = 0.8;
/// The standard grid counts as half a beat away when the tracker's beats
/// sit, by their median, at least this far (in beats) from its beats, and
/// this share of them within [`HALF_SPREAD`] of that median.
const HALF_AWAY: f64 = 0.35;
const HALF_SPREAD: f64 = 0.1;
const HALF_SHARE: f64 = 0.6;

/// Checks `beats` and `downbeats` (seconds, sorted) against `audio` and
/// moves them half a beat when the kick says they sit between beats.
/// `standard` is the standard detector's grid for the track, if it found
/// one: a second opinion on where the beats are. Returns whether they moved.
pub fn check(
    audio: &Audio,
    standard: Option<&BeatGrid>,
    beats: &mut Vec<f64>,
    downbeats: &mut Vec<f64>,
) -> bool {
    let Some(period) = period(beats) else {
        return false;
    };
    let (low, high) = band_rises(audio);
    let half = period / 2.0;
    let (on, off) = beats.iter().fold((0.0, 0.0), |(on, off), &b| {
        (on + rise_at(&low, b), off + rise_at(&low, b + half))
    });
    let (high_on, high_off) = beats.iter().fold((0.0, 0.0), |(on, off), &b| {
        (on + rise_at(&high, b), off + rise_at(&high, b + half))
    });
    let standard_half = standard.is_some_and(|g| half_away(g, beats));
    let ratio = if standard_half {
        OFF_RATIO_AGREED
    } else {
        OFF_RATIO
    };
    // With the standard grid agreeing with the beats, a low-band off-beat
    // rise the high band doesn't share is a bassline note, not a kick.
    let bass_only = standard.is_some() && !standard_half && high_off < HIGH_SHARE * high_on;
    let moved = off > ratio * on && off > 0.0 && !bass_only;
    if moved {
        let duration = audio.duration();
        for list in [&mut *beats, &mut *downbeats] {
            for t in list.iter_mut() {
                *t += half;
            }
            list.retain(|&t| t < duration);
        }
    }
    if std::env::var_os("OPENDJ_BEATPHASE_DEBUG").is_some() {
        eprintln!(
            "beatphase: on {on:.1} off {off:.1} high on {high_on:.1} off {high_off:.1} needs x{ratio} bass {bass_only} moved {moved}"
        );
    }
    moved
}

/// Whether `beats` sit half a beat away from `grid`'s beats, throughout.
fn half_away(grid: &BeatGrid, beats: &[f64]) -> bool {
    if grid.is_empty() || beats.is_empty() {
        return false;
    }
    let mut away: Vec<f64> = beats
        .iter()
        .map(|&b| {
            let n = grid.beat_at(b);
            (n - n.round()).abs()
        })
        .collect();
    let mut sorted = away.clone();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    away.retain(|a| (a - median).abs() < HALF_SPREAD);
    median >= HALF_AWAY && away.len() as f64 >= HALF_SHARE * beats.len() as f64
}

/// The beats' period (seconds), from their median gap.
fn period(beats: &[f64]) -> Option<f64> {
    if beats.len() < 2 {
        return None;
    }
    let mut gaps: Vec<f64> = beats.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_by(f64::total_cmp);
    let p = gaps[gaps.len() / 2];
    (p > 0.0).then_some(p)
}

/// Counts samples into frames of `rate` a second on average. A frame
/// isn't always the same whole number of samples (44 100 / 200 isn't
/// whole), so frame `k` still starts at `k / rate` seconds over a long
/// track.
pub(crate) struct Frames {
    per_frame: f64,
    samples: u64,
    frames: u64,
    in_frame: usize,
}

impl Frames {
    pub(crate) fn new(sample_rate: u32, rate: f64) -> Self {
        Self {
            per_frame: f64::from(sample_rate) / rate,
            samples: 0,
            frames: 0,
            in_frame: 0,
        }
    }

    /// Counts one sample; at the end of a frame, the frame's length.
    pub(crate) fn tick(&mut self) -> Option<usize> {
        self.samples += 1;
        self.in_frame += 1;
        let end = ((self.frames + 1) as f64 * self.per_frame).round() as u64;
        if self.samples < end {
            return None;
        }
        self.frames += 1;
        Some(std::mem::take(&mut self.in_frame))
    }
}

/// A second-order low-pass filter (RBJ's cookbook), one sample at a time.
pub(crate) struct LowPass {
    b: [f32; 3],
    a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl LowPass {
    pub(crate) fn new(hz: f32, rate: f32) -> Self {
        let w = std::f32::consts::TAU * hz / rate;
        let alpha = w.sin() / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        let cos = w.cos();
        let a0 = 1.0 + alpha;
        let b1 = (1.0 - cos) / a0;
        Self {
            b: [b1 / 2.0, b1, b1 / 2.0],
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    pub(crate) fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// How sharply the low and high bands' levels rise, [`RATE`] frames a
/// second. A low-band rise only counts when the level then falls: a kick
/// decays quickly, a bass note stays up.
fn band_rises(audio: &Audio) -> (Vec<f32>, Vec<f32>) {
    let rate = audio.sample_rate as f32;
    let mut frames = Frames::new(audio.sample_rate, RATE);
    let mut low = (LowPass::new(LOW_HZ, rate), LowPass::new(LOW_HZ, rate));
    let mut mid = (LowPass::new(HIGH_HZ, rate), LowPass::new(HIGH_HZ, rate));
    let (mut low_level, mut high_level) = (Vec::new(), Vec::new());
    let (mut low_sum, mut high_sum) = (0f32, 0f32);
    for chunk in audio.decoded_chunks() {
        for f in chunk {
            let x = (f[0] + f[1]) * 0.5;
            let l = low.1.run(low.0.run(x));
            let h = x - mid.1.run(mid.0.run(x));
            low_sum += l * l;
            high_sum += h * h;
            if let Some(len) = frames.tick() {
                low_level.push((low_sum / len as f32).sqrt());
                high_level.push((high_sum / len as f32).sqrt());
                low_sum = 0.0;
                high_sum = 0.0;
            }
        }
    }
    let decays = |i: usize| {
        let peak = low_level.get(i + 1).copied().unwrap_or(0.0);
        let after = low_level.get(i + 1 + DECAY).copied().unwrap_or(peak);
        after < DECAY_SHARE * peak
    };
    let low = low_level
        .windows(2)
        .map(|w| (w[1] - w[0]).max(0.0))
        .enumerate()
        .map(|(i, r)| if decays(i) { r } else { 0.0 })
        .chain(std::iter::once(0.0))
        .collect();
    let high = high_level
        .windows(2)
        .map(|w| (w[1] - w[0]).max(0.0))
        .chain(std::iter::once(0.0))
        .collect();
    (low, high)
}

/// The strongest low-band rise within [`NEAR`] of `t`.
fn rise_at(rise: &[f32], t: f64) -> f64 {
    let lo = ((t - NEAR) * RATE).floor().max(0.0) as usize;
    let hi = (((t + NEAR) * RATE).ceil().max(0.0) as usize).min(rise.len());
    rise[lo.min(hi)..hi]
        .iter()
        .fold(0f32, |m, &r| m.max(r))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 22050;
    const PERIOD: f64 = 0.5;
    const BEATS: usize = 128;

    fn add(frames: &mut [[f32; 2]], at: f64, len: usize, voice: impl Fn(f32) -> f32) {
        let start = (at * f64::from(SR)) as usize;
        for i in 0..len {
            let Some(f) = frames.get_mut(start + i) else {
                break;
            };
            let v = voice(i as f32 / SR as f32);
            f[0] += v;
            f[1] += v;
        }
    }

    /// A kick on every beat and a chord stab on every off-beat.
    fn off_beat_stabs() -> Audio {
        use std::f32::consts::TAU;
        let mut frames =
            vec![[0f32; 2]; (BEATS as f64 * PERIOD * f64::from(SR)) as usize + SR as usize];
        for i in 0..BEATS {
            let at = i as f64 * PERIOD;
            add(&mut frames, at, SR as usize / 10, |t| {
                0.8 * (TAU * 55.0 * t).sin() * (-t * 30.0).exp()
            });
            add(&mut frames, at + PERIOD / 2.0, SR as usize / 8, |t| {
                0.5 * ((TAU * 440.0 * t).sin() + (TAU * 660.0 * t).sin()) * (-t * 12.0).exp()
            });
        }
        Audio::from_frames(SR, frames)
    }

    fn grid(offset: f64) -> (Vec<f64>, Vec<f64>) {
        let beats: Vec<f64> = (0..BEATS).map(|i| i as f64 * PERIOD + offset).collect();
        let downbeats = beats.iter().step_by(4).copied().collect();
        (beats, downbeats)
    }

    #[test]
    fn beats_on_the_off_beat_move_onto_the_kick() {
        let audio = off_beat_stabs();
        // A tracker that followed the stabs.
        let (mut beats, mut downbeats) = grid(PERIOD / 2.0);
        assert!(check(&audio, None, &mut beats, &mut downbeats));
        assert!((beats[0] - PERIOD).abs() < 1e-9);
        assert!((downbeats[0] - PERIOD).abs() < 1e-9);
    }

    #[test]
    fn beats_on_the_kick_stay() {
        let audio = off_beat_stabs();
        let (mut beats, mut downbeats) = grid(0.0);
        let before = beats.clone();
        assert!(!check(&audio, None, &mut beats, &mut downbeats));
        assert_eq!(beats, before);
    }

    /// A steady 4/4 track: a kick on every beat and a sustained bass note
    /// in the low band between the kicks.
    fn kick_with_bass_between() -> Audio {
        use std::f32::consts::TAU;
        let mut frames =
            vec![[0f32; 2]; (BEATS as f64 * PERIOD * f64::from(SR)) as usize + SR as usize];
        for i in 0..BEATS {
            let at = i as f64 * PERIOD;
            add(&mut frames, at, SR as usize / 10, |t| {
                0.8 * (TAU * 55.0 * t).sin() * (-t * 30.0).exp()
            });
            let bass = at + PERIOD / 2.0;
            add(&mut frames, bass, SR as usize / 5, |t| {
                1.1 * (TAU * 55.0 * t).sin() * (-t * 2.0).exp()
            });
        }
        Audio::from_frames(SR, frames)
    }

    #[test]
    fn bass_between_kicks_keeps_the_beats_on_the_kick() {
        let audio = kick_with_bass_between();
        let (mut beats, mut downbeats) = grid(0.0);
        let before = beats.clone();
        assert!(!check(&audio, None, &mut beats, &mut downbeats));
        assert_eq!(beats, before);
    }

    #[test]
    fn a_standard_grid_agreeing_with_the_beats_blocks_a_high_less_rise() {
        let audio = off_beat_stabs();
        let (mut beats, mut downbeats) = grid(0.0);
        let before = beats.clone();
        let standard = BeatGrid::constant(120.0, 0.0);
        assert!(!check(&audio, Some(&standard), &mut beats, &mut downbeats));
        assert_eq!(beats, before);
    }

    #[test]
    fn the_standard_grid_half_a_beat_away_is_seen() {
        let (beats, _) = grid(PERIOD / 2.0);
        assert!(half_away(&BeatGrid::constant(120.0, 0.0), &beats));
        let (beats, _) = grid(0.0);
        assert!(!half_away(&BeatGrid::constant(120.0, 0.0), &beats));
    }
}
