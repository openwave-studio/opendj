//! Live mix share, the Mix Visualizer's history ring, upcoming preview and
//! beat-tracker phase: pure math, no Slint.
//!
//! A deck's share is its level after fader, crossfader and whether it
//! plays, normalised so the audible decks sum to 1 (and to 0 when none
//! are heard). Percents are those shares rounded to whole numbers that
//! still sum to 100. The timeline keeps a few seconds of shares to the
//! left of a fixed playhead; the right side interpolates toward Automix's
//! incoming deck, or holds the current mix when the DJ is mixing by hand.

use std::f32::consts::TAU;

/// Decks the visualizer can draw, matching the engine.
pub const MAX_DECKS: usize = 4;
/// Columns across the stacked-area view.
pub const COLUMNS: usize = 72;
/// Playhead as a fraction of the view's width: recent mix to the left,
/// upcoming to the right.
pub const PLAYHEAD: f32 = 0.4;
/// Seconds of mix history left of the playhead.
pub const HISTORY_SECONDS: f32 = 8.0;
/// Seconds of upcoming mix right of the playhead.
pub const PREVIEW_SECONDS: f32 = 12.0;
/// How often the history ring stores a sample.
pub const SAMPLE_HZ: f32 = 24.0;
/// A deck counts as audible for the beat tracker above this share.
pub const AUDIBLE: f32 = 0.005;

const SAMPLE_DT: f32 = 1.0 / SAMPLE_HZ;

/// What Automix is about to do to the mix, for the upcoming side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MixSchedule {
    /// Automix is running.
    pub active: bool,
    /// A mix is under way right now.
    pub mixing: bool,
    /// Outgoing deck, from 0.
    pub from: usize,
    /// Incoming deck, from 0.
    pub to: usize,
    /// How far through the current mix, 0 to 1; 0 when not mixing.
    pub progress: f32,
    /// Seconds until the next mix starts; 0 while mixing.
    pub until_start: f32,
    /// The mix's length in seconds (wall clock).
    pub duration: f32,
    /// Seconds left in the mix under way; 0 when not mixing.
    pub remaining: f32,
}

/// Normalise per-deck levels (already fader × crossfader × playing) to
/// mix shares that sum to 1 while anything is heard, else all 0. `n` is
/// how many decks the layout shows (2 or 4).
pub fn normalize_shares(levels: &[f32], n: usize) -> [f32; MAX_DECKS] {
    let n = n.min(MAX_DECKS).min(levels.len());
    let mut out = [0.0; MAX_DECKS];
    let mut sum = 0.0f32;
    for i in 0..n {
        let v = levels[i].max(0.0);
        out[i] = v;
        sum += v;
    }
    if sum <= 1e-6 {
        return [0.0; MAX_DECKS];
    }
    for s in out.iter_mut().take(n) {
        *s /= sum;
    }
    out
}

/// Whole percents for `shares` of `n` decks, summing to 100 while anything
/// is heard (largest remainder), else all 0.
pub fn percents(shares: [f32; MAX_DECKS], n: usize) -> [u32; MAX_DECKS] {
    let n = n.min(MAX_DECKS);
    let mut sum = 0.0f32;
    for s in shares.iter().take(n) {
        sum += s.max(0.0);
    }
    if sum <= 1e-6 {
        return [0; MAX_DECKS];
    }
    let mut floors = [0u32; MAX_DECKS];
    let mut rema = [(0.0f32, 0usize); MAX_DECKS];
    let mut used = 0u32;
    for i in 0..n {
        let x = shares[i].max(0.0) / sum * 100.0;
        floors[i] = x.floor() as u32;
        rema[i] = (x - floors[i] as f32, i);
        used = used.saturating_add(floors[i]);
    }
    let mut leftover = 100u32.saturating_sub(used);
    rema[..n].sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.cmp(&b.1))
    });
    for k in 0..n {
        if leftover == 0 {
            break;
        }
        floors[rema[k].1] = floors[rema[k].1].saturating_add(1);
        leftover -= 1;
    }
    floors
}

/// How many of the first `n` decks have a mix share above [`AUDIBLE`].
pub fn audible_count(shares: [f32; MAX_DECKS], n: usize) -> usize {
    shares
        .iter()
        .take(n.min(MAX_DECKS))
        .filter(|s| **s > AUDIBLE)
        .count()
}

/// Cumulative band edges from the top of the well: `edges[0] = 0`,
/// `edges[i+1]` is the bottom of deck `i`. Silent mix stays at 0.
pub fn stacked_from_top(shares: [f32; MAX_DECKS], n: usize) -> [f32; MAX_DECKS + 1] {
    let n = n.min(MAX_DECKS);
    let mut e = [0.0; MAX_DECKS + 1];
    let mut y = 0.0;
    for i in 0..n {
        y += shares[i].max(0.0);
        e[i + 1] = y;
    }
    e
}

/// Mix shares `t` seconds ahead of now. Automix interpolates toward the
/// incoming deck; otherwise the current mix is held.
pub fn preview_at(
    current: [f32; MAX_DECKS],
    schedule: MixSchedule,
    t: f32,
    n_decks: usize,
) -> [f32; MAX_DECKS] {
    let t = t.max(0.0);
    if !schedule.active {
        return current;
    }
    let n = n_decks.min(MAX_DECKS);
    let target = end_shares(schedule.to, n);
    if schedule.mixing {
        let span = schedule.remaining.max(1e-3);
        return lerp_shares(current, target, t / span);
    }
    if schedule.duration <= 1e-3 {
        return current;
    }
    if t < schedule.until_start {
        return current;
    }
    lerp_shares(
        current,
        target,
        (t - schedule.until_start) / schedule.duration,
    )
}

fn end_shares(to: usize, n: usize) -> [f32; MAX_DECKS] {
    let mut s = [0.0; MAX_DECKS];
    if to < n {
        s[to] = 1.0;
    }
    s
}

fn lerp_shares(a: [f32; MAX_DECKS], b: [f32; MAX_DECKS], t: f32) -> [f32; MAX_DECKS] {
    let t = t.clamp(0.0, 1.0);
    let mut o = [0.0; MAX_DECKS];
    for i in 0..MAX_DECKS {
        o[i] = a[i] + (b[i] - a[i]) * t;
    }
    o
}

/// Where `beat` (the track's beat number, fractional) sits in a bar of
/// `beats_per_bar` beats: 0 at the downbeat, wrapping at the bar.
pub fn beat_phase(beat: f64, beats_per_bar: f64) -> f32 {
    let bar = beats_per_bar.max(1.0);
    beat.rem_euclid(bar) as f32
}

/// Meter label for a bar of `beats` beats, written `n/4`.
pub fn meter_label(beats: u32) -> String {
    format!("{}/4", beats.max(1))
}

/// Smooth mix shares toward `target` so fader moves don't jump a column.
pub fn smooth_shares(
    prev: [f32; MAX_DECKS],
    target: [f32; MAX_DECKS],
    dt: f32,
) -> [f32; MAX_DECKS] {
    let a = 1.0 - (-dt * 14.0).exp();
    lerp_shares(prev, target, a)
}

/// Vertical offset of an interior divider, as a fraction of the well
/// height. `x` is 0 to 1 across the view, `past` is left of the playhead.
pub fn divider_offset(
    x: f32,
    time: f32,
    energy: f32,
    beat_phase: f32,
    seed: u32,
    past: bool,
) -> f32 {
    let e = energy.clamp(0.12, 1.0);
    let amp = 0.038 * e * if past { 1.0 } else { 0.42 };
    let s = seed as f32 * 1.618;
    amp * (x * 8.2 + time * 3.1 + s).sin()
        + amp * 0.45 * (x * 17.6 - time * 4.6 + s * 1.7).sin()
        + amp * 0.22 * (beat_phase / 4.0 * TAU + x * 3.4 + s).sin()
}

/// History of mix shares, sampled at [`SAMPLE_HZ`], spanning
/// [`HISTORY_SECONDS`] when full.
#[derive(Clone, Debug)]
pub struct MixTimeline {
    buf: Vec<[f32; MAX_DECKS]>,
    cap: usize,
    head: usize,
    filled: usize,
    acc: f32,
}

impl Default for MixTimeline {
    fn default() -> Self {
        Self::new()
    }
}

impl MixTimeline {
    pub fn new() -> Self {
        let cap = (HISTORY_SECONDS * SAMPLE_HZ).ceil() as usize + 1;
        Self {
            buf: vec![[0.0; MAX_DECKS]; cap],
            cap,
            head: 0,
            filled: 0,
            acc: 0.0,
        }
    }

    /// Record `shares` for `dt` seconds. `advancing` is false while nothing
    /// plays: the latest sample updates in place and the past does not
    /// scroll.
    pub fn tick(&mut self, shares: [f32; MAX_DECKS], dt: f32, advancing: bool) {
        if !advancing {
            if self.filled == 0 {
                self.buf[0] = shares;
                self.head = 1 % self.cap;
                self.filled = 1;
            } else {
                let i = (self.head + self.cap - 1) % self.cap;
                self.buf[i] = shares;
            }
            self.acc = 0.0;
            return;
        }
        self.acc += dt.max(0.0);
        if self.filled == 0 {
            self.buf[0] = shares;
            self.head = 1 % self.cap;
            self.filled = 1;
        }
        while self.acc >= SAMPLE_DT {
            self.acc -= SAMPLE_DT;
            self.buf[self.head] = shares;
            self.head = (self.head + 1) % self.cap;
            self.filled = (self.filled + 1).min(self.cap);
        }
        if self.filled > 0 {
            let i = (self.head + self.cap - 1) % self.cap;
            self.buf[i] = shares;
        }
    }

    /// Mix shares at `u` through the history window: 0 the oldest (left of
    /// the playhead), 1 now. Before any samples, `current`.
    pub fn sample(&self, u: f32, current: [f32; MAX_DECKS]) -> [f32; MAX_DECKS] {
        if self.filled == 0 {
            return current;
        }
        let covered = (self.filled as f32 / SAMPLE_HZ / HISTORY_SECONDS).clamp(0.0, 1.0);
        let u = u.clamp(0.0, 1.0);
        if covered <= 1e-6 {
            return self.at(0);
        }
        if u < 1.0 - covered {
            return [0.0; MAX_DECKS];
        }
        let local = (u - (1.0 - covered)) / covered;
        let last = (self.filled - 1) as f32;
        let x = local * last;
        let i = x.floor() as usize;
        let j = (i + 1).min(self.filled - 1);
        let f = x - i as f32;
        lerp_shares(self.at(i), self.at(j), f)
    }

    fn at(&self, i: usize) -> [f32; MAX_DECKS] {
        let oldest = (self.head + self.cap - self.filled) % self.cap;
        self.buf[(oldest + i) % self.cap]
    }
}

/// Mix shares for each column of the stacked area, left to right.
pub fn timeline_columns(
    history: &MixTimeline,
    current: [f32; MAX_DECKS],
    schedule: MixSchedule,
    n_decks: usize,
    columns: usize,
) -> Vec<[f32; MAX_DECKS]> {
    let n = columns.max(2);
    (0..n)
        .map(|i| {
            let x = i as f32 / (n - 1) as f32;
            if x <= PLAYHEAD {
                let u = if PLAYHEAD > 1e-6 { x / PLAYHEAD } else { 1.0 };
                history.sample(u, current)
            } else {
                let t = (x - PLAYHEAD) / (1.0 - PLAYHEAD).max(1e-6) * PREVIEW_SECONDS;
                preview_at(current, schedule, t, n_decks)
            }
        })
        .collect()
}

/// Interior divider `k` (0 is between deck 0 and 1) at column `x`, with
/// liquid offset applied. Outer edges stay 0 and the stack's bottom.
pub fn rippled_stack(
    shares: [f32; MAX_DECKS],
    n_decks: usize,
    x: f32,
    time: f32,
    energy: f32,
    past: bool,
    beat_phases: [f32; MAX_DECKS],
) -> [f32; MAX_DECKS + 1] {
    let n = n_decks.min(MAX_DECKS);
    let mut e = stacked_from_top(shares, n);
    let bottom = e[n].clamp(0.0, 1.0);
    if bottom <= 1e-4 {
        return e;
    }
    for k in 1..n {
        // Only the meeting of two audible bands ripples. A silent neighbour
        // would otherwise steal a sliver and draw a divider on the well edge.
        if (e[k] - e[k - 1]).abs() < 1e-4 || (e[k + 1] - e[k]).abs() < 1e-4 {
            continue;
        }
        let beat = if e[k] - e[k - 1] >= e[k + 1] - e[k] {
            beat_phases[k - 1]
        } else {
            beat_phases[k]
        };
        let off = divider_offset(x, time, energy, beat, k as u32, past);
        let lo = e[k - 1] + 0.01;
        let hi = e[k + 1] - 0.01;
        e[k] = (e[k] + off).clamp(lo.min(hi), hi.max(lo));
    }
    e[n] = bottom;
    e
}

/// Closed SVG paths for each deck's past band and upcoming band, plus the
/// interior divider strokes, in a `w` by `h` box. Empty strings for silent
/// bands.
pub fn stacked_paths(
    columns: &[[f32; MAX_DECKS]],
    n_decks: usize,
    w: f32,
    h: f32,
    time: f32,
    energy: f32,
    beat_phases: [f32; MAX_DECKS],
) -> ([String; MAX_DECKS], [String; MAX_DECKS], String) {
    let empty = [String::new(), String::new(), String::new(), String::new()];
    if w < 1.0 || h < 1.0 || columns.len() < 2 {
        return (empty.clone(), empty, String::new());
    }
    let n_decks = n_decks.min(MAX_DECKS);
    let n = columns.len();
    let mut xs = Vec::with_capacity(n);
    let mut edges = Vec::with_capacity(n);
    for (i, shares) in columns.iter().enumerate() {
        let x = i as f32 / (n - 1) as f32;
        xs.push(x * w);
        edges.push(rippled_stack(
            *shares,
            n_decks,
            x,
            time,
            energy,
            x <= PLAYHEAD,
            beat_phases,
        ));
    }
    let play_x = PLAYHEAD * w;
    let play_i = xs.iter().position(|&x| x >= play_x).unwrap_or(n - 1);
    let mut past = empty.clone();
    let mut future = empty.clone();
    for d in 0..n_decks {
        past[d] = closed_band(&xs[..=play_i], &edges[..=play_i], d, h);
        future[d] = closed_band(&xs[play_i..], &edges[play_i..], d, h);
    }
    (past, future, divider_path(&xs, &edges, n_decks, h))
}

fn closed_band(xs: &[f32], edges: &[[f32; MAX_DECKS + 1]], deck: usize, h: f32) -> String {
    if xs.len() < 2 {
        return String::new();
    }
    let mut thick = 0.0f32;
    for e in edges {
        thick = thick.max((e[deck + 1] - e[deck]).abs());
    }
    if thick * h < 0.4 {
        return String::new();
    }
    use std::fmt::Write;
    let mut s = String::new();
    let _ = write!(s, "M {:.1} {:.1}", xs[0], edges[0][deck] * h);
    for i in 1..xs.len() {
        let _ = write!(s, " L {:.1} {:.1}", xs[i], edges[i][deck] * h);
    }
    for i in (0..xs.len()).rev() {
        let _ = write!(s, " L {:.1} {:.1}", xs[i], edges[i][deck + 1] * h);
    }
    s.push_str(" Z");
    s
}

fn divider_path(xs: &[f32], edges: &[[f32; MAX_DECKS + 1]], n_decks: usize, h: f32) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    for k in 1..n_decks {
        let mut drawing = false;
        for i in 0..xs.len() {
            let above = (edges[i][k] - edges[i][k - 1]).abs() * h;
            let below = (edges[i][k + 1] - edges[i][k]).abs() * h;
            if above < 0.4 || below < 0.4 {
                drawing = false;
                continue;
            }
            let y = edges[i][k] * h;
            if !drawing {
                let _ = write!(s, "M {:.1} {:.1}", xs[i], y);
                drawing = true;
            } else {
                let _ = write!(s, " L {:.1} {:.1}", xs[i], y);
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_mix_is_all_zero() {
        assert_eq!(normalize_shares(&[0.0, 0.0, 0.0, 0.0], 4), [0.0; 4]);
        assert_eq!(percents([0.0; 4], 4), [0; 4]);
        assert_eq!(audible_count([0.0; 4], 2), 0);
    }

    #[test]
    fn one_deck_is_the_whole_mix() {
        let s = normalize_shares(&[0.8, 0.0], 2);
        assert!((s[0] - 1.0).abs() < 1e-6 && s[1] == 0.0);
        assert_eq!(percents(s, 2), [100, 0, 0, 0]);
    }

    #[test]
    fn two_equal_decks_split_evenly() {
        let s = normalize_shares(&[1.0, 1.0], 2);
        assert!((s[0] - 0.5).abs() < 1e-6 && (s[1] - 0.5).abs() < 1e-6);
        assert_eq!(percents(s, 2), [50, 50, 0, 0]);
    }

    #[test]
    fn percents_sum_to_one_hundred() {
        let s = normalize_shares(&[0.2, 0.2, 0.2], 3);
        let p = percents(s, 3);
        assert_eq!(p[0] + p[1] + p[2], 100);
        assert_eq!(p[3], 0);
    }

    #[test]
    fn four_deck_layout_ignores_nothing_beyond_n() {
        let s = normalize_shares(&[1.0, 1.0, 1.0, 1.0], 2);
        assert!((s[0] - 0.5).abs() < 1e-6 && (s[1] - 0.5).abs() < 1e-6);
        assert_eq!(s[2], 0.0);
    }

    #[test]
    fn stacked_edges_run_from_the_top() {
        let e = stacked_from_top([0.25, 0.75, 0.0, 0.0], 2);
        assert!((e[0] - 0.0).abs() < 1e-6);
        assert!((e[1] - 0.25).abs() < 1e-6);
        assert!((e[2] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn manual_preview_holds_the_current_mix() {
        let cur = [0.6, 0.4, 0.0, 0.0];
        let got = preview_at(cur, MixSchedule::default(), 4.0, 2);
        assert_eq!(got, cur);
    }

    #[test]
    fn automix_preview_moves_to_the_incoming_deck() {
        let cur = [0.5, 0.5, 0.0, 0.0];
        let mix = MixSchedule {
            active: true,
            mixing: true,
            from: 0,
            to: 1,
            remaining: 4.0,
            duration: 8.0,
            ..MixSchedule::default()
        };
        let mid = preview_at(cur, mix, 2.0, 2);
        assert!((mid[0] - 0.25).abs() < 1e-5, "{mid:?}");
        assert!((mid[1] - 0.75).abs() < 1e-5, "{mid:?}");
        let end = preview_at(cur, mix, 4.0, 2);
        assert!((end[1] - 1.0).abs() < 1e-5 && end[0].abs() < 1e-5);
    }

    #[test]
    fn cued_mix_holds_then_crosses() {
        let cur = [1.0, 0.0, 0.0, 0.0];
        let wait = MixSchedule {
            active: true,
            mixing: false,
            from: 0,
            to: 1,
            until_start: 2.0,
            duration: 2.0,
            ..MixSchedule::default()
        };
        assert_eq!(preview_at(cur, wait, 1.0, 2), cur);
        let half = preview_at(cur, wait, 3.0, 2);
        assert!((half[0] - 0.5).abs() < 1e-5 && (half[1] - 0.5).abs() < 1e-5);
    }

    #[test]
    fn beat_phase_wraps_the_bar() {
        assert!((beat_phase(0.0, 4.0) - 0.0).abs() < 1e-6);
        assert!((beat_phase(2.5, 4.0) - 2.5).abs() < 1e-6);
        assert!((beat_phase(4.0, 4.0) - 0.0).abs() < 1e-6);
        assert!((beat_phase(3.25, 3.0) - 0.25).abs() < 1e-6);
        assert_eq!(meter_label(3), "3/4");
        assert_eq!(meter_label(4), "4/4");
    }

    #[test]
    fn history_grows_from_the_playhead() {
        let mut t = MixTimeline::new();
        let now = [1.0, 0.0, 0.0, 0.0];
        t.tick(now, 0.0, true);
        // Nothing recorded yet to the left: oldest is empty, newest is now.
        let left = t.sample(0.0, now);
        assert_eq!(left, [0.0; 4]);
        let right = t.sample(1.0, now);
        assert!((right[0] - 1.0).abs() < 1e-5);
        for _ in 0..((SAMPLE_HZ * 2.0) as usize) {
            t.tick(now, SAMPLE_DT, true);
        }
        let mid = t.sample(0.9, now);
        assert!(mid[0] > 0.9, "{mid:?}");
    }

    #[test]
    fn paused_history_does_not_scroll() {
        let mut t = MixTimeline::new();
        t.tick([1.0, 0.0, 0.0, 0.0], SAMPLE_DT, true);
        t.tick([1.0, 0.0, 0.0, 0.0], SAMPLE_DT, true);
        let filled = t.filled;
        t.tick([0.5, 0.5, 0.0, 0.0], 1.0, false);
        assert_eq!(t.filled, filled);
        let now = t.sample(1.0, [0.5, 0.5, 0.0, 0.0]);
        assert!((now[0] - 0.5).abs() < 1e-5 && (now[1] - 0.5).abs() < 1e-5);
    }

    #[test]
    fn playhead_splits_history_and_preview() {
        let mut hist = MixTimeline::new();
        let cur = [1.0, 0.0, 0.0, 0.0];
        hist.tick(cur, SAMPLE_DT, true);
        let cols = timeline_columns(&hist, cur, MixSchedule::default(), 2, 11);
        assert_eq!(cols.len(), 11);
        let play = (PLAYHEAD * 10.0).round() as usize;
        assert!((cols[play][0] - 1.0).abs() < 1e-5);
        assert_eq!(cols[cols.len() - 1], cur);
    }

    #[test]
    fn timeline_preview_follows_an_automix_mix() {
        let hist = MixTimeline::new();
        let cur = [1.0, 0.0, 0.0, 0.0];
        let mix = MixSchedule {
            active: true,
            mixing: true,
            to: 1,
            remaining: PREVIEW_SECONDS,
            duration: PREVIEW_SECONDS,
            ..MixSchedule::default()
        };
        let cols = timeline_columns(&hist, cur, mix, 2, 11);
        let last = *cols.last().unwrap();
        assert!(last[1] > 0.9, "{last:?}");
        assert!(last[0] < 0.1, "{last:?}");
    }

    #[test]
    fn stacked_paths_fill_two_equal_decks() {
        let cols = vec![[0.5, 0.5, 0.0, 0.0]; 11];
        let (past, future, div) = stacked_paths(&cols, 2, 400.0, 100.0, 0.0, 0.5, [0.0; 4]);
        assert!(past[0].starts_with('M'), "{}", past[0]);
        assert!(past[1].starts_with('M'), "{}", past[1]);
        assert!(future[0].starts_with('M'), "{}", future[0]);
        assert!(past[2].is_empty() && past[3].is_empty());
        assert!(div.contains('M'), "{div}");
    }

    #[test]
    fn one_deck_has_no_divider() {
        let cols = vec![[1.0, 0.0, 0.0, 0.0]; 8];
        let (past, _, div) = stacked_paths(&cols, 2, 200.0, 80.0, 1.3, 1.0, [1.5; 4]);
        assert!(past[0].contains('Z'));
        assert!(past[1].is_empty());
        assert!(div.is_empty(), "{div}");
    }
}
