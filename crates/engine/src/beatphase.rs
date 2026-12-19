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
//! retrieval; the margins were set on openDJ's beat bench. A track that
//! opens with a quiet pickup first has its leading beats dropped and the
//! beat phase taken from the first musical onset (see [`pickup`]).

use crate::beats::BeatGrid;
use crate::track::Audio;

/// Frames a second the low band is measured at.
const RATE: f64 = 200.0;
/// Corner (Hz) of the low band (kick and bass).
const LOW_HZ: f32 = 100.0;
/// How far (seconds) either side of a beat a rise counts as on it.
const NEAR: f64 = 0.025;
/// Share of the track's strongest rise a first onset needs before it counts
/// as the music starting rather than the pickup.
const ONSET_SHARE: f32 = 0.15;
/// A pickup is leading beats this many periods or more before the first
/// onset, and at most this many periods long.
const PICKUP_MIN: f64 = 0.25;
const PICKUP_MAX: f64 = 2.0;
/// How far (as a fraction of a beat) beats may sit from an onset and still
/// count as on it, and how close the raw beat and onset phases must be to
/// leave them alone.
const PHASE_NEAR: f64 = 0.1;
const PHASE_CHANGE: f64 = 0.15;
/// Periods of music after the first onset whose onsets pick its phase.
const PICKUP_PHASE: f64 = 8.0;
/// How many times stronger the rises half a beat after the beats must be,
/// summed over the track, for the beats to move there.
const OFF_RATIO: f64 = 1.4;
/// With the standard detector's grid half a beat away from the tracker's
/// beats as well, the rises half a beat after them need only be this many
/// times stronger.
const OFF_RATIO_AGREED: f64 = 1.05;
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
    let rise = low_rise(audio);
    let half = period / 2.0;
    let (on, off) = beats.iter().fold((0.0, 0.0), |(on, off), &b| {
        (on + rise_at(&rise, b), off + rise_at(&rise, b + half))
    });
    let ratio = if standard.is_some_and(|g| half_away(g, beats)) {
        OFF_RATIO_AGREED
    } else {
        OFF_RATIO
    };
    let moved = off > ratio * on && off > 0.0;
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
        eprintln!("beatphase: on {on:.1} off {off:.1} needs x{ratio} moved {moved}");
    }
    moved
}

/// Drops leading beats that sit in a quiet pickup and moves the rest onto
/// the first musical onset's beat phase. Returns where the grid now starts,
/// or None when the track does not open with a pickup.
pub fn pickup(
    audio: &Audio,
    standard: Option<&BeatGrid>,
    beats: &mut Vec<f64>,
    downbeats: &mut Vec<f64>,
) -> Option<f64> {
    let period = period(beats)?;
    let first = *beats.first()?;
    let rise = full_rise(audio);
    let peak = rise.iter().copied().fold(0f32, f32::max);
    if peak <= 0.0 {
        return None;
    }
    let onset_at = rise.iter().position(|&r| r >= ONSET_SHARE * peak)?;
    let onset = onset_at as f64 / RATE;
    // The standard detector already starting on the music means the track
    // is not opening with a pickup beat.
    if standard.is_some_and(|g| (g.first_beat() - onset).abs() <= period / 2.0) {
        return None;
    }
    // Its grid already has a beat on the onset: its beat phase is the
    // music's, so the earlier beats are a quiet intro, not a pickup.
    if standard.is_some_and(|g| {
        let beat = g.beat_at(onset);
        (beat - beat.round()).abs() <= PHASE_NEAR
    }) {
        return None;
    }
    let gap = onset - first;
    if gap <= PICKUP_MIN * period || gap > PICKUP_MAX * period {
        return None;
    }
    let end = (onset + PICKUP_PHASE * period).min(rise.len() as f64 / RATE);
    let local = best_phase(&rise, period, onset, end)?;
    let on_grid = beats
        .iter()
        .copied()
        .filter(|&b| b >= onset - PHASE_NEAR * period)
        .take(16);
    let raw = raw_phase(on_grid, period)?;
    let mut delta = (local - raw).rem_euclid(period);
    if delta > period / 2.0 {
        delta -= period;
    }
    let shifted = if delta.abs() > PHASE_CHANGE * period {
        delta
    } else {
        0.0
    };
    let cutoff = onset - PHASE_NEAR * period;
    let start = beats.iter().map(|&b| b + shifted).find(|&t| t >= cutoff)?;
    // The tracker has to place a beat on the first onset: a gap means its
    // beat list skipped the music starting, and moving it would not help.
    if (start - onset).abs() > period / 2.0 {
        return None;
    }
    for t in beats.iter_mut().chain(downbeats.iter_mut()) {
        *t += shifted;
    }
    beats.retain(|&t| t >= cutoff);
    downbeats.retain(|&t| t >= cutoff);
    if let Some(&downbeat) = downbeats.first() {
        let off = ((downbeat - start) / period).round();
        let shift = (-off).rem_euclid(4.0);
        for t in downbeats.iter_mut() {
            *t += shift * period;
        }
        downbeats.retain(|&t| t >= start - PHASE_NEAR * period);
    }
    match downbeats.first_mut() {
        Some(t) if (*t - start).abs() <= PHASE_NEAR * period => *t = start,
        _ => downbeats.insert(0, start),
    }
    if std::env::var_os("OPENDJ_BEATPHASE_DEBUG").is_some() {
        eprintln!(
            "beatphase: pickup onset {onset:.3} raw {raw:.3} local {local:.3} shift {shifted:.3} start {start:.3}"
        );
    }
    Some(start)
}

/// The phase a grid point best fits the rises from `from` to `to`.
fn best_phase(rise: &[f32], period: f64, from: f64, to: f64) -> Option<f64> {
    const STEPS: usize = 100;
    let mut best = (-1.0f64, 0.0);
    for k in 0..STEPS {
        let phase = k as f64 / STEPS as f64 * period;
        let mut sum = 0.0;
        let mut t = phase + ((from - phase) / period).ceil() * period;
        while t <= to {
            sum += rise_at(rise, t);
            t += period;
        }
        if sum > best.0 {
            best = (sum, phase);
        }
    }
    (best.0 > 0.0).then_some(best.1)
}

/// The beats' mean phase within a period (on the circle, so jitter near 0
/// does not split).
fn raw_phase(beats: impl Iterator<Item = f64>, period: f64) -> Option<f64> {
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0usize);
    for b in beats {
        let a = std::f64::consts::TAU * (b / period);
        sx += a.cos();
        sy += a.sin();
        n += 1;
    }
    if n == 0 {
        return None;
    }
    Some(sy.atan2(sx).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU * period)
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

/// How sharply the low band's level rises, [`RATE`] frames a second.
fn low_rise(audio: &Audio) -> Vec<f32> {
    let rate = audio.sample_rate as f32;
    let hop = ((f64::from(audio.sample_rate) / RATE).round() as usize).max(1);
    let (mut first, mut second) = (LowPass::new(LOW_HZ, rate), LowPass::new(LOW_HZ, rate));
    let mut level = Vec::new();
    let (mut sum, mut n) = (0f32, 0);
    for chunk in audio.decoded_chunks() {
        for f in chunk {
            let once = first.run((f[0] + f[1]) * 0.5);
            let l = second.run(once);
            sum += l * l;
            n += 1;
            if n == hop {
                level.push((sum / hop as f32).sqrt());
                sum = 0.0;
                n = 0;
            }
        }
    }
    level
        .windows(2)
        .map(|w| (w[1] - w[0]).max(0.0))
        .chain(std::iter::once(0.0))
        .collect()
}

/// How sharply the whole signal's level rises, [`RATE`] frames a second.
fn full_rise(audio: &Audio) -> Vec<f32> {
    let mut frames = Frames::new(audio.sample_rate, RATE);
    let mut level = Vec::new();
    let mut sum = 0f32;
    for chunk in audio.decoded_chunks() {
        for f in chunk {
            let x = (f[0] + f[1]) * 0.5;
            sum += x * x;
            if let Some(len) = frames.tick() {
                level.push((sum / len as f32).sqrt());
                sum = 0.0;
            }
        }
    }
    level
        .windows(2)
        .map(|w| (w[1] - w[0]).max(0.0))
        .chain(std::iter::once(0.0))
        .collect()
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

    /// A short quiet pickup sound, then a beat every `PERIOD` from `first`.
    fn beats_from(first: f64, beats: usize) -> Audio {
        use std::f32::consts::TAU;
        let mut frames = vec![
            [0f32; 2];
            ((first + beats as f64 * PERIOD) * f64::from(SR)) as usize
                + SR as usize
        ];
        add(&mut frames, 0.02, SR as usize / 8, |t| {
            0.03 * (TAU * 220.0 * t).sin() * (-t * 20.0).exp()
        });
        for i in 0..beats {
            add(
                &mut frames,
                first + i as f64 * PERIOD,
                SR as usize / 10,
                |t| {
                    0.8 * (TAU * 55.0 * t).sin() * (-t * 30.0).exp()
                        + 0.2 * (TAU * 1800.0 * t).sin() * (-t * 60.0).exp()
                },
            );
        }
        Audio::from_frames(SR, frames)
    }

    #[test]
    fn a_pickup_before_the_first_beat_starts_the_grid_on_the_beat() {
        let audio = beats_from(0.75, BEATS);
        // A tracker that put its beats half a beat before the music, and
        // one beat in the quiet pickup.
        let (mut beats, mut downbeats) = grid(0.02);
        let standard = BeatGrid::constant(120.0, 0.02);
        let start = pickup(&audio, Some(&standard), &mut beats, &mut downbeats).unwrap();
        assert_eq!(start, beats[0]);
        let first = beats[0];
        assert!((first - 0.75).abs() < 0.06, "first beat {first}");
        let fitted = crate::gridfit::fit(&beats, Some(&downbeats), 120.0).unwrap();
        let grid = fitted.grid.starting_at(start);
        assert!((grid.first_beat() - first).abs() < 1e-9);
        let bar_one = grid.seconds_at(0.0);
        assert!((bar_one - first).abs() < 1e-6, "{bar_one}");
        let beats_on = grid.beat_at(0.75);
        assert!((beats_on - beats_on.round()).abs() < 0.1, "{beats_on}");
    }

    #[test]
    fn a_first_beat_at_the_start_is_not_a_pickup() {
        let audio = beats_from(0.0, BEATS);
        let (mut beats, mut downbeats) = grid(0.0);
        let before = beats.clone();
        let standard = BeatGrid::constant(120.0, 0.0);
        assert!(pickup(&audio, Some(&standard), &mut beats, &mut downbeats).is_none());
        assert_eq!(beats, before);
    }

    #[test]
    fn a_standard_grid_on_the_music_keeps_the_beats() {
        let audio = beats_from(0.75, BEATS);
        let (mut beats, mut downbeats) = grid(0.02);
        let before = beats.clone();
        let standard = BeatGrid::constant(120.0, 0.75).starting_at(0.75);
        assert!(pickup(&audio, Some(&standard), &mut beats, &mut downbeats).is_none());
        assert_eq!(beats, before);
    }

    #[test]
    fn a_standard_grid_on_the_music_phase_keeps_early_quiet_beats() {
        let audio = beats_from(0.75, BEATS);
        // The standard grid starts a beat before the loud music but is
        // already on its phase: the earlier beat is a quiet intro beat.
        let (mut beats, mut downbeats) = grid(0.25);
        let before = beats.clone();
        let standard = BeatGrid::constant(120.0, 0.25);
        assert!(pickup(&audio, Some(&standard), &mut beats, &mut downbeats).is_none());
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
