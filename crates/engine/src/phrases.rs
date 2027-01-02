//! Phrases: a track cut into sections of whole bars (intro, build, drop,
//! breakdown, outro) from its beat grid and waveform.
//!
//! Each bar gets the mean level of the low, mid and high bands. The
//! detector measures the track's phrase period in whole bars from how
//! regularly strong changes repeat on one phase, falling back to the 4-bar
//! step with the 8/16-bar prior when none stands out. It then estimates the
//! phrase phase: which bar of that period its changes fall on, scored from
//! the harmony novelty, the level changes between bars and the kick
//! changes, with bar 1 when the music gives no usable phase. A dynamic
//! program then picks the cuts that fit the levels best with as few sections
//! as it can, scored also on the boundary evidence (harmony, level and kick
//! changes). Cuts stay on bar lines and prefer the measured period and
//! estimated phase, but strong off-phase boundaries are allowed; middle
//! sections can be 4 to 32 bars when the music supports them, with whole
//! periods cheaper. The first and last section may also be 4 bars for a
//! pickup or a tail, and the last may end off the bar grid. Each cut then
//! moves by whole periods to where the bass comes in or drops out, so a kick
//! entering a whole period early ends the intro there; where the drums come
//! or go too, the move waits for the kick on the beat, so a bass swell or
//! riser before them doesn't count.
//! A section is a drop when its bass and level come close
//! to the track's strongest section's, and a chorus (main groove) when they
//! are a little further off; the others are named by where they fall. Neighbours of the same kind merge.
//! The optional parameters can also add 16-step sub-bar changes, recurrence/lag
//! novelty and a local-maximum prominence gate to the boundary evidence
//! (phrase-bench experiments; all off by default).
//!
//! The method follows the research in the project notes
//! (phrase-analysis-review.md); it was written for openDJ.

use crate::track::{Chroma, Marker, MarkerKind, Track, WaveformBin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhraseKind {
    Intro,
    /// Rising into a drop (an "up").
    Build,
    /// The peak.
    Drop,
    /// The bass gone (a break or bridge).
    Breakdown,
    Outro,
    /// Strong but short of the peak: the main groove or a chorus.
    Chorus,
    /// A song's verse: the bass playing, short of a chorus, and coming
    /// back later in the track.
    Verse,
}

impl PhraseKind {
    const ALL: [Self; 7] = [
        Self::Intro,
        Self::Build,
        Self::Drop,
        Self::Breakdown,
        Self::Outro,
        Self::Chorus,
        Self::Verse,
    ];

    /// What the library calls it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Intro => "Intro",
            Self::Build => "Build",
            Self::Drop => "Drop",
            Self::Breakdown => "Breakdown",
            Self::Outro => "Outro",
            Self::Chorus => "Chorus",
            Self::Verse => "Verse",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phrase {
    /// Where it starts, in seconds; the first phrase starts at 0.
    pub start: f64,
    pub kind: PhraseKind,
    /// How intense it is next to the rest of the track, 1 (its quietest
    /// part) to 10 (its peak); 0 when not known (phrases from the library,
    /// which are found again with their energy once the track loads).
    pub energy: u8,
}

/// Longest section in bars, and shortest middle section when the phase is
/// pinned (estimated-phase cuts may use 4-bar middle sections).
const MIN_BARS: usize = 8;
const MAX_BARS: usize = 32;
/// The first and last section can be this short.
const MIN_EDGE_BARS: usize = 4;
/// Fewer bars than this: too short for phrases.
const MIN_TRACK_BARS: usize = 16;
/// The phrase period assumed when the music gives none: the 8/16-bar prior.
const FALLBACK_PERIOD: usize = 8;
/// The preferred bar grid when no phrase period stands out; off-phase cuts
/// and lengths that are not whole 8/16-bar phrases still pay `NOT_EIGHT`.
const FALLBACK_GRID: usize = MIN_EDGE_BARS;
/// How much each band counts when fitting: bass most, as that is what
/// drops and breakdowns change.
const BAND_WEIGHT: [f32; 3] = [1.5, 1.0, 0.7];
/// The price of one more section, in squared level units. Higher means
/// fewer, longer phrases.
const PER_SECTION: f32 = 1.2;
/// The price of a length that is not a multiple of the whole period (8
/// bars in the fallback), and of an off-phase cut when the phase is
/// estimated.
const NOT_EIGHT: f32 = 0.4;
/// How far a cut may move to where the bass comes in or drops out, and
/// how big that change must be (in normalised bass level).
const SNAP_BARS: usize = 4;
const SNAP_JUMP: f32 = 0.2;
/// A trailing Outro longer than this many bars needs quiet, wind-down
/// sections as evidence; length alone does not make one.
const LONG_OUTRO_BARS: usize = 64;
/// The kick comes in (or drops out) with the bass when the side with drums
/// has at least this much more kick (normalised, see [`kick`]), and this
/// many times as much: a build's light drums count, next to a silent intro.
const KICK_JUMP: f32 = 0.03;
const KICK_RATIO: f32 = 2.0;
/// A drop: bass and overall level at least this share of the track's
/// strongest section's.
const DROP_SHARE: f32 = 0.85;
/// A chorus (main groove): short of a drop, but bass at least the first
/// share and level at least the second of the strongest section's.
const CHORUS_LOW_SHARE: f32 = 0.6;
const CHORUS_LEVEL_SHARE: f32 = 0.7;
/// Bars on each side of a possible cut that the harmony is compared over
/// (Foote's checkerboard novelty on the bars' chroma).
const NOVELTY_BARS: usize = 4;
/// How much boundary evidence (harmony, level and kick changes) counts
/// towards a cut, in the same units as `PER_SECTION`, and the evidence
/// below which it doesn't count at all.
const NOVELTY_WEIGHT: f32 = 4.0;
const NOVELTY_FLOOR: f32 = 0.05;
/// Two sections whose bars match at least this well (0..1) are the same
/// part played again: a chorus coming back, or a second verse.
const REPEAT_SIM: f32 = 0.8;
/// The band difference (weighted RMS of normalised levels) at which two
/// bars stop counting as alike.
const BAND_APART: f32 = 0.4;
/// A verse keeps the bass going and much of the level: at least these
/// shares of the strongest section's.
const VERSE_LOW_SHARE: f32 = 0.35;
const VERSE_LEVEL_SHARE: f32 = 0.45;

/// Whether the track's waveform covers all of it, so its phrases can be
/// found (while it is still being analysed they can't).
pub fn waveform_ready(track: &Track) -> bool {
    let wave = &track.waveform;
    wave.bins_per_second > 0.0
        && track.duration > 0.0
        && wave
            .levels
            .first()
            .is_some_and(|l| l.len() as f64 / wave.bins_per_second >= track.duration - 0.5)
}

/// Phrases as the library keeps them: markers of kind phrase, each
/// ending where the next starts (the last at `duration`).
pub fn to_markers(phrases: &[Phrase], duration: f64) -> Vec<Marker> {
    phrases
        .iter()
        .enumerate()
        .map(|(i, p)| Marker {
            kind: MarkerKind::Phrase,
            seconds: p.start,
            end: Some(phrases.get(i + 1).map_or(duration, |n| n.start)),
            name: p.kind.name().to_string(),
            color: None,
            detected: true,
        })
        .collect()
}

/// The detected phrases stored with a track, earliest first.
pub fn stored(track: &Track) -> Vec<Phrase> {
    let mut out: Vec<Phrase> = track
        .info
        .markers
        .iter()
        .filter(|m| m.kind == MarkerKind::Phrase && m.detected)
        .filter_map(|m| {
            Some(Phrase {
                start: m.seconds,
                kind: PhraseKind::from_name(&m.name)?,
                energy: 0,
            })
        })
        .collect();
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// Whether the track has phrases from an import, which detected ones
/// don't replace.
pub fn imported(track: &Track) -> bool {
    track
        .info
        .markers
        .iter()
        .any(|m| m.kind == MarkerKind::Phrase && !m.detected)
}

/// `markers` with its detected phrases replaced by `phrases`.
pub fn with_phrases(markers: &[Marker], phrases: Vec<Marker>) -> Vec<Marker> {
    let mut out: Vec<Marker> = markers
        .iter()
        .filter(|m| !(m.kind == MarkerKind::Phrase && m.detected))
        .cloned()
        .chain(phrases)
        .collect();
    out.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    out
}

/// The phrases of a track, earliest first; empty without a tempo or
/// waveform, for a track shorter than 16 bars, or when it all sounds alike.
pub fn detect(track: &Track) -> Vec<Phrase> {
    detect_with(track, &Params::default())
}

/// The knobs of the section fit, for trying other settings (phrase-bench);
/// [`Params::default`] is what [`detect`] uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// See `PER_SECTION`.
    pub per_section: f32,
    /// See `NOVELTY_WEIGHT`.
    pub novelty_weight: f32,
    /// See `NOT_EIGHT`.
    pub not_eight: f32,
    /// See `BAND_WEIGHT`.
    pub band_weight: [f32; 3],
    /// Whether cuts move to where the bass comes in or drops out.
    pub snap: bool,
    /// Where a cut's bar index falls within the phrase period; None
    /// estimates it from the track. Some pins cuts to that phase.
    pub phase: Option<usize>,
    /// The phrase period in bars; None measures it from the music (falling
    /// back to the 8/16-bar prior as a preference when the music gives no
    /// period).
    pub period: Option<usize>,
    /// Weight of 16-step sub-bar level changes added to the boundary
    /// evidence; 0 leaves them out (the default).
    pub subbar_weight: f32,
    /// Weight of recurrence/lag novelty added to the boundary evidence; 0
    /// leaves it out (the default).
    pub recurrence_weight: f32,
    /// Minimum local-maximum prominence (0..1) of a boundary for its
    /// evidence to count; 0 keeps all evidence (the default).
    pub boundary_gate: f32,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            per_section: PER_SECTION,
            novelty_weight: NOVELTY_WEIGHT,
            not_eight: NOT_EIGHT,
            band_weight: BAND_WEIGHT,
            snap: true,
            phase: None,
            period: None,
            subbar_weight: 0.0,
            recurrence_weight: 0.0,
            boundary_gate: 0.0,
        }
    }
}

/// Equal sub-bar steps measured for each bar, for finer features than the
/// bar's mean.
pub const SUBBAR_STEPS: usize = 16;

/// What the detector measures in each whole bar of a track.
#[derive(Clone, Debug)]
pub struct BarFeatures {
    /// Where each bar starts, in seconds.
    pub starts: Vec<f64>,
    /// Low, mid and high band levels, each band scaled so the track's loud
    /// bars (90th percentile) are 1.
    pub levels: Vec<[f32; 3]>,
    /// The kick on the beat (see `kick`), scaled the same way.
    pub kicks: Vec<f32>,
    /// Each bar's chroma, unit length; None without one.
    pub chroma: Option<Vec<[f32; 12]>>,
    /// Low, mid and high levels in [`SUBBAR_STEPS`] equal steps of each bar,
    /// scaled with the same band factors as `levels`.
    pub steps: Vec<[[f32; 3]; SUBBAR_STEPS]>,
}

/// The track's bars and what they sound like; None without a tempo or
/// waveform, or for a track shorter than 16 bars.
pub fn bar_features(track: &Track) -> Option<BarFeatures> {
    let wave = &track.waveform;
    let slices = wave.levels.first()?;
    if track.bpm <= 0.0 || slices.is_empty() || wave.bins_per_second <= 0.0 {
        return None;
    }
    // Bars start at the first bar line at or after the start (bar lines
    // every `bar` beats from beat 0, as the waveform draws them).
    let bar = track.beats_per_bar();
    let first = (track.beat_at(0.0) / bar - 1e-6).ceil() * bar;
    let mut starts = Vec::new();
    let mut ends = Vec::new();
    let mut levels = Vec::new();
    let mut kicks = Vec::new();
    let mut steps = Vec::new();
    let slice = |s: f64| ((s * wave.bins_per_second) as usize).min(slices.len());
    loop {
        let beat = first + bar * starts.len() as f64;
        let (a, b) = (track.seconds_at(beat), track.seconds_at(beat + bar));
        if b > track.duration {
            break;
        }
        let (i, j) = (slice(a), slice(b));
        if i >= j {
            break;
        }
        // RMS bytes are square roots of the level; squared, they are levels.
        let mut sum = [0f32; 3];
        for bin in &slices[i..j] {
            for (k, s) in sum.iter_mut().enumerate() {
                *s += (bin[4 + k] as f32 / 255.0).powi(2);
            }
        }
        let mut bar_steps = [[0f32; 3]; SUBBAR_STEPS];
        for (k, step) in bar_steps.iter_mut().enumerate() {
            let step_a = i + (j - i) * k / SUBBAR_STEPS;
            let step_b = (i + (j - i) * (k + 1) / SUBBAR_STEPS)
                .max(step_a + 1)
                .min(j);
            let step_a = step_a.min(j - 1);
            let mut step_sum = [0f32; 3];
            for bin in &slices[step_a..step_b] {
                for (band, s) in step_sum.iter_mut().enumerate() {
                    *s += (bin[4 + band] as f32 / 255.0).powi(2);
                }
            }
            let count = (step_b - step_a).max(1) as f32;
            *step = step_sum.map(|s| s / count);
        }
        starts.push(a);
        ends.push(b);
        levels.push(sum.map(|s| s / (j - i) as f32));
        kicks.push(kick(slices, bar, |b| slice(track.seconds_at(beat + b))));
        steps.push(bar_steps);
    }
    if levels.len() < MIN_TRACK_BARS {
        return None;
    }
    let scales = band_scales(&levels);
    scale_levels(&mut levels, scales);
    for bar_steps in &mut steps {
        for step in bar_steps.iter_mut() {
            for (k, value) in step.iter_mut().enumerate() {
                *value /= scales[k];
            }
        }
    }
    normalise_one(&mut kicks);
    let chroma = bar_chroma(&wave.chroma, &starts, &ends);
    Some(BarFeatures {
        starts,
        levels,
        kicks,
        chroma,
        steps,
    })
}

/// [`detect`] with other settings.
pub fn detect_with(track: &Track, params: &Params) -> Vec<Phrase> {
    bar_features(track).map_or_else(Vec::new, |f| detect_bars(&f, params))
}

/// [`detect_with`] on bars already measured.
pub fn detect_bars(f: &BarFeatures, params: &Params) -> Vec<Phrase> {
    let novelty = f
        .chroma
        .as_deref()
        .map_or_else(|| vec![0.0; f.levels.len()], novelty);
    let boundary = boundary_for(f, &novelty, params);
    let (period, _, phase) = resolved_grid(f, &novelty, params);
    let cuts = segment(&f.levels, &boundary, phase, period, params);
    from_cuts_with_period(f, &cuts, params.snap, period, params.phase.is_none())
}

/// The bar grid the detector fits cuts on and the phase within it: the
/// measured phrase period in bars, or the 4-bar fallback, and the bar
/// index cuts fall on (estimated from the music unless `params.phase` pins
/// it).
pub fn phrase_grid(f: &BarFeatures, params: &Params) -> (usize, usize) {
    let novelty = f
        .chroma
        .as_deref()
        .map_or_else(|| vec![0.0; f.levels.len()], novelty);
    let (_, grid, phase) = resolved_grid(f, &novelty, params);
    (grid, phase)
}

fn resolved_grid(
    f: &BarFeatures,
    harmony: &[f32],
    params: &Params,
) -> (Option<usize>, usize, usize) {
    let period = params.period.map(|p| p.max(1)).or_else(|| phrase_period(f));
    let grid = period.unwrap_or(FALLBACK_GRID);
    let phase = params.phase.map_or_else(
        || estimate_phase(&f.levels, &f.kicks, harmony, grid),
        |p| p % grid,
    );
    (period, grid, phase)
}

/// How much the weighted band levels change from the bar before; 0 at bar 0.
fn level_changes(levels: &[[f32; 3]]) -> Vec<f32> {
    let mut out = vec![0.0; levels.len()];
    let weight: f32 = BAND_WEIGHT.iter().sum();
    for i in 1..levels.len() {
        out[i] = ((0..3)
            .map(|k| BAND_WEIGHT[k] * (levels[i][k] - levels[i - 1][k]).powi(2))
            .sum::<f32>()
            / weight)
            .sqrt();
    }
    out
}

/// How much the kick changes from the bar before; 0 at bar 0.
fn kick_changes(kicks: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0; kicks.len()];
    for i in 1..kicks.len() {
        out[i] = (kicks[i] - kicks[i - 1]).abs();
    }
    out
}

/// The phrase phase (index modulo `period`) of the music's changes: harmony
/// novelty, level change and kick change each pick the phase where its
/// changes concentrate and vote, weighted by its total so no measure's units
/// dominate. 0 unless a strict majority agrees on another phase, at least
/// two of its changes stand out as local peaks, and it wins clearly over
/// the runner-up, so one change or a split vote does not move the grid off
/// bar 1.
fn estimate_phase(levels: &[[f32; 3]], kicks: &[f32], harmony: &[f32], period: usize) -> usize {
    let period = period.max(1);
    let level = level_changes(levels);
    let kick = kick_changes(kicks);
    let mut score = vec![0f32; period];
    let mut votes = vec![0usize; period];
    let mut peak_at = vec![false; levels.len()];
    let mut active = 0usize;
    for curve in [harmony, &level, &kick] {
        let total: f32 = curve.iter().sum();
        if total <= 1e-6 {
            continue;
        }
        active += 1;
        let mut part = vec![0f32; period];
        for (i, &v) in curve.iter().enumerate().skip(1) {
            part[i % period] += v / total;
            let next = curve.get(i + 1).copied().unwrap_or(0.0);
            if v > 0.0 && v >= curve[i - 1] && v > next {
                peak_at[i] = true;
            }
        }
        for p in 0..period {
            score[p] += part[p];
        }
        let chosen = (0..period).fold(0, |b, p| if part[p] > part[b] { p } else { b });
        votes[chosen] += 1;
    }
    let mut peaks = vec![0usize; period];
    for (i, _) in peak_at.iter().enumerate().filter(|(_, &peak)| peak) {
        peaks[i % period] += 1;
    }
    let mut best = 0;
    for p in 1..period {
        if (votes[p], score[p]) > (votes[best], score[best]) {
            best = p;
        }
    }
    let runner_up = (0..period)
        .filter(|&p| p != best)
        .map(|p| score[p])
        .fold(0.0f32, f32::max);
    if best != 0 && (votes[best] * 2 <= active || peaks[best] < 2 || score[best] < 1.05 * runner_up)
    {
        return 0;
    }
    best
}

/// Phrases from sections that start on bars `cuts` (ascending, the first
/// 0), found any way: each is moved to the bass when `snap`, then named,
/// and neighbours of the same kind merge.
pub fn from_cuts(f: &BarFeatures, cuts: &[usize], snap: bool) -> Vec<Phrase> {
    from_cuts_with_period(f, cuts, snap, phrase_period(f), true)
}

fn from_cuts_with_period(
    f: &BarFeatures,
    cuts: &[usize],
    snap: bool,
    period: Option<usize>,
    flexible: bool,
) -> Vec<Phrase> {
    let (levels, starts) = (&f.levels, &f.starts);
    let cuts = if snap {
        refine(levels, &f.kicks, cuts, period, flexible)
    } else {
        cuts.to_vec()
    };
    let repeats = repeats(levels, f.chroma.as_deref(), &cuts);
    let kinds = classify(levels, &cuts, &repeats);
    let energy = Energy::of(levels);
    let n = levels.len();
    let mut phrases: Vec<Phrase> = Vec::new();
    // The first bar of each phrase kept, for its energy.
    let mut first_bars: Vec<usize> = Vec::new();
    for (i, (&cut, kind)) in cuts.iter().zip(kinds).enumerate() {
        if phrases.last().is_some_and(|p| p.kind == kind) {
            continue;
        }
        phrases.push(Phrase {
            start: if i == 0 { 0.0 } else { starts[cut] },
            kind,
            energy: 0,
        });
        first_bars.push(cut);
    }
    for (i, p) in phrases.iter_mut().enumerate() {
        let end = first_bars.get(i + 1).copied().unwrap_or(n);
        p.energy = energy.of_bars(levels, first_bars[i], end);
    }
    // One phrase for the whole track says nothing.
    if phrases.len() < 2 {
        phrases.clear();
    }
    phrases
}

/// Each bar's chroma (12 pitch classes, unit length; zero for a silent
/// bar), from the analysis's chroma steps whose middle falls in the bar;
/// None when the analysis kept no chroma.
fn bar_chroma(chroma: &Chroma, starts: &[f64], ends: &[f64]) -> Option<Vec<[f32; 12]>> {
    if chroma.steps.is_empty() || chroma.per_second <= 0.0 {
        return None;
    }
    let rate = chroma.per_second;
    let steps = &chroma.steps;
    let bars = starts
        .iter()
        .zip(ends)
        .map(|(&a, &b)| {
            let first = ((a * rate - 0.5).ceil().max(0.0)) as usize;
            let last = ((b * rate - 0.5).ceil().max(0.0)) as usize;
            let mut range = first.min(steps.len())..last.min(steps.len());
            if range.is_empty() {
                // A bar shorter than a step: the step it sits in.
                let k = ((a + b) / 2.0 * rate) as usize;
                range = k.min(steps.len().saturating_sub(1))..(k + 1).min(steps.len());
            }
            let mut v = [0f32; 12];
            for step in &steps[range] {
                (0..12).for_each(|c| v[c] += step[c] as f32);
            }
            let len = v.iter().map(|x| x * x).sum::<f32>().sqrt();
            if len > 1e-6 {
                v.iter_mut().for_each(|x| *x /= len);
            }
            v
        })
        .collect();
    Some(bars)
}

/// How alike two bars' harmony is, 0..1: the cosine of their chroma (both
/// silent count as alike).
fn chroma_sim(a: &[f32; 12], b: &[f32; 12]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let silent = |v: &[f32; 12]| v.iter().all(|&x| x == 0.0);
    match (silent(a), silent(b)) {
        (true, true) => 1.0,
        (false, false) => dot.clamp(0.0, 1.0),
        _ => 0.0,
    }
}

/// For each bar, how much the harmony changes as it starts (0 for the first
/// and last few): Foote's checkerboard novelty, the mean likeness of the
/// bars on the same side of the bar line minus that of bars on opposite
/// sides, over `NOVELTY_BARS` either way. A chord loop shorter than that
/// averages out, so only a real change (new chords, a vocal or lead
/// entering on new notes) stands out, even at the same loudness.
fn novelty(chroma: &[[f32; 12]]) -> Vec<f32> {
    let n = chroma.len();
    let l = NOVELTY_BARS;
    let mut out = vec![0.0; n];
    if n < 2 * l {
        return out;
    }
    for (i, o) in out.iter_mut().enumerate().take(n - l + 1).skip(l) {
        let (mut same, mut across) = (0.0, 0.0);
        for a in i - l..i + l {
            for b in i - l..i + l {
                let sim = chroma_sim(&chroma[a], &chroma[b]);
                if (a < i) == (b < i) {
                    same += sim;
                } else {
                    across += sim;
                }
            }
        }
        let pairs = (2 * l * l) as f32;
        *o = ((same - across) / pairs).max(0.0);
    }
    out
}

/// How alike two bars are, 0..1: their band levels, and their harmony
/// when known (a chroma cosine of 0.5 or less counts as unlike).
fn bar_sim(levels: &[[f32; 3]], chroma: Option<&[[f32; 12]]>, a: usize, b: usize) -> f32 {
    let w: f32 = BAND_WEIGHT.iter().sum();
    let d = ((0..3)
        .map(|k| BAND_WEIGHT[k] * (levels[a][k] - levels[b][k]).powi(2))
        .sum::<f32>()
        / w)
        .sqrt();
    let bands = (1.0 - d / BAND_APART).clamp(0.0, 1.0);
    match chroma {
        Some(c) => {
            let harmony = ((chroma_sim(&c[a], &c[b]) - 0.5) / 0.5).clamp(0.0, 1.0);
            0.5 * bands + 0.5 * harmony
        }
        None => bands,
    }
}

/// For each pair of sections (`cuts` are their first bars), whether the
/// later one plays the earlier one again: their bars match, in order, at
/// least `REPEAT_SIM` on average, with up to 2 bars' slack in where each
/// was cut, and neither is under half the other's length.
fn repeats(levels: &[[f32; 3]], chroma: Option<&[[f32; 12]]>, cuts: &[usize]) -> Vec<Vec<bool>> {
    let n = levels.len();
    let ends: Vec<usize> = cuts.iter().skip(1).copied().chain([n]).collect();
    let s = cuts.len();
    let mut out = vec![vec![false; s]; s];
    for x in 0..s {
        for y in x + 1..s {
            let (lx, ly) = (ends[x] - cuts[x], ends[y] - cuts[y]);
            if 2 * lx.min(ly) < lx.max(ly) {
                continue;
            }
            let best = (-2i64..=2)
                .filter_map(|shift| {
                    let a0 = cuts[x];
                    let b0 = cuts[y] as i64 + shift;
                    if b0 < 0 {
                        return None;
                    }
                    let b0 = b0 as usize;
                    let len = lx.min(ly).min(n.saturating_sub(b0));
                    (len >= MIN_EDGE_BARS).then(|| {
                        (0..len)
                            .map(|k| bar_sim(levels, chroma, a0 + k, b0 + k))
                            .sum::<f32>()
                            / len as f32
                    })
                })
                .fold(0.0, f32::max);
            if best >= REPEAT_SIM {
                out[x][y] = true;
                out[y][x] = true;
            }
        }
    }
    out
}

/// A track's energy scale: its bars' intensity (bass weighted) between
/// its 5th and 95th percentile becomes 1 to 10.
struct Energy {
    low: f32,
    high: f32,
}

impl Energy {
    fn bar(l: &[f32; 3]) -> f32 {
        0.6 * l[0] + 0.2 * l[1] + 0.2 * l[2]
    }

    fn of(levels: &[[f32; 3]]) -> Self {
        let mut v: Vec<f32> = levels.iter().map(Self::bar).collect();
        v.sort_by(f32::total_cmp);
        let at = |q: usize| v[(v.len() - 1) * q / 100];
        Energy {
            low: at(5),
            high: at(95),
        }
    }

    /// The energy of bars `a..b`, 1 to 10.
    fn of_bars(&self, levels: &[[f32; 3]], a: usize, b: usize) -> u8 {
        let mean = levels[a..b].iter().map(Self::bar).sum::<f32>() / (b - a).max(1) as f32;
        let span = (self.high - self.low).max(1e-6);
        let t = ((mean - self.low) / span).clamp(0.0, 1.0);
        (1.0 + 9.0 * t).round() as u8
    }
}

/// A bar's kick: how much louder the bass is on each beat's first
/// quarter (a sixteenth note) than over the rest of the beat, averaged over
/// the bar's `beats` beats. A bassline or a riser swelling under the beat has
/// none; drums do. `at` gives the waveform slice of a beat offset into the bar.
fn kick(slices: &[WaveformBin], beats: f64, at: impl Fn(f64) -> usize) -> f32 {
    let low = |i: usize, j: usize| {
        let n = j.saturating_sub(i);
        if n == 0 {
            return 0.0;
        }
        slices[i..j]
            .iter()
            .map(|b| (b[4] as f32 / 255.0).powi(2))
            .sum::<f32>()
            / n as f32
    };
    let count = beats.round().max(1.0) as usize;
    (0..count)
        .map(|b| {
            let b = b as f64;
            let (s, m, e) = (at(b), at(b + 0.25), at(b + 1.0));
            (low(s, m) - low(m, e)).max(0.0)
        })
        .sum::<f32>()
        / count as f32
}

/// Scales one measure so the track's loud bars (90th percentile) are 1.
fn normalise_one(v: &mut [f32]) {
    let mut s = v.to_vec();
    if s.is_empty() {
        return;
    }
    s.sort_by(f32::total_cmp);
    let top = s[(s.len() - 1) * 9 / 10].max(1e-6);
    v.iter_mut().for_each(|x| *x /= top);
}

/// The per-band factors that scale the track's loud bars (90th percentile)
/// to 1.
fn band_scales(levels: &[[f32; 3]]) -> [f32; 3] {
    [0, 1, 2].map(|k| {
        let mut v: Vec<f32> = levels.iter().map(|l| l[k]).collect();
        v.sort_by(f32::total_cmp);
        v[(v.len() - 1) * 9 / 10].max(1e-6)
    })
}

fn scale_levels(levels: &mut [[f32; 3]], scales: [f32; 3]) {
    for l in levels.iter_mut() {
        for (k, value) in l.iter_mut().enumerate() {
            *value /= scales[k];
        }
    }
}

/// Shortest allowed middle section: 4 bars when the phase is estimated and
/// strong changes can split a phrase, the measured period clamped to 4..8
/// for a pinned phase, or 8 bars in the fallback with a pinned phase.
fn inner_min(period: Option<usize>, flexible: bool) -> usize {
    if flexible {
        MIN_EDGE_BARS
    } else if let Some(p) = period {
        p.max(1).clamp(MIN_EDGE_BARS, MIN_BARS)
    } else {
        MIN_BARS
    }
}

/// The price of a section `len` bars long, or None where it isn't allowed;
/// `edge` for the first or last section, `first` for the first one (which
/// must still end on `phase` when locked), `last` for the last one (which
/// may end off the bar grid). The grid is the measured `period`, or the
/// fallback prior.
#[allow(clippy::too_many_arguments)]
fn length_price(
    len: usize,
    edge: bool,
    first: bool,
    last: bool,
    phase: usize,
    period: Option<usize>,
    flexible: bool,
    not_eight: f32,
) -> Option<f32> {
    let grid = period.unwrap_or(FALLBACK_GRID).max(1);
    let inner_min = inner_min(period, flexible);
    if len > MAX_BARS || len < if edge { MIN_EDGE_BARS } else { inner_min } {
        return None;
    }
    if !flexible && !last {
        let on_grid = if first {
            len % grid == phase % grid
        } else {
            len.is_multiple_of(grid)
        };
        if !on_grid {
            return None;
        }
    }
    let whole = period.unwrap_or(FALLBACK_PERIOD).max(1);
    Some(if len.is_multiple_of(whole) {
        0.0
    } else {
        not_eight
    })
}

/// The first bar of each section, ascending, starting with 0. A cut where
/// the music changes (`boundary`, one per bar) costs less, and lengths in
/// the measured period cost less than other whole-bar lengths. With no
/// pinned phase, cuts prefer `phase` but strong off-phase boundaries are
/// allowed.
fn segment(
    levels: &[[f32; 3]],
    boundary: &[f32],
    phase: usize,
    period: Option<usize>,
    p: &Params,
) -> Vec<usize> {
    let flexible = p.phase.is_none();
    let grid = period.unwrap_or(FALLBACK_GRID).max(1);
    let n = levels.len();
    // Prefix sums of the weighted levels and their squares, so a section's
    // squared deviation from its mean is a few subtractions.
    let mut s1 = vec![[0f32; 3]; n + 1];
    let mut s2 = vec![0f32; n + 1];
    for (i, l) in levels.iter().enumerate() {
        let w = [0, 1, 2].map(|k| l[k] * p.band_weight[k]);
        s1[i + 1] = [0, 1, 2].map(|k| s1[i][k] + w[k]);
        s2[i + 1] = s2[i] + w.iter().map(|v| v * v).sum::<f32>();
    }
    let sse = |a: usize, b: usize| {
        let len = (b - a) as f32;
        s2[b] - s2[a] - (0..3).map(|k| (s1[b][k] - s1[a][k]).powi(2)).sum::<f32>() / len
    };
    // best[j]: the cheapest way to cover bars 0..j; from[j]: where its last
    // section starts.
    let mut best = vec![f32::INFINITY; n + 1];
    let mut from = vec![0usize; n + 1];
    best[0] = 0.0;
    for j in 1..=n {
        for i in j.saturating_sub(MAX_BARS)..j {
            if !best[i].is_finite() {
                continue;
            }
            let Some(price) = length_price(
                j - i,
                i == 0 || j == n,
                i == 0,
                j == n,
                phase,
                period,
                flexible,
                p.not_eight,
            ) else {
                continue;
            };
            let bonus = if i == 0 {
                0.0
            } else {
                p.novelty_weight * (boundary[i] - NOVELTY_FLOOR).max(0.0)
            };
            let off_phase = flexible && i > 0 && i % grid != phase % grid;
            let phase_cost = if off_phase { p.not_eight } else { 0.0 };
            let cost = best[i] + sse(i, j) + p.per_section + price + phase_cost - bonus;
            if cost < best[j] {
                best[j] = cost;
                from[j] = i;
            }
        }
    }
    if !best[n].is_finite() {
        // No allowed split (can't happen from 16 bars up, but stay safe).
        return vec![0];
    }
    let mut cuts = Vec::new();
    let mut j = n;
    while j > 0 {
        j = from[j];
        cuts.push(j);
    }
    cuts.reverse();
    cuts
}

/// Moves each cut to where the bass actually comes in or drops out, up to
/// `SNAP_BARS` or one whole `period` either way (whichever is longer), and
/// only by whole `period` phrases: the fit above prefers whole 8- and
/// 16-bar sections, so a kick entering on its own a few bars early would
/// otherwise end up inside the intro. The bass crosses halfway between the
/// levels on either side; the earliest crossing in reach wins. Where the
/// kick (`kicks`, see [`kick`]) changes too, it must cross with the bass,
/// so a bassline or riser swelling in a bar or two before the drums doesn't
/// pull the cut early.
fn refine(
    levels: &[[f32; 3]],
    kicks: &[f32],
    cuts: &[usize],
    period: Option<usize>,
    flexible: bool,
) -> Vec<usize> {
    let n = levels.len();
    let grid = period.unwrap_or(FALLBACK_GRID).max(1);
    let min_middle = inner_min(period, flexible);
    let low = |a: usize, b: usize| levels[a..b].iter().map(|l| l[0]).sum::<f32>() / (b - a) as f32;
    let kick = |a: usize, b: usize| kicks[a..b].iter().sum::<f32>() / (b - a) as f32;
    let mut out = cuts.to_vec();
    for i in 1..cuts.len() {
        let (a, c) = (out[i - 1], cuts[i]);
        let b = cuts.get(i + 1).copied().unwrap_or(n);
        let (before, after) = (low(a, c), low(c, b));
        if (after - before).abs() < SNAP_JUMP {
            continue;
        }
        let half = (before + after) / 2.0;
        let rises = after > before;
        // The kick, where it comes in or drops out with the bass.
        let (kick_before, kick_after) = (kick(a, c), kick(c, b));
        let (lo_kick, hi_kick) = if rises {
            (kick_before, kick_after)
        } else {
            (kick_after, kick_before)
        };
        let kick_half = (hi_kick - lo_kick >= KICK_JUMP && hi_kick >= KICK_RATIO * lo_kick)
            .then_some((kick_before + kick_after) / 2.0);
        let kicked = |x: usize| {
            kick_half.is_none_or(|h| {
                let next = [kicks[x], kicks[(x + 1).min(n - 1)]];
                if rises {
                    next.iter().all(|&k| k >= h)
                } else {
                    next.iter().all(|&k| k < h)
                }
            })
        };
        // Both sides keep their least length.
        let min_left = if i == 1 { MIN_EDGE_BARS } else { min_middle };
        let min_right = if i + 1 == cuts.len() {
            MIN_EDGE_BARS
        } else {
            min_middle
        };
        let reach = SNAP_BARS.max(grid);
        let lo = c.saturating_sub(reach).max(a + min_left);
        let hi = (c + reach).min(b.saturating_sub(min_right));
        // A crossing: a bar on the old side of halfway, then two on the new.
        let crosses = |x: usize| {
            let next = [levels[x][0], levels[(x + 1).min(n - 1)][0]];
            if rises {
                levels[x - 1][0] < half && next.iter().all(|&l| l >= half)
            } else {
                levels[x - 1][0] >= half && next.iter().all(|&l| l < half)
            }
        };
        // Stay on the cut's bar phase: move by whole periods only.
        let phase = c % grid;
        let first_on_phase = lo + (phase + grid - lo % grid) % grid;
        if let Some(x) = (first_on_phase..=hi)
            .step_by(grid)
            .find(|&x| crosses(x) && kicked(x))
        {
            out[i] = x;
        }
    }
    out
}

/// The kind of each section (`cuts` are their first bars; `repeats` says
/// which sections play another again, see [`repeats`]).
fn classify(levels: &[[f32; 3]], cuts: &[usize], repeats: &[Vec<bool>]) -> Vec<PhraseKind> {
    let n = levels.len();
    let mean = |a: usize, b: usize| {
        let mut m = [0f32; 3];
        for l in &levels[a..b] {
            (0..3).for_each(|k| m[k] += l[k] / (b - a) as f32);
        }
        m
    };
    let level = |m: [f32; 3]| (m[0] + m[1] + m[2]) / 3.0;
    let ends: Vec<usize> = cuts.iter().skip(1).copied().chain([n]).collect();
    let means: Vec<[f32; 3]> = cuts.iter().zip(&ends).map(|(&a, &b)| mean(a, b)).collect();
    let top_low = means.iter().map(|m| m[0]).fold(0.0, f32::max);
    let top_level = means.iter().map(|m| level(*m)).fold(0.0, f32::max);
    let drop: Vec<bool> = means
        .iter()
        .map(|m| m[0] >= DROP_SHARE * top_low && level(*m) >= DROP_SHARE * top_level)
        .collect();
    let chorus: Vec<bool> = means
        .iter()
        .map(|m| m[0] >= CHORUS_LOW_SHARE * top_low && level(*m) >= CHORUS_LEVEL_SHARE * top_level)
        .collect();
    let first_drop = drop.iter().position(|&d| d);
    let strong = |s: usize| drop[s] || chorus[s];
    let middle = |s: usize| s > 0 && s + 1 < cuts.len();
    // A section that plays a drop or chorus again, a little quieter (a
    // sparser last chorus, say), is that chorus coming back.
    let chorus_again: Vec<bool> = (0..cuts.len())
        .map(|s| {
            middle(s)
                && level(means[s]) >= 0.5 * top_level
                && (0..cuts.len()).any(|o| o != s && strong(o) && repeats[s][o])
        })
        .collect();
    // Songs: a strong part that comes back. Then a part short of it, with
    // the bass going, that also comes back is a verse, not a break.
    let song = (0..cuts.len())
        .any(|a| strong(a) && (0..cuts.len()).any(|b| b != a && strong(b) && repeats[a][b]));
    let verse: Vec<bool> = (0..cuts.len())
        .map(|s| {
            song && middle(s)
                && !strong(s)
                && means[s][0] >= VERSE_LOW_SHARE * top_low
                && level(means[s]) >= VERSE_LEVEL_SHARE * top_level
                && !rising(levels, cuts[s], ends[s])
                && (0..cuts.len()).any(|o| o != s && middle(o) && !strong(o) && repeats[s][o])
        })
        .collect();
    // The outro is the last section and whatever quieter ones lead into it
    // after the last strong section, drop or chorus: a full groove after
    // the last drop is not yet the outro. A very long trailing outro needs
    // quiet, wind-down sections as evidence; ordinary sections after the
    // last strong part are not all called outro just because they end it.
    let last_strong = (0..cuts.len()).rposition(|s| drop[s] || chorus[s]);
    let strong_next = |s: usize| drop.get(s + 1) == Some(&true) || chorus.get(s + 1) == Some(&true);
    let plain = |s: usize| -> PhraseKind {
        if drop[s] {
            PhraseKind::Drop
        } else if s == 0 {
            PhraseKind::Intro
        } else if chorus[s] || chorus_again[s] {
            PhraseKind::Chorus
        } else if verse[s] && last_strong.is_none_or(|l| s < l) {
            PhraseKind::Verse
        } else if first_drop.is_none_or(|f| s < f)
            || strong_next(s) && rising(levels, cuts[s], ends[s])
        {
            // A lift into the first drop, or one that climbs into the next.
            PhraseKind::Build
        } else {
            PhraseKind::Breakdown
        }
    };
    let mut kinds: Vec<PhraseKind> = (0..cuts.len())
        .map(|s| {
            if drop[s] || s == 0 {
                plain(s)
            } else if s + 1 == cuts.len() {
                // The last section, short of a drop, is the outro even with
                // the groove still running.
                PhraseKind::Outro
            } else if chorus[s] || chorus_again[s] {
                PhraseKind::Chorus
            } else if verse[s] && last_strong.is_none_or(|l| s < l) {
                PhraseKind::Verse
            } else if last_strong.is_some_and(|l| s > l) {
                PhraseKind::Outro
            } else {
                plain(s)
            }
        })
        .collect();
    let mut outro_start = kinds.len();
    while outro_start > 0 && kinds[outro_start - 1] == PhraseKind::Outro {
        outro_start -= 1;
    }
    if outro_start < kinds.len() && n - cuts[outro_start] > LONG_OUTRO_BARS {
        let quiet = |s: usize| {
            means[s][0] < VERSE_LOW_SHARE * top_low
                && level(means[s]) < VERSE_LEVEL_SHARE * top_level
        };
        let mut start = kinds.len();
        while start > outro_start && quiet(start - 1) {
            start -= 1;
        }
        for (s, kind) in kinds.iter_mut().enumerate().take(start).skip(outro_start) {
            *kind = plain(s);
        }
    }
    kinds
}

/// Whether the level climbs through bars `a..b`: its last quarter is
/// clearly louder than its first.
fn rising(levels: &[[f32; 3]], a: usize, b: usize) -> bool {
    let q = ((b - a) / 4).max(1);
    let avg = |r: &[[f32; 3]]| r.iter().map(|l| l[0] + l[1] + l[2]).sum::<f32>() / r.len() as f32;
    avg(&levels[b - q..b]) > avg(&levels[a..a + q]) * 1.25
}

/// The harmony-change curve the fit uses (see `novelty`), one per bar;
/// zeros without chroma. For phrase-bench.
pub fn harmony_novelty(f: &BarFeatures) -> Vec<f32> {
    f.chroma
        .as_deref()
        .map_or_else(|| vec![0.0; f.levels.len()], novelty)
}

/// Each bar as one vector: weighted band levels, kick, then chroma scaled
/// by `chroma_weight` (zeros without chroma).
pub fn feature_vectors(f: &BarFeatures, chroma_weight: f32) -> Vec<Vec<f32>> {
    let w = [1.5f32, 1.0, 0.7];
    (0..f.levels.len())
        .map(|i| {
            let mut v: Vec<f32> = (0..3).map(|k| w[k] * f.levels[i][k]).collect();
            v.push(f.kicks.get(i).copied().unwrap_or(0.0).min(2.0));
            match &f.chroma {
                Some(c) => v.extend(c[i].iter().map(|x| x * chroma_weight)),
                None => v.extend([0.0; 12]),
            }
            v
        })
        .collect()
}

/// Each bar's [`SUBBAR_STEPS`] steps of weighted band levels, then kick
/// and chroma as in [`feature_vectors`].
pub fn subbar_vectors(f: &BarFeatures, chroma_weight: f32) -> Vec<Vec<f32>> {
    let w = [1.5f32, 1.0, 0.7];
    (0..f.levels.len())
        .map(|i| {
            let fallback = [[f.levels[i][0], f.levels[i][1], f.levels[i][2]]; SUBBAR_STEPS];
            let bar = f.steps.get(i).unwrap_or(&fallback);
            let mut v = Vec::with_capacity(SUBBAR_STEPS * 3 + 13);
            for step in bar {
                for (k, weight) in w.iter().enumerate() {
                    v.push(weight * step[k]);
                }
            }
            v.push(f.kicks.get(i).copied().unwrap_or(0.0).min(2.0));
            match &f.chroma {
                Some(c) => v.extend(c[i].iter().map(|x| x * chroma_weight)),
                None => v.extend([0.0; 12]),
            }
            v
        })
        .collect()
}

/// Candidate phrase periods are whole bars, from 4 to 32, with at least
/// three repeats in the track; the smallest strong period wins a near tie
/// among the candidates (4 over 8 over 16).
const PERIOD_SCORE: f32 = 0.35;
const PERIOD_NEAR: f32 = 0.98;
/// Strong changes needed on one place in the period before it counts.
const PERIOD_CHANGES: usize = 3;
/// A change below this share of the strongest one is not a boundary.
const PERIOD_PEAK: f32 = 0.25;

/// One candidate phrase period and how well the boundary events and bar
/// recurrence support it, 0..1.
#[derive(Clone, Copy, Debug)]
pub struct PeriodCandidate {
    pub period: usize,
    pub score: f32,
}

/// The measured phrase period, its confidence and the candidate periods
/// ranked by support. `period` is None when none stands out and the
/// 8/16-bar prior applies.
#[derive(Clone, Debug)]
pub struct PeriodEstimate {
    pub period: Option<usize>,
    pub confidence: f32,
    pub candidates: Vec<PeriodCandidate>,
}

impl PeriodEstimate {
    /// An estimate with no period: the explicit 8/16-bar fallback state.
    pub fn none() -> Self {
        Self {
            period: None,
            confidence: 0.0,
            candidates: Vec::new(),
        }
    }
}

/// Boundary evidence: the harmony, level and kick changes the period and
/// phase are measured on, each scaled by its strongest change and averaged
/// so one measure's units do not dominate; 0..1 per bar.
pub fn boundary_evidence(f: &BarFeatures, harmony: &[f32]) -> Vec<f32> {
    boundary_evidence_weighted(f, harmony, &[])
}

fn boundary_evidence_weighted(
    f: &BarFeatures,
    harmony: &[f32],
    extras: &[(Vec<f32>, f32)],
) -> Vec<f32> {
    let level = level_changes(&f.levels);
    let kick = kick_changes(&f.kicks);
    let mut sig = vec![0.0f32; f.levels.len()];
    let mut total = 0.0f32;
    let mut add = |curve: &[f32], weight: f32| {
        let top = curve.iter().copied().fold(0.0f32, f32::max);
        if top <= 1e-6 || weight <= 0.0 {
            return;
        }
        total += weight;
        for (s, &v) in sig.iter_mut().zip(curve) {
            *s += weight * v / top;
        }
    };
    add(harmony, 1.0);
    add(&level, 1.0);
    add(&kick, 1.0);
    for (curve, weight) in extras {
        add(curve, *weight);
    }
    if total > 0.0 {
        sig.iter_mut().for_each(|s| *s /= total);
    }
    sig
}

fn boundary_for(f: &BarFeatures, harmony: &[f32], params: &Params) -> Vec<f32> {
    let mut extras = Vec::new();
    if params.subbar_weight > 0.0 {
        extras.push((subbar_changes(f), params.subbar_weight));
    }
    if params.recurrence_weight > 0.0 {
        extras.push((recurrence_novelty(f), params.recurrence_weight));
    }
    let mut sig = boundary_evidence_weighted(f, harmony, &extras);
    if params.boundary_gate > 0.0 {
        let confidence = boundary_confidence_from(f, &sig);
        for (value, confidence) in sig.iter_mut().zip(confidence) {
            if confidence < params.boundary_gate {
                *value = 0.0;
            }
        }
    }
    sig
}

/// Per-bar evidence of a change in the 16 sub-bar steps, 0 at bar 0.
pub fn subbar_changes(f: &BarFeatures) -> Vec<f32> {
    let n = f.levels.len();
    let mut out = vec![0.0f32; n];
    let weight_sum: f32 = BAND_WEIGHT.iter().sum();
    for (i, value) in out.iter_mut().enumerate().skip(1) {
        let (Some(before), Some(after)) = (f.steps.get(i - 1), f.steps.get(i)) else {
            continue;
        };
        let d: f32 = before
            .iter()
            .zip(after)
            .map(|(a, b)| {
                (0..3)
                    .map(|k| BAND_WEIGHT[k] * (b[k] - a[k]).powi(2))
                    .sum::<f32>()
            })
            .sum();
        *value = (d / (SUBBAR_STEPS as f32 * weight_sum)).sqrt();
    }
    out
}

fn median_bar_seconds(starts: &[f64]) -> f64 {
    let mut spans: Vec<f64> = starts
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|s| s.is_finite() && *s > 1e-3)
        .collect();
    if spans.is_empty() {
        return 1.0;
    }
    spans.sort_by(f64::total_cmp);
    spans[spans.len() / 2]
}

/// Boundary confidence: at each bar's local maximum of `sig`, how far it
/// rises above the mean evidence in the 12 s either side; 0 elsewhere.
fn boundary_confidence_from(f: &BarFeatures, sig: &[f32]) -> Vec<f32> {
    let n = sig.len();
    let mut out = vec![0.0f32; n];
    if n < 3 {
        return out;
    }
    let bar_s = median_bar_seconds(&f.starts);
    let radius = ((12.0 / bar_s).round() as usize).clamp(1, n - 1);
    for i in 1..n {
        let prev = sig[i - 1];
        let next = sig.get(i + 1).copied().unwrap_or(0.0);
        if sig[i] < prev || sig[i] <= next {
            continue;
        }
        let lo = i.saturating_sub(radius).max(1);
        let hi = (i + radius + 1).min(n);
        let mut sum = 0.0f32;
        let mut count = 0usize;
        for &v in &sig[lo..i] {
            sum += v;
            count += 1;
        }
        for &v in &sig[i + 1..hi] {
            sum += v;
            count += 1;
        }
        if count > 0 {
            out[i] = (sig[i] - sum / count as f32).max(0.0);
        }
    }
    out
}

/// Boundary confidence of the default evidence, per bar (see
/// [`boundary_confidence_from`]); for diagnostics.
pub fn boundary_confidence(f: &BarFeatures) -> Vec<f32> {
    let harmony = harmony_novelty(f);
    let sig = boundary_evidence(f, &harmony);
    boundary_confidence_from(f, &sig)
}

fn log_normalise(vectors: &[Vec<f32>]) -> Vec<Vec<f32>> {
    if vectors.is_empty() || vectors[0].is_empty() {
        return vectors.to_vec();
    }
    let dims = vectors[0].len();
    let min = vectors
        .iter()
        .flat_map(|v| v.iter())
        .copied()
        .fold(f32::INFINITY, f32::min);
    let mut max = vec![0.0f32; dims];
    for v in vectors {
        for (k, &x) in v.iter().enumerate() {
            let shifted = (x - min + 0.1).max(1e-6);
            max[k] = max[k].max(shifted);
        }
    }
    vectors
        .iter()
        .map(|v| {
            v.iter()
                .enumerate()
                .map(|(k, &x)| {
                    let shifted = (x - min + 0.1).max(1e-6);
                    let normalised = (shifted / max[k].max(1e-6)).clamp(1e-6, 1.0);
                    80.0 * normalised.log10()
                })
                .collect()
        })
        .collect()
}

fn gaussian_window(n: usize) -> Vec<f32> {
    if n <= 1 {
        return vec![1.0];
    }
    let window: Vec<f32> = (0..n)
        .map(|i| {
            let x = -1.0 + 2.0 * i as f32 / (n - 1) as f32;
            (-x * x / (2.0 * 0.16)).exp()
        })
        .collect();
    let sum: f32 = window.iter().sum();
    window.into_iter().map(|v| v / sum).collect()
}

fn vector_dist2(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

/// Serrà et al.'s structural features novelty on bar vectors: a recurrence
/// plot from mutual nearest neighbours, its circular time-lag matrix
/// smoothed on both axes, and the distance between adjacent columns,
/// normalised to 0..1. The result is indexed by bar (0 at bar 0).
pub fn structural_novelty(vectors: &[Vec<f32>], bar_seconds: f64) -> Vec<f32> {
    let n = vectors.len();
    let mut out = vec![0.0f32; n];
    if n < 8 || vectors[0].is_empty() {
        return out;
    }
    let x = log_normalise(vectors);
    let bar_s = bar_seconds.max(0.05);
    let m = ((2.5 / bar_s).round() as usize + 1).max(2).min(n - 2);
    if m < 2 || x.len() < m + 2 {
        return out;
    }
    let emb: Vec<Vec<f32>> = (0..=n - m)
        .map(|i| x[i..i + m].iter().flat_map(|v| v.iter().copied()).collect())
        .collect();
    let en = emb.len();
    let knn = ((0.03 * en as f64).round() as usize)
        .max(1)
        .min(en.saturating_sub(1));
    let near: Vec<Vec<usize>> = (0..en)
        .map(|i| {
            let mut dists: Vec<(f32, usize)> = (0..en)
                .filter(|&j| j.abs_diff(i) > 1)
                .map(|j| (vector_dist2(&emb[i], &emb[j]), j))
                .collect();
            dists.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            dists.into_iter().take(knn).map(|(_, j)| j).collect()
        })
        .collect();
    let mut rec = vec![vec![0f32; en]; en];
    for (i, neighbours) in near.iter().enumerate() {
        for &j in neighbours {
            if near[j].contains(&i) {
                rec[i][j] = 1.0;
            }
        }
    }
    // Circular time-lag transforms: L[i][j] = R[(i + j) % en][j].
    let mut lag = vec![vec![0f32; en]; en];
    for j in 0..en {
        for i in 0..en {
            lag[i][j] = rec[(i + j) % en][j];
        }
    }
    let lag_kernel = gaussian_window((0.3 / bar_s).round().max(1.0) as usize);
    let time_kernel = gaussian_window((32.0 / bar_s).round().max(1.0) as usize);
    let lag_radius = (lag_kernel.len() - 1) as isize / 2;
    let time_radius = (time_kernel.len() - 1) as isize / 2;
    let mut smoothed = vec![vec![0f32; en]; en];
    for (i, row) in smoothed.iter_mut().enumerate() {
        for (j, slot) in row.iter_mut().enumerate() {
            let mut sum = 0.0f32;
            for (o, &weight) in lag_kernel.iter().enumerate() {
                let index = (i as isize + o as isize - lag_radius).rem_euclid(en as isize) as usize;
                sum += weight * lag[index][j];
            }
            *slot = sum;
        }
    }
    let mut sf = vec![vec![0f32; en]; en];
    for (i, row) in sf.iter_mut().enumerate() {
        for (j, slot) in row.iter_mut().enumerate() {
            let mut sum = 0.0f32;
            for (o, &weight) in time_kernel.iter().enumerate() {
                let index = j as isize + o as isize - time_radius;
                if index >= 0 && (index as usize) < en {
                    sum += weight * smoothed[i][index as usize];
                }
            }
            *slot = sum;
        }
    }
    let mut novelty: Vec<f32> = (0..en - 1)
        .map(|c| {
            (0..en)
                .map(|i| {
                    let d = sf[i][c + 1] - sf[i][c];
                    d * d
                })
                .sum::<f32>()
                .sqrt()
        })
        .collect();
    let min = novelty.iter().copied().fold(f32::INFINITY, f32::min);
    let max = novelty.iter().copied().fold(0.0f32, f32::max);
    let span = max - min;
    if span > 1e-9 {
        for v in &mut novelty {
            *v = (*v - min) / span;
        }
    } else {
        novelty.fill(0.0);
    }
    let shift = (m - 1) / 2 + 1;
    for (i, &value) in novelty.iter().enumerate() {
        let bar = i + shift;
        if bar < n {
            out[bar] = out[bar].max(value);
        }
    }
    out
}

/// Recurrence/lag novelty of the bar features, for phrase-bench and the
/// detector's optional recurrence evidence.
pub fn recurrence_novelty(f: &BarFeatures) -> Vec<f32> {
    let bar_s = median_bar_seconds(&f.starts);
    structural_novelty(&feature_vectors(f, 0.6), bar_s)
}

/// The combined change curve the period is measured on.
fn period_signal(f: &BarFeatures) -> Vec<f32> {
    let harmony = harmony_novelty(f);
    boundary_evidence(f, &harmony)
}

/// The track's boundary events in bars: each run of adjacent bars at or
/// above `threshold`, placed at its weighted centre, so smeared peaks
/// around one boundary become one event and separate changes stay apart.
fn boundary_events(sig: &[f32], threshold: f32) -> Vec<usize> {
    let mut events = Vec::new();
    let mut i = 0;
    while i < sig.len() {
        if sig[i] < threshold {
            i += 1;
            continue;
        }
        let (mut weight, mut pos) = (0.0f32, 0.0f32);
        while i < sig.len() && sig[i] >= threshold {
            weight += sig[i];
            pos += sig[i] * i as f32;
            i += 1;
        }
        if weight > 0.0 {
            events.push((pos / weight).round() as usize);
        }
    }
    events
}

/// The track's phrase period in bars, measured from cleaned boundary events
/// and how well its changes recur every whole number of bars on one phase;
/// includes the confidence and candidate periods for diagnostics.
pub fn period_estimate(f: &BarFeatures) -> PeriodEstimate {
    let sig = period_signal(f);
    let n = sig.len();
    let top = sig.iter().copied().fold(0.0f32, f32::max);
    if top <= 1e-6 {
        return PeriodEstimate::none();
    }
    let events = boundary_events(&sig, PERIOD_PEAK * top);
    if events.len() < PERIOD_CHANGES {
        return PeriodEstimate::none();
    }
    let mean = sig.iter().sum::<f32>() / n as f32;
    let centred: Vec<f32> = sig.iter().map(|v| v - mean).collect();
    let max = MAX_BARS.min(n / 3);
    let mut candidates: Vec<PeriodCandidate> = Vec::new();
    for p in MIN_EDGE_BARS..=max {
        let mut on_phase = vec![0usize; p];
        for &bar in &events {
            on_phase[bar % p] += 1;
        }
        let on_one = on_phase.iter().copied().max().unwrap_or(0);
        if on_one < PERIOD_CHANGES || on_one * 2 < events.len() {
            continue;
        }
        let (mut dot, mut ea, mut eb) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..n - p {
            let (a, b) = (centred[i], centred[i + p]);
            dot += a * b;
            ea += a * a;
            eb += b * b;
        }
        let score = (dot / (ea * eb).sqrt().max(1e-9)).clamp(0.0, 1.0);
        if score >= PERIOD_SCORE {
            candidates.push(PeriodCandidate { period: p, score });
        }
    }
    candidates.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.period.cmp(&b.period)));
    if candidates.is_empty() {
        return PeriodEstimate::none();
    }
    let best = candidates[0].score;
    let chosen = candidates
        .iter()
        .copied()
        .filter(|c| c.score >= best * PERIOD_NEAR)
        .min_by_key(|c| c.period)
        .unwrap_or(candidates[0]);
    PeriodEstimate {
        period: Some(chosen.period),
        confidence: chosen.score,
        candidates,
    }
}

/// The track's phrase period in bars; None when no period stands out and
/// the 8/16-bar prior applies.
pub fn phrase_period(f: &BarFeatures) -> Option<usize> {
    period_estimate(f).period
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis;
    use crate::synth;
    use crate::track::{Source, Track};
    use std::sync::Arc;

    /// A synthetic track, analysed: its sections (intro, build, drop,
    /// breakdown, drop, outro) are each an eighth of it.
    fn analysed(bpm: f64, bars: usize, seed: u64) -> (Track, f64) {
        let bar = 240.0 / bpm;
        let duration = bars as f64 * bar;
        let audio = synth::render_with(bpm, 0.0, duration, seed);
        let a = analysis::analyse(&audio, Some(bpm));
        let mut t = Track {
            id: 0,
            artist: String::new(),
            title: String::new(),
            album: String::new(),
            genre: String::new(),
            rating: 0,
            bpm: 0.0,
            key: String::new(),
            duration,
            first_beat: 0.0,
            grid: Default::default(),
            source: Source::Synth { seed },
            waveform: Arc::new(a.waveform),
            audio: None,
            cover: None,
            info: Default::default(),
        };
        t.bpm = a.bpm;
        t.first_beat = a.first_beat;
        t.set_grid(a.grid);
        (t, bar)
    }

    fn features(levels: Vec<[f32; 3]>, kicks: Vec<f32>) -> BarFeatures {
        let steps = levels.iter().map(|level| [*level; SUBBAR_STEPS]).collect();
        BarFeatures {
            starts: (0..levels.len()).map(|i| i as f64).collect(),
            levels,
            kicks,
            chroma: None,
            steps,
        }
    }

    fn cut_bars(phrases: &[Phrase]) -> Vec<usize> {
        phrases.iter().map(|p| p.start.round() as usize).collect()
    }

    fn estimate_phase_for(f: &BarFeatures, period: usize) -> usize {
        let harmony = f
            .chroma
            .as_deref()
            .map_or_else(|| vec![0.0; f.levels.len()], novelty);
        super::estimate_phase(&f.levels, &f.kicks, &harmony, period)
    }

    fn estimate_phase(f: &BarFeatures) -> usize {
        estimate_phase_for(f, 4)
    }

    #[test]
    fn phrases_are_kept_as_markers_beside_imported_ones() {
        let (mut t, _) = analysed(124.0, 128, 3);
        assert!(waveform_ready(&t));
        let p = detect(&t);
        let markers = to_markers(&p, t.duration);
        assert_eq!(markers.last().unwrap().end, Some(t.duration));
        let section = Marker {
            kind: MarkerKind::Section,
            seconds: 10.0,
            end: None,
            name: "Break 1".into(),
            color: None,
            detected: false,
        };
        t.info.markers = with_phrases(std::slice::from_ref(&section), markers.clone());
        // Kept without their energy, which is found again on load.
        let unknown = |p: &[Phrase]| -> Vec<Phrase> {
            p.iter().map(|p| Phrase { energy: 0, ..*p }).collect()
        };
        assert_eq!(stored(&t), unknown(&p));
        assert!(!imported(&t));
        // Found again: the old ones go, the section stays.
        t.info.markers = with_phrases(&t.info.markers, markers[..1].to_vec());
        assert_eq!(stored(&t), unknown(&p[..1]));
        assert!(t.info.markers.contains(&section));
        // Phrases from an import.
        t.info.markers.push(Marker {
            kind: MarkerKind::Phrase,
            detected: false,
            ..section
        });
        assert!(imported(&t));
        assert!(with_phrases(&t.info.markers, markers.clone())
            .iter()
            .any(|m| m.kind == MarkerKind::Phrase && !m.detected));
        // Not ready while the waveform is still being made.
        t.duration *= 2.0;
        assert!(!waveform_ready(&t));
    }

    #[test]
    fn finds_the_sections_of_a_track() {
        let (t, bar) = analysed(124.0, 128, 3);
        let p = detect(&t);
        let kinds: Vec<_> = p.iter().map(|p| p.kind).collect();
        assert_eq!(kinds.first(), Some(&PhraseKind::Intro), "{p:?}");
        assert_eq!(kinds.last(), Some(&PhraseKind::Outro), "{p:?}");
        assert!(kinds.contains(&PhraseKind::Breakdown), "{p:?}");
        assert_eq!(
            kinds.iter().filter(|k| **k == PhraseKind::Drop).count(),
            2,
            "{p:?}"
        );
        // The breakdown starts where the synth's does (bar 64), give or take a bar.
        let breakdown = p.iter().find(|p| p.kind == PhraseKind::Breakdown).unwrap();
        assert!((breakdown.start / bar - 64.0).abs() <= 1.0, "{p:?}");
    }

    #[test]
    fn no_short_phrases() {
        let check = |seed| {
            let (t, bar) = analysed(128.0, 96, seed);
            let p = detect(&t);
            assert!(p.len() <= 8, "{p:?}");
            let ends = p.iter().skip(1).map(|p| p.start).chain([t.duration]);
            for (ph, end) in p.iter().zip(ends) {
                assert!(end - ph.start >= 4.0 * bar - 0.05, "{p:?}");
            }
        };
        // Four long tracks to analyse: side by side, a failing one fails
        // the test.
        std::thread::scope(|scope| {
            for seed in 0..4 {
                scope.spawn(move || check(seed));
            }
        });
    }

    #[test]
    fn nothing_without_a_tempo_or_for_short_tracks() {
        let (mut t, _) = analysed(124.0, 64, 1);
        assert!(!detect(&t).is_empty());
        t.bpm = 0.0;
        t.grid = Default::default();
        assert!(detect(&t).is_empty());
        let (short, _) = analysed(124.0, 12, 1);
        assert!(detect(&short).is_empty());
    }

    #[test]
    fn segments_prefer_long_whole_phrases() {
        // 16 quiet bars, 32 loud, 3 bars of a blip, 13 loud, 16 quiet.
        let mut levels = vec![[0.2, 0.3, 0.3]; 16];
        levels.extend(vec![[1.0, 1.0, 1.0]; 32]);
        levels.extend(vec![[0.4, 0.8, 1.0]; 3]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 13]);
        levels.extend(vec![[0.2, 0.3, 0.3]; 16]);
        let cuts = segment(
            &levels,
            &vec![0.0; levels.len()],
            0,
            None,
            &Params::default(),
        );
        assert!(cuts.contains(&16) && cuts.contains(&64), "{cuts:?}");
        let ends = cuts.iter().skip(1).copied().chain([levels.len()]);
        assert!(
            cuts.iter().zip(ends).all(|(a, b)| b - a >= MIN_BARS),
            "the blip is not its own phrase: {cuts:?}"
        );
    }

    #[test]
    fn cuts_follow_section_boundaries_with_whole_period_preference() {
        // 8- and 16-bar sections: cut exactly on 8s and 16s.
        let mut levels = vec![[0.2, 0.3, 0.3]; 8];
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.1, 0.6, 0.6]; 8]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.2, 0.3, 0.3]; 8]);
        for snap in [true, false] {
            let f = features(levels.clone(), vec![0.0; levels.len()]);
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    ..Params::default()
                },
            );
            assert_eq!(cut_bars(&p), [0, 8, 24, 32, 48], "snap {snap}");
        }
        // A 6-bar first section with one clear change at bar 7, seen by
        // levels, kicks and harmony alike, cuts at that strong boundary
        // even though it is off the fallback 4-bar grid.
        let mut levels = vec![[0.2, 0.3, 0.3]; 6];
        levels.extend(vec![[1.0, 1.0, 1.0]; 42]);
        let kicks: Vec<f32> = vec![0.0; 6].into_iter().chain(vec![1.0; 42]).collect();
        let mut chroma = vec![chord(&[0, 4, 7]); 6];
        chroma.extend(vec![chord(&[2, 5, 9]); 42]);
        for snap in [true, false] {
            let mut f = features(levels.clone(), kicks.clone());
            f.chroma = Some(chroma.clone());
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    ..Params::default()
                },
            );
            assert_eq!(cut_bars(&p), [0, 6], "snap {snap}");
        }
    }

    #[test]
    fn a_bass_entry_two_bars_early_does_not_move_the_cut() {
        // The bass comes in at bar 14; the fit's cut is at 16, and the
        // snap only moves by whole periods, so it stays at 16.
        let mut levels = vec![[0.05, 0.4, 0.4]; 14];
        levels.extend(vec![[0.6, 0.45, 0.45]; 2]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 32]);
        levels.extend(vec![[0.1, 0.6, 0.6]; 16]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        let kicks: Vec<f32> = levels.iter().map(|l| l[0]).collect();
        let f = features(levels.clone(), kicks.clone());
        assert_eq!(phrase_period(&f), Some(16));
        for snap in [true, false] {
            let f = features(levels.clone(), kicks.clone());
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    ..Params::default()
                },
            );
            assert_eq!(cut_bars(&p), [0, 16, 48, 64], "snap {snap}");
        }
    }

    #[test]
    fn cuts_follow_the_phase_of_the_music() {
        // A 6-bar first section, then 16, 8, 16 and 8: every change is on
        // phase 2, so the cuts fall there, not on bar 1's phase.
        let mut levels = vec![[0.2, 0.3, 0.3]; 6];
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.1, 0.6, 0.6]; 8]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.2, 0.3, 0.3]; 8]);
        for snap in [true, false] {
            let f = features(levels.clone(), vec![0.0; levels.len()]);
            assert_eq!(estimate_phase(&f), 2);
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    ..Params::default()
                },
            );
            assert_eq!(cut_bars(&p), [0, 6, 22, 30, 46], "snap {snap}");
        }
    }

    #[test]
    fn phase_override_skips_the_estimate() {
        let mut levels = vec![[0.2, 0.3, 0.3]; 6];
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.1, 0.6, 0.6]; 8]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.2, 0.3, 0.3]; 8]);
        let f = features(levels, vec![0.0; 54]);
        assert_eq!(estimate_phase(&f), 2);
        for phase in [0, 1, 2, 3] {
            let p = detect_bars(
                &f,
                &Params {
                    phase: Some(phase),
                    snap: false,
                    ..Params::default()
                },
            );
            let cuts = cut_bars(&p);
            assert!(cuts.iter().skip(1).all(|b| b % 4 == phase), "{cuts:?}");
        }
    }

    #[test]
    fn phase_estimate_uses_each_change_measure() {
        // Harmony alone: chords change at 9, 25 and 33, all phase 1.
        let a = chord(&[9, 0, 4]);
        let b = chord(&[2, 6, 9]);
        let c = chord(&[0, 4, 7]);
        let mut chroma = vec![a; 9];
        chroma.extend(vec![b; 16]);
        chroma.extend(vec![c; 8]);
        chroma.extend(vec![a; 15]);
        let mut f = features(vec![[0.8, 0.8, 0.8]; 48], vec![0.0; 48]);
        f.chroma = Some(chroma);
        assert_eq!(estimate_phase(&f), 1);
        // Kick alone, with no chroma and flat levels: changes at 7, 23, 31.
        let mut kicks = vec![0.0; 7];
        kicks.extend(vec![1.0; 16]);
        kicks.extend(vec![0.0; 8]);
        kicks.extend(vec![1.0; 17]);
        let f = features(vec![[0.8, 0.8, 0.8]; 48], kicks);
        assert_eq!(estimate_phase(&f), 3);
        // No changes anywhere: bar 1's phase.
        let f = features(vec![[0.8, 0.8, 0.8]; 48], vec![0.0; 48]);
        assert_eq!(estimate_phase(&f), 0);
    }

    #[test]
    fn no_periodicity_still_produces_cuts() {
        // Changes at 18, 31, 40 and 53, one on each phase: no phase has
        // enough support, so the estimate falls back to bar 1 and the fit
        // still cuts the track.
        let mut levels = vec![[0.2, 0.3, 0.3]; 18];
        levels.extend(vec![[1.0, 1.0, 1.0]; 13]);
        levels.extend(vec![[0.1, 0.6, 0.6]; 9]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 13]);
        levels.extend(vec![[0.2, 0.3, 0.3]; 11]);
        let f = features(levels, vec![0.0; 64]);
        assert_eq!(estimate_phase(&f), 0);
        assert_eq!(phrase_period(&f), None, "irregular changes have no period");
        let est = period_estimate(&f);
        assert_eq!((est.period, est.confidence), (None, 0.0), "{est:?}");
        assert!(est.candidates.is_empty(), "{est:?}");
        let p = detect_bars(&f, &Params::default());
        let cuts = cut_bars(&p);
        assert_eq!(cuts, [0, 18, 31, 40, 53], "{p:?}");
    }

    #[test]
    fn measured_period_cuts_twelve_bar_sections() {
        let mut levels = vec![[0.2, 0.3, 0.3]; 12];
        levels.extend(vec![[1.0, 1.0, 1.0]; 12]);
        levels.extend(vec![[0.2, 0.3, 0.3]; 12]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 12]);
        let kicks: Vec<f32> = levels.iter().map(|l| l[0]).collect();
        let f = features(levels, kicks);
        assert_eq!(phrase_period(&f), Some(12));
        let p = detect_bars(
            &f,
            &Params {
                snap: false,
                ..Params::default()
            },
        );
        assert_eq!(cut_bars(&p), [0, 12, 24, 36], "{p:?}");
    }

    /// Alternating quiet and loud sections of the given bar lengths, with
    /// deterministic live-level jitter, and the expected section starts.
    fn live_sections(lengths: &[usize], jitter: f32) -> (BarFeatures, Vec<usize>) {
        let mut levels = Vec::new();
        let mut kicks = Vec::new();
        let mut cuts = vec![0usize];
        for (s, &len) in lengths.iter().enumerate() {
            let base = if s % 2 == 0 {
                [0.2, 0.3, 0.3]
            } else {
                [1.0, 1.0, 1.0]
            };
            for _ in 0..len {
                let i = levels.len();
                let t = i as f32 * 0.7 + s as f32 * 0.31;
                let level = [
                    (base[0] + jitter * t.sin()).clamp(0.0, 1.0),
                    (base[1] + jitter * (t + 1.1).sin()).clamp(0.0, 1.0),
                    (base[2] + jitter * (t + 2.3).sin()).clamp(0.0, 1.0),
                ];
                levels.push(level);
                kicks.push(level[0]);
            }
            cuts.push(levels.len());
        }
        cuts.pop();
        (features(levels, kicks), cuts)
    }

    #[test]
    fn noisy_sections_cut_on_their_real_boundaries() {
        for len in [4usize, 8, 12, 16] {
            let (f, expected) = live_sections(&[len; 6], 0.05);
            assert_eq!(phrase_period(&f), Some(len), "len {len}");
            for snap in [true, false] {
                let p = detect_bars(
                    &f,
                    &Params {
                        snap,
                        ..Params::default()
                    },
                );
                assert_eq!(cut_bars(&p), expected, "len {len} snap {snap}");
            }
        }
    }

    #[test]
    fn one_bar_off_phase_boundary_is_kept_with_live_levels() {
        let (f, expected) = live_sections(&[16, 16, 16, 15, 17, 16, 16, 16], 0.05);
        assert_eq!(expected, [0, 16, 32, 48, 63, 80, 96, 112]);
        let est = period_estimate(&f);
        assert_eq!(est.period, Some(16), "{est:?}");
        for snap in [true, false] {
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    ..Params::default()
                },
            );
            assert_eq!(cut_bars(&p), expected, "snap {snap}");
        }
    }

    #[test]
    fn strong_four_bar_middle_section_is_kept() {
        // 8-bar sections around one strong 4-bar break, then a 12-bar
        // section back on the 8-bar grid.
        let (f, expected) = live_sections(&[8, 8, 4, 12, 8, 8, 8, 8], 0.04);
        assert_eq!(expected, [0, 8, 16, 20, 32, 40, 48, 56]);
        let est = period_estimate(&f);
        assert_eq!(est.period, Some(8), "{est:?}");
        for snap in [true, false] {
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    ..Params::default()
                },
            );
            assert_eq!(cut_bars(&p), expected, "snap {snap}");
        }
    }

    #[test]
    fn four_bar_middle_section_is_kept_without_a_measured_period() {
        let (f, expected) = live_sections(&[13, 17, 4, 21], 0.04);
        assert_eq!(expected, [0, 13, 30, 34]);
        assert_eq!(phrase_period(&f), None);
        for snap in [true, false] {
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    ..Params::default()
                },
            );
            assert_eq!(cut_bars(&p), expected, "snap {snap}");
        }
    }

    #[test]
    fn a_mild_change_inside_a_section_does_not_cut() {
        let mut levels = vec![[0.2, 0.3, 0.3]; 16];
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.2, 0.3, 0.3]; 16]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        // A live swell inside one loud section, well short of a new section.
        levels[20..24].fill([0.82, 0.84, 0.84]);
        let f = features(levels, vec![0.0; 64]);
        assert_eq!(phrase_period(&f), Some(16));
        for snap in [true, false] {
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    ..Params::default()
                },
            );
            assert_eq!(cut_bars(&p), [0, 16, 32, 48], "snap {snap}");
        }
    }

    #[test]
    fn boundary_events_merge_smeared_peaks() {
        let mut sig = vec![0.0f32; 32];
        for bar in [10, 11, 12, 22, 23] {
            sig[bar] = 1.0;
        }
        assert_eq!(boundary_events(&sig, 0.5), [11, 23]);
        let mut separate = vec![0.0f32; 32];
        for bar in [4, 8, 12, 14, 16] {
            separate[bar] = 1.0;
        }
        assert_eq!(boundary_events(&separate, 0.5), [4, 8, 12, 14, 16]);
    }

    #[test]
    fn smeared_adjacent_novelty_peaks_measure_twelve_bars() {
        let a = chord(&[9, 0, 4]);
        let b = chord(&[2, 6, 9]);
        let mut chroma = Vec::new();
        for section in 0..4 {
            let c = if section % 2 == 0 { a } else { b };
            chroma.extend(vec![c; 12]);
        }
        let mut f = features(vec![[0.8, 0.8, 0.8]; 48], vec![0.0; 48]);
        f.chroma = Some(chroma);
        let nov = harmony_novelty(&f);
        let top = nov.iter().copied().fold(0.0f32, f32::max);
        assert!(
            (11..=13).all(|i| nov[i] >= PERIOD_PEAK * top),
            "the novelty peaks smear across adjacent bars: {nov:?}"
        );
        let est = period_estimate(&f);
        assert_eq!(est.period, Some(12), "{est:?}");
        assert!(est.confidence > 0.5, "{est:?}");
        assert_eq!(est.candidates.first().map(|c| c.period), Some(12));
        assert!(est
            .candidates
            .iter()
            .all(|c| (0.0..=1.0).contains(&c.score)));
    }

    #[test]
    fn sixteen_bar_sections_keep_their_period_and_cuts() {
        let mut levels = Vec::new();
        for k in 0..4 {
            let lv = if k % 2 == 0 {
                [0.2, 0.3, 0.3]
            } else {
                [1.0, 1.0, 1.0]
            };
            levels.extend(vec![lv; 16]);
        }
        let f = features(levels, vec![0.0; 64]);
        assert_eq!(phrase_period(&f), Some(16));
        let p = detect_bars(
            &f,
            &Params {
                snap: false,
                ..Params::default()
            },
        );
        assert_eq!(cut_bars(&p), [0, 16, 32, 48], "{p:?}");
    }

    #[test]
    fn eight_bar_sections_keep_their_period_and_cuts() {
        let mut levels = Vec::new();
        for k in 0..7 {
            let lv = if k % 2 == 0 {
                [0.2, 0.3, 0.3]
            } else {
                [1.0, 1.0, 1.0]
            };
            levels.extend(vec![lv; 8]);
        }
        let f = features(levels, vec![0.0; 56]);
        assert_eq!(phrase_period(&f), Some(8));
        for snap in [true, false] {
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    ..Params::default()
                },
            );
            assert_eq!(cut_bars(&p), [0, 8, 16, 24, 32, 40, 48], "snap {snap}");
        }
    }

    #[test]
    fn four_bar_sections_keep_their_period_and_cuts() {
        let mut levels = Vec::new();
        for k in 0..7 {
            let lv = if k % 2 == 0 {
                [0.2, 0.3, 0.3]
            } else {
                [1.0, 1.0, 1.0]
            };
            levels.extend(vec![lv; 4]);
        }
        let f = features(levels, vec![0.0; 28]);
        assert_eq!(phrase_period(&f), Some(4));
        for snap in [true, false] {
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    ..Params::default()
                },
            );
            assert_eq!(cut_bars(&p), [0, 4, 8, 12, 16, 20, 24], "snap {snap}");
        }
    }

    #[test]
    fn phase_is_measured_modulo_the_phrase_period() {
        // 6 quiet bars, then 16 loud, 8 quiet, 16 loud and 8 quiet: every
        // change is on bar 6 modulo 8, so cuts stay on that 8-bar phase.
        let mut levels = vec![[0.2, 0.3, 0.3]; 6];
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.1, 0.6, 0.6]; 8]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.2, 0.3, 0.3]; 8]);
        let f = features(levels, vec![0.0; 54]);
        let harmony = harmony_novelty(&f);
        assert_eq!(super::estimate_phase(&f.levels, &f.kicks, &harmony, 8), 6);
        for snap in [true, false] {
            let p = detect_bars(
                &f,
                &Params {
                    snap,
                    phase: None,
                    period: Some(8),
                    ..Params::default()
                },
            );
            let cuts = cut_bars(&p);
            assert_eq!(cuts, [0, 6, 22, 30, 46], "snap {snap}");
            assert!(cuts.iter().skip(1).all(|b| b % 8 == 6), "{cuts:?}");
        }
    }

    #[test]
    fn phrase_grid_exposes_measured_period_or_fallback_and_pinned_phase() {
        let mut levels = Vec::new();
        for k in 0..7 {
            let lv = if k % 2 == 0 {
                [0.2, 0.3, 0.3]
            } else {
                [1.0, 1.0, 1.0]
            };
            levels.extend(vec![lv; 8]);
        }
        let f = features(levels, vec![0.0; 56]);
        assert_eq!(phrase_period(&f), Some(8));
        assert_eq!(phrase_grid(&f, &Params::default()), (8, 0));
        assert_eq!(
            phrase_grid(
                &f,
                &Params {
                    phase: Some(10),
                    ..Params::default()
                }
            ),
            (8, 2)
        );
        let quiet = features(vec![[0.8, 0.8, 0.8]; 48], vec![0.0; 48]);
        assert_eq!(phrase_period(&quiet), None);
        assert_eq!(phrase_grid(&quiet, &Params::default()), (FALLBACK_GRID, 0));
    }

    #[test]
    fn seven_beat_bars_measure_and_cut_on_their_bars() {
        let (mut t, _) = analysed(124.0, 64, 3);
        t.set_grid(t.beat_grid().with_beats_per_bar(7.0));
        assert_eq!(t.beats_per_bar(), 7.0);
        let f = bar_features(&t).expect("seven-beat bars");
        assert!(f.starts.len() >= MIN_TRACK_BARS);
        for w in f.starts.windows(2) {
            let beats = t.beat_at(w[1]) - t.beat_at(w[0]);
            assert!((beats - 7.0).abs() < 1e-3, "{beats} beats a bar");
        }
        let p = detect_bars(&f, &Params::default());
        for phrase in p.iter().skip(1) {
            let bar = t.beat_at(phrase.start) / 7.0;
            assert!((bar - bar.round()).abs() < 1e-3, "bar {bar}");
        }
    }

    #[test]
    fn odd_meter_fixtures_build_bars_and_cut_on_their_bars() {
        use crate::beats::BeatGrid;
        use crate::fixtures;
        for fixture in fixtures::all() {
            let a = analysis::analyse(&fixture.audio, Some(fixture.bpm));
            let mut t = Track {
                id: 0,
                artist: String::new(),
                title: String::new(),
                album: String::new(),
                genre: String::new(),
                rating: 0,
                bpm: fixture.bpm,
                key: String::new(),
                duration: fixture.audio.duration(),
                first_beat: 0.0,
                grid: Default::default(),
                source: Source::Synth {
                    seed: fixture.meter as u64,
                },
                waveform: Arc::new(a.waveform),
                audio: None,
                cover: None,
                info: Default::default(),
            };
            t.set_grid(
                BeatGrid::constant(fixture.bpm, 0.0).with_beats_per_bar(fixture.meter as f64),
            );
            let f = bar_features(&t).expect("fixture bars");
            assert_eq!(t.beats_per_bar(), fixture.meter as f64);
            for w in f.starts.windows(2) {
                let beats = t.beat_at(w[1]) - t.beat_at(w[0]);
                assert!(
                    (beats - fixture.meter as f64).abs() < 1e-3,
                    "{}: {beats} beats a bar",
                    fixture.name
                );
            }
            let phrases = detect_bars(&f, &Params::default());
            assert!(phrases.len() >= 2, "{}: {phrases:?}", fixture.name);
            for phrase in phrases.iter().skip(1) {
                let bar = t.beat_at(phrase.start) / fixture.meter as f64;
                assert!(
                    (bar - bar.round()).abs() < 1e-3,
                    "{}: cut at bar {bar}",
                    fixture.name
                );
            }
        }
    }

    #[test]
    fn odd_meter_fixtures_cut_on_their_measured_section_phrases() {
        use crate::beats::BeatGrid;
        use crate::fixtures;
        for (meter, section) in [(5, 8), (7, 8), (5, 4), (7, 4)] {
            let fixture = fixtures::odd_meter_sections(meter, 120.0, fixtures::BARS, section);
            let a = analysis::analyse(&fixture.audio, Some(fixture.bpm));
            let mut t = Track {
                id: 0,
                artist: String::new(),
                title: String::new(),
                album: String::new(),
                genre: String::new(),
                rating: 0,
                bpm: fixture.bpm,
                key: String::new(),
                duration: fixture.audio.duration(),
                first_beat: 0.0,
                grid: Default::default(),
                source: Source::Synth { seed: 1 },
                waveform: Arc::new(a.waveform),
                audio: None,
                cover: None,
                info: Default::default(),
            };
            t.set_grid(BeatGrid::constant(fixture.bpm, 0.0).with_beats_per_bar(meter as f64));
            let f = bar_features(&t).expect("fixture bars");
            let period = phrase_period(&f);
            let p = detect_bars(&f, &Params::default());
            let cuts: Vec<usize> = p
                .iter()
                .map(|ph| (t.beat_at(ph.start) / meter as f64).round() as usize)
                .collect();
            let expected: Vec<usize> = (0..fixture.bars).step_by(section).collect();
            assert_eq!(
                period,
                Some(section),
                "meter {meter} section {section}: cuts {cuts:?}"
            );
            assert_eq!(cuts, expected, "meter {meter} section {section}");
        }
    }

    #[test]
    fn snapping_moves_off_grid_cuts_by_whole_periods() {
        // A fit whose cut sits at bar 14 (phase 2 of 4) and a bass entry at
        // bar 10: snapping moves the cut to 10, not to an off-phase bar.
        let mut levels = vec![[0.1, 0.4, 0.4]; 10];
        levels.extend(vec![[1.0, 1.0, 1.0]; 22]);
        let cuts = refine(
            &levels,
            &vec![0.0; levels.len()],
            &[0, 14, 24],
            Some(4),
            true,
        );
        assert_eq!(cuts, [0, 10, 24]);
    }

    #[test]
    fn snapping_moves_by_a_measured_period_longer_than_four() {
        // The bass enters at bar 8 and the fit's cut is at 16: snapping
        // moves it one whole 8-bar period early.
        let mut levels = vec![[0.1, 0.4, 0.4]; 8];
        levels.extend(vec![[1.0, 1.0, 1.0]; 32]);
        let cuts = refine(
            &levels,
            &vec![0.0; levels.len()],
            &[0, 16, 40],
            Some(8),
            true,
        );
        assert_eq!(cuts, [0, 8, 40]);
    }

    #[test]
    fn a_long_outro_needs_wind_down_evidence() {
        // Five ordinary 16-bar sections after the drop make an 80-bar tail:
        // without a quiet wind-down they are not called an outro.
        let mut levels = vec![[0.3, 0.4, 0.4]; 16];
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.5, 0.65, 0.65]; 80]);
        let cuts = [0, 16, 32, 48, 64, 80, 96];
        use PhraseKind::*;
        assert_eq!(
            classify(&levels, &cuts, &none(cuts.len())),
            [Intro, Drop, Breakdown, Breakdown, Breakdown, Breakdown, Breakdown]
        );
        // The same length of quiet wind-down is kept as a long outro.
        let mut levels = vec![[0.3, 0.4, 0.4]; 16];
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.15, 0.2, 0.2]; 80]);
        assert_eq!(
            classify(&levels, &cuts, &none(cuts.len())),
            [Intro, Drop, Outro, Outro, Outro, Outro, Outro]
        );
    }

    #[test]
    fn generated_features_stay_on_bar_lines_with_soft_phase() {
        let mut seed = 0x1234_5678u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        let mut seen = 0;
        for _ in 0..100 {
            let n = 16 + (next() * 185.0) as usize;
            let mut levels = Vec::with_capacity(n);
            let mut kicks = Vec::with_capacity(n);
            let mut level = [next(), next(), next()];
            for _ in 0..n {
                if next() < 0.15 {
                    level = [next(), next(), next()];
                }
                levels.push(level);
                kicks.push(next());
            }
            let f = features(levels, kicks);
            let boundary = boundary_evidence(&f, &harmony_novelty(&f));
            let period = phrase_period(&f);
            let grid = period.unwrap_or(FALLBACK_GRID);
            let estimated = estimate_phase_for(&f, grid);
            for snap in [true, false] {
                for phase in [None, Some(0), Some(1), Some(2), Some(3)] {
                    let p = detect_bars(
                        &f,
                        &Params {
                            snap,
                            phase,
                            ..Params::default()
                        },
                    );
                    if p.is_empty() {
                        continue;
                    }
                    seen += 1;
                    let cuts = cut_bars(&p);
                    let on = phase.map_or(estimated, |p| p % grid);
                    let locked = phase.is_some();
                    assert_eq!(cuts[0], 0, "{cuts:?}");
                    assert!(cuts.windows(2).all(|w| w[0] < w[1]), "{cuts:?}");
                    for &b in cuts.iter().skip(1) {
                        if b % grid != on {
                            assert!(!locked, "period {period:?} phase {on}: {cuts:?}");
                            assert!(
                                boundary[b] > NOVELTY_FLOOR,
                                "off-phase cut at {b} needs boundary evidence: {cuts:?}"
                            );
                        }
                    }
                    let ends = cuts.iter().skip(1).copied().chain([n]);
                    let inner = if phase.is_some() {
                        if period.is_some() {
                            grid.clamp(MIN_EDGE_BARS, MIN_BARS)
                        } else {
                            MIN_BARS
                        }
                    } else {
                        MIN_EDGE_BARS
                    };
                    for (i, (&a, b)) in cuts.iter().zip(ends).enumerate() {
                        let min = if i == 0 || i + 1 == cuts.len() {
                            MIN_EDGE_BARS
                        } else {
                            inner
                        };
                        assert!(
                            b - a >= min,
                            "period {period:?} phase {phase:?} inner {inner}: {cuts:?} n={n} ({a}..{b})"
                        );
                    }
                }
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn the_intro_ends_where_the_kick_comes_in() {
        // 12 bars without bass, the kick alone for 4, then the full groove,
        // a break and the groove again: the fit alone likes a 16-bar intro.
        let mut levels = vec![[0.05, 0.4, 0.4]; 12];
        levels.extend(vec![[0.6, 0.45, 0.45]; 4]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 32]);
        levels.extend(vec![[0.1, 0.6, 0.6]; 16]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        let kicks: Vec<f32> = levels.iter().map(|l| l[0]).collect();
        let cuts = refine(
            &levels,
            &kicks,
            &segment(
                &levels,
                &vec![0.0; levels.len()],
                0,
                None,
                &Params::default(),
            ),
            None,
            true,
        );
        assert_eq!(cuts.get(1), Some(&12), "{cuts:?}");
        // The others are where the bass changes already.
        assert!(cuts.contains(&48) && cuts.contains(&64), "{cuts:?}");
    }

    #[test]
    fn a_riser_before_the_drums_does_not_end_the_intro() {
        // 14 bars without bass, a bass swell (no kick) for 2, then the
        // drums: the intro ends where the kick comes in, not on the swell.
        let mut levels = vec![[0.05, 0.4, 0.4]; 14];
        levels.extend(vec![[0.6, 0.6, 0.4]; 2]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 32]);
        levels.extend(vec![[0.1, 0.6, 0.6]; 16]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        let mut kicks = vec![0.0; 16];
        kicks.extend(vec![1.0; 32]);
        kicks.extend(vec![0.0; 16]);
        kicks.extend(vec![1.0; 16]);
        let cuts = refine(
            &levels,
            &kicks,
            &segment(
                &levels,
                &vec![0.0; levels.len()],
                0,
                None,
                &Params::default(),
            ),
            None,
            true,
        );
        assert_eq!(cuts.get(1), Some(&16), "{cuts:?}");
    }

    #[test]
    fn a_kick_is_a_hit_on_the_beat() {
        // 100 slices a beat: a hit on each beat's first sixteenth is a
        // kick; the same bass held through the beat is not.
        let bin = |low: u8| [0, 0, 0, 0, low, 0, 0, 0];
        let hits: Vec<WaveformBin> = (0..400)
            .map(|i| bin(if i % 100 < 25 { 200 } else { 20 }))
            .collect();
        let held: Vec<WaveformBin> = (0..400).map(|_| bin(200)).collect();
        let at = |b: f64| (b * 100.0) as usize;
        assert!(kick(&hits, 4.0, at) > 0.5, "{}", kick(&hits, 4.0, at));
        assert!(kick(&held, 4.0, at) < 1e-3);
    }

    #[test]
    fn the_outro_starts_after_the_last_strong_section() {
        // Intro, drop, then the groove carries on until a quiet tail.
        let mut levels = vec![[0.3, 0.4, 0.4]; 16];
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.75, 0.75, 0.8]; 24]);
        levels.extend(vec![[0.1, 0.2, 0.2]; 16]);
        let cuts = [0, 16, 32, 56];
        use PhraseKind::*;
        assert_eq!(
            classify(&levels, &cuts, &none(cuts.len())),
            [Intro, Drop, Chorus, Outro]
        );
    }

    #[test]
    fn a_strong_section_short_of_the_peak_is_a_chorus() {
        // Intro, drop, main groove, break, drop, outro: 16 bars each, 8 for the break.
        let mut levels = vec![[0.3, 0.4, 0.4]; 16];
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.75, 0.75, 0.8]; 16]);
        levels.extend(vec![[0.1, 0.6, 0.6]; 8]);
        levels.extend(vec![[1.0, 1.0, 1.0]; 16]);
        levels.extend(vec![[0.3, 0.4, 0.4]; 16]);
        let cuts = [0, 16, 32, 48, 56, 72];
        use PhraseKind::*;
        assert_eq!(
            classify(&levels, &cuts, &none(cuts.len())),
            [Intro, Drop, Chorus, Breakdown, Drop, Outro]
        );
    }

    /// No section plays another again.
    fn none(sections: usize) -> Vec<Vec<bool>> {
        vec![vec![false; sections]; sections]
    }

    /// A unit chroma for the chord on these pitch classes.
    fn chord(classes: &[usize]) -> [f32; 12] {
        let mut v = [0f32; 12];
        for &c in classes {
            v[c] = 1.0 / (classes.len() as f32).sqrt();
        }
        v
    }

    #[test]
    fn harmony_changes_stand_out_but_chord_loops_do_not() {
        // A four-chord loop, one chord a bar, for 16 bars, then 16 bars of
        // two other chords.
        let (am, f, c, g) = (
            chord(&[9, 0, 4]),
            chord(&[5, 9, 0]),
            chord(&[0, 4, 7]),
            chord(&[7, 11, 2]),
        );
        let (dm, e) = (chord(&[2, 5, 9]), chord(&[4, 8, 11]));
        let mut bars: Vec<[f32; 12]> = (0..16).map(|i| [am, f, c, g][i % 4]).collect();
        bars.extend((0..16).map(|i| [dm, e][(i / 2) % 2]));
        let n = novelty(&bars);
        let peak = (0..n.len()).max_by(|&a, &b| n[a].total_cmp(&n[b])).unwrap();
        assert_eq!(peak, 16, "{n:?}");
        assert!(n[16] > 0.2, "{n:?}");
        // Inside the loop, next to nothing.
        assert!(n[8] < NOVELTY_FLOOR && n[24] < NOVELTY_FLOOR, "{n:?}");
    }

    #[test]
    fn a_change_of_chords_at_one_loudness_makes_a_cut() {
        // 48 bars all equally loud: only the harmony changes, at bar 24.
        let levels = vec![[0.8, 0.8, 0.8]; 48];
        let mut nov = vec![0.0; 48];
        nov[24] = 0.35;
        let cuts = segment(&levels, &nov, 0, None, &Params::default());
        assert!(cuts.contains(&24), "{cuts:?}");
        // Without it, one long stretch is fine (cut only where lengths force it).
        let plain = segment(&levels, &[0.0; 48], 0, None, &Params::default());
        assert!(!plain.contains(&24) || plain.len() > 2, "{plain:?}");
    }

    #[test]
    fn sections_played_again_are_found() {
        let a = chord(&[9, 0, 4]);
        let b = chord(&[2, 6, 9]);
        // Intro, part A, part B, part A a little quieter, part B, outro.
        let mut levels = vec![[0.2, 0.3, 0.3]; 8];
        let mut chroma = vec![a; 8];
        for (lv, ch) in [
            ([0.6, 0.6, 0.6], a),
            ([1.0, 1.0, 1.0], b),
            ([0.55, 0.6, 0.6], a),
            ([1.0, 1.0, 1.0], b),
        ] {
            levels.extend(vec![lv; 16]);
            chroma.extend(vec![ch; 16]);
        }
        levels.extend(vec![[0.2, 0.3, 0.3]; 8]);
        chroma.extend(vec![a; 8]);
        let cuts = [0, 8, 24, 40, 56, 72];
        let r = repeats(&levels, Some(&chroma), &cuts);
        assert!(r[1][3] && r[2][4], "{r:?}");
        assert!(!r[1][2] && !r[2][3], "{r:?}");
        // The same bands on other chords are not the same part.
        let mut other = chroma.clone();
        other[40..56].fill(chord(&[4, 8, 11]));
        assert!(!repeats(&levels, Some(&other), &cuts)[1][3]);
    }

    #[test]
    fn a_song_has_verses() {
        // Intro, verse, chorus, verse, chorus, outro.
        let mut levels = vec![[0.2, 0.3, 0.3]; 8];
        for lv in [
            [0.6, 0.6, 0.6],
            [1.0, 1.0, 1.0],
            [0.6, 0.6, 0.6],
            [1.0, 1.0, 1.0],
        ] {
            levels.extend(vec![lv; 16]);
        }
        levels.extend(vec![[0.2, 0.3, 0.3]; 8]);
        let cuts = [0, 8, 24, 40, 56, 72];
        let r = repeats(&levels, None, &cuts);
        use PhraseKind::*;
        assert_eq!(
            classify(&levels, &cuts, &r),
            [Intro, Verse, Drop, Verse, Drop, Outro]
        );
        // A dance track's break, between drops that repeat, stays a break:
        // the bass is gone.
        let mut dance = vec![[0.3, 0.4, 0.4]; 16];
        for lv in [[1.0, 1.0, 1.0], [0.1, 0.6, 0.6], [1.0, 1.0, 1.0]] {
            dance.extend(vec![lv; 16]);
        }
        dance.extend(vec![[0.3, 0.4, 0.4]; 16]);
        let cuts = [0, 16, 32, 48, 64];
        let r = repeats(&dance, None, &cuts);
        assert_eq!(
            classify(&dance, &cuts, &r),
            [Intro, Drop, Breakdown, Drop, Outro]
        );
    }

    #[test]
    fn energy_runs_from_the_quiet_parts_to_the_peak() {
        let (t, _) = analysed(124.0, 128, 3);
        let p = detect(&t);
        assert!(p.iter().all(|p| (1..=10).contains(&p.energy)), "{p:?}");
        let of = |k: PhraseKind| {
            p.iter()
                .filter(|p| p.kind == k)
                .map(|p| p.energy)
                .max()
                .unwrap()
        };
        assert!(of(PhraseKind::Drop) >= 8, "{p:?}");
        assert!(of(PhraseKind::Drop) > of(PhraseKind::Intro), "{p:?}");
        // The break, with the kick gone, is the quietest.
        let least = p.iter().map(|p| p.energy).min().unwrap();
        assert_eq!(of(PhraseKind::Breakdown), least, "{p:?}");
        assert!(least <= 3, "{p:?}");
    }

    #[test]
    fn analysis_keeps_the_harmony_for_phrases() {
        let (t, bar) = analysed(124.0, 32, 2);
        let c = &t.waveform.chroma;
        assert!(c.per_second > 1.0 && c.per_second < 2.0, "{}", c.per_second);
        assert!((c.steps.len() as f64 / c.per_second - 32.0 * bar).abs() < 2.0);
    }

    #[test]
    fn subbar_changes_see_pattern_changes_within_a_bar() {
        let mut f = features(vec![[0.5, 0.5, 0.5]; 3], vec![0.0; 3]);
        assert_eq!(subbar_changes(&f), vec![0.0, 0.0, 0.0]);
        f.steps[1][0] = [1.0, 0.5, 0.5];
        f.steps[1][8] = [0.0, 0.5, 0.5];
        let changes = subbar_changes(&f);
        assert_eq!(changes[0], 0.0);
        assert!(changes[1] > 0.0 && changes[2] > 0.0, "{changes:?}");
    }

    #[test]
    fn boundary_confidence_gates_weak_boundaries() {
        let n = 64;
        let mut levels = vec![[0.2, 0.2, 0.2]; n];
        levels[32..].fill([0.8, 0.8, 0.8]);
        let f = features(levels, vec![0.0; n]);
        let harmony = vec![0.0; n];
        let confidence = boundary_confidence(&f);
        let peak = (0..n)
            .max_by(|&a, &b| confidence[a].total_cmp(&confidence[b]))
            .unwrap();
        assert_eq!(peak, 32, "{confidence:?}");
        assert!(confidence[32] > 0.5, "{confidence:?}");
        let kept = boundary_for(
            &f,
            &harmony,
            &Params {
                boundary_gate: 0.5,
                ..Params::default()
            },
        );
        assert!(kept[32] > 0.0);
        let removed = boundary_for(
            &f,
            &harmony,
            &Params {
                boundary_gate: 1.1,
                ..Params::default()
            },
        );
        assert!(removed.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn structural_novelty_is_finite_and_finds_changes() {
        let flat = vec![vec![0.5, 0.5, 0.5]; 40];
        let flat_novelty = structural_novelty(&flat, 1.0);
        assert!(flat_novelty
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
        let patterns = [[0.9, 0.2, 0.1], [0.1, 0.2, 0.9]];
        let mut vectors = Vec::new();
        for section in 0..4 {
            for _ in 0..20 {
                vectors.push(patterns[section % 2].to_vec());
            }
        }
        let novelty = structural_novelty(&vectors, 1.0);
        assert_eq!(novelty.len(), vectors.len());
        assert!(novelty
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
        let max = novelty.iter().copied().fold(0.0f32, f32::max);
        assert!((max - 1.0).abs() < 1e-6, "{novelty:?}");
        assert!(novelty.iter().filter(|&&v| v > 0.1).count() > 10);
    }
}
