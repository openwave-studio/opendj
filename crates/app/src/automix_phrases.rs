//! Where Automix's Phrases length mixes: from a phrase change of the
//! outgoing track (its outro, or an imported fade-out point), bringing the
//! incoming track in from the first bar of its intro, for as many whole
//! 8-bar phrases as its intro lasts, so the mix ends on the outgoing phrase grid.

use opendj_engine::phrases::{self, Phrase, PhraseKind};
use opendj_engine::track::MarkerKind;
use opendj_engine::{vocals, Track};

/// Shortest and longest phrase mix, in bars of the outgoing track.
const MIN_BARS: f64 = 8.0;
const MAX_BARS: f64 = 32.0;
/// Bars in a phrase: mix lengths are whole phrases.
const PHRASE_BARS: f64 = 8.0;
/// How far back from where its sound starts the incoming track may be cued,
/// to start on the first bar of its phrase.
const BACK_BARS: f64 = 2.0;
/// A vocal level at or above this share of full scale is singing.
const VOCAL_ON: u8 = 64;

/// The names VirtualDJ (and Traktor, on import) give their automix points:
/// where to fade out of a track, and where its music really starts.
const FADE_OUT: &str = "fadeStart";
const REAL_START: &str = "realStart";

/// A phrase mix on the outgoing track, in its seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub start: f64,
    pub end: f64,
    /// A phrase change of the outgoing track inside the mix, nearest its
    /// middle: where Bass swap swaps.
    pub swap: Option<f64>,
    /// Where the mix starts from: the outgoing track's outro, another
    /// phrase change, or an imported fade-out point.
    pub from: Start,
    /// Where the incoming track starts when the mix begins, in its seconds.
    pub in_start: f64,
    /// How the plan keeps the two vocals apart.
    pub vocal: Vocal,
}

/// What the vocal-aware plan did; `None` when the pair gave no reason to
/// move the points (no vocal levels, or no overlapping singing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vocal {
    None,
    /// Instrumental tail of the outgoing into an instrumental head of the
    /// incoming, on phrase boundaries.
    Instrumental,
    /// Longest gap where only one sings at a time, even under 8 bars.
    Gap,
    /// A cut at a shared vocal gap.
    Cut,
    /// No vocal-free points exist; the mix needs a stem-level duck.
    Duck,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Start {
    Outro,
    Phrase,
    Imported,
    /// The DJ's own mix of this pair, learned from a recorded set.
    Paired,
}

/// A saved mix of the two tracks (a pair mix, learned in the Mixed Set
/// Editor): where the incoming track came in, in the outgoing track's
/// seconds, where the incoming one was then, and for how many bars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paired {
    pub out_seconds: f64,
    pub in_seconds: f64,
    pub bars: f64,
}

/// The track's phrases, earliest first: found from its waveform when that
/// is whole, otherwise the ones stored with it (which may be imported).
pub fn of(t: &Track) -> Vec<Phrase> {
    if phrases::imported(t) || !phrases::waveform_ready(t) {
        let mut p: Vec<Phrase> = t
            .info
            .markers
            .iter()
            .filter(|m| m.kind == MarkerKind::Phrase)
            .map(|m| Phrase {
                start: m.seconds,
                kind: PhraseKind::from_name(&m.name).unwrap_or(match m.name.as_str() {
                    // rekordbox's names for the same parts.
                    "Up" => PhraseKind::Build,
                    "Down" | "Bridge" => PhraseKind::Breakdown,
                    n if n.starts_with("Verse") => PhraseKind::Verse,
                    _ => PhraseKind::Chorus,
                }),
                energy: 0,
            })
            .collect();
        p.sort_by(|a, b| a.start.total_cmp(&b.start));
        p
    } else {
        phrases::detect(t)
    }
}

fn point(t: &Track, name: &str) -> Option<f64> {
    t.info
        .markers
        .iter()
        .find(|m| m.kind == MarkerKind::Automix && m.name == name)
        .map(|m| m.seconds)
}

/// Bars from `a` to `b` on `t`'s grid.
fn bars(t: &Track, a: f64, b: f64) -> f64 {
    (t.beat_at(b) - t.beat_at(a)) / t.beats_per_bar().max(1.0)
}

/// The nearest bar line at or before `seconds`; the first whole bar of the
/// track when `seconds` falls in its pickup.
pub fn bar_before(t: &Track, seconds: f64) -> f64 {
    if t.bpm <= 0.0 {
        return seconds;
    }
    let bar = t.bar_line_before(seconds);
    if bar < -1e-6 {
        t.seconds_at(t.first_bar_beat()).max(0.0)
    } else {
        bar.max(0.0)
    }
}

/// Where to cue the incoming track: its imported start point, else the
/// first bar of the phrase its sound starts in (when that is at most 2
/// bars back), else the bar line its sound starts in.
pub fn in_point(t: &Track, phrases: &[Phrase], sound_start: f64) -> f64 {
    if let Some(p) = point(t, REAL_START).filter(|p| *p < t.duration) {
        return p.max(0.0);
    }
    if t.bpm <= 0.0 {
        return sound_start;
    }
    let phrase = phrases.iter().rev().find(|p| p.start <= sound_start + 1e-3);
    if let Some(p) = phrase.filter(|p| bars(t, p.start, sound_start) <= BACK_BARS) {
        // The phrase's first bar line: on a track that opens with a pickup
        // the first phrase starts at 0 s before bar 1, and cueing there
        // would leave the incoming beats late.
        let bar = t.beats_per_bar();
        let line = (t.beat_at(p.start) / bar - 1e-6).ceil() * bar;
        return t.seconds_at(line).max(0.0);
    }
    // The bar line at or before the sound.
    bar_before(t, sound_start)
}

/// The phrase mix from `out` (whose sound ends at `sound_end`) into `inc`,
/// cued at `cue`: the pair's saved mix first, then the outgoing track's
/// imported fade-out point, then its phrases. None when the outgoing track
/// has no tempo, or none of these fits before its end.
pub fn plan(
    out: &Track,
    out_phrases: &[Phrase],
    sound_end: f64,
    inc: &Track,
    in_phrases: &[Phrase],
    cue: f64,
    paired: Option<Paired>,
) -> Option<Plan> {
    base_plan(out, out_phrases, sound_end, inc, in_phrases, cue, paired)
}

fn base_plan(
    out: &Track,
    out_phrases: &[Phrase],
    sound_end: f64,
    inc: &Track,
    in_phrases: &[Phrase],
    cue: f64,
    paired: Option<Paired>,
) -> Option<Plan> {
    if out.bpm <= 0.0 {
        return None;
    }
    let swap = |start: f64, end: f64| swap_point(out_phrases, start, end);
    if let Some(p) =
        paired.filter(|p| p.out_seconds >= 0.0 && bars(out, p.out_seconds, sound_end) >= 1.0)
    {
        let end = out
            .seconds_at(out.beat_at(p.out_seconds) + out.beats_per_bar() * p.bars.max(1.0))
            .min(sound_end);
        return Some(Plan {
            start: p.out_seconds,
            end,
            swap: swap(p.out_seconds, end),
            from: Start::Paired,
            in_start: cue,
            vocal: Vocal::None,
        });
    }
    if let Some(s) = point(out, FADE_OUT).filter(|&s| s >= 0.0 && bars(out, s, sound_end) >= 1.0) {
        return Some(Plan {
            start: s,
            end: sound_end,
            swap: swap(s, sound_end),
            from: Start::Imported,
            in_start: cue,
            vocal: Vocal::None,
        });
    }
    let outro = out_phrases
        .iter()
        .rev()
        .find(|p| p.kind == PhraseKind::Outro && p.start > 0.0)
        .filter(|p| bars(out, p.start, sound_end) >= MIN_BARS);
    let (start, from) = match outro {
        Some(p) => (p.start, Start::Outro),
        None => {
            let p = out_phrases.iter().rev().find(|p| {
                let b = bars(out, p.start, sound_end);
                p.start > 0.0 && (MIN_BARS..=MAX_BARS).contains(&b)
            })?;
            (p.start, Start::Phrase)
        }
    };
    let room = bars(out, start, sound_end).floor();
    // The incoming intro: from the cue to its next phrase change.
    let intro = in_phrases
        .iter()
        .find(|p| p.start > cue + 1e-3)
        .filter(|_| inc.bpm > 0.0)
        .map(|p| bars(inc, cue, p.start).round());
    let mut length = room.min(MAX_BARS);
    if let Some(i) = intro {
        length = length.min(i);
    }
    let length = ((length / PHRASE_BARS).floor() * PHRASE_BARS)
        .max(MIN_BARS)
        .min(room);
    let end = out
        .seconds_at(out.beat_at(start) + out.beats_per_bar() * length)
        .min(sound_end);
    Some(Plan {
        start,
        end,
        swap: swap(start, end),
        from,
        in_start: cue,
        vocal: Vocal::None,
    })
}

fn swap_point(out_phrases: &[Phrase], start: f64, end: f64) -> Option<f64> {
    let mid = (start + end) / 2.0;
    out_phrases
        .iter()
        .map(|p| p.start)
        .filter(|&s| s > start + 1e-3 && s < end - 1e-3)
        .min_by(|a, b| (a - mid).abs().total_cmp(&(b - mid).abs()))
}

/// The phrase plan, ranked so the outgoing track's vocal and the incoming
/// track's vocal never sound together when the cached vocal levels are
/// given: instrumental tail into instrumental head on phrase boundaries,
/// then the longest vocal gap (even under 8 bars), then a cut at a shared
/// vocal gap, then a stem-level duck. Without levels, or when the ordinary
/// plan already has no overlapping singing, the plan is unchanged.
#[allow(clippy::too_many_arguments)]
pub fn plan_with_vocals(
    out: &Track,
    out_phrases: &[Phrase],
    sound_end: f64,
    inc: &Track,
    in_phrases: &[Phrase],
    cue: f64,
    paired: Option<Paired>,
    out_vocals: Option<&[u8]>,
    inc_vocals: Option<&[u8]>,
) -> Option<Plan> {
    let base = plan(out, out_phrases, sound_end, inc, in_phrases, cue, paired)?;
    let (Some(ov), Some(iv)) = (out_vocals, inc_vocals) else {
        return Some(base);
    };
    if !any_vocal(ov) || !any_vocal(iv) {
        return Some(base);
    }
    if !overlap_clashes(out, inc, base.start, base.end, base.in_start, ov, iv) {
        return Some(base);
    }
    let bar_beats = out.beats_per_bar().max(1.0);
    let base_len = bars(out, base.start, base.end).round().max(MIN_BARS);
    let mut starts = vec![base.start];
    starts.extend(phrase_starts(out, out_phrases));
    let (from_late, to_late) = (
        out.beat_at(sound_end) - (MAX_BARS + MIN_BARS) * bar_beats,
        out.beat_at(sound_end),
    );
    if to_late > from_late {
        starts.extend(bar_lines_between(
            out,
            out.seconds_at(from_late.max(0.0)).max(0.0),
            out.seconds_at(to_late),
        ));
    }
    starts.retain(|&s| {
        s >= 0.0
            && s < sound_end
            && bars(out, s, sound_end) >= 1.0
            && (out.beat_at(s) - out.beat_at(base.start)).abs()
                <= (MAX_BARS + MIN_BARS) * bar_beats + 1e-6
    });
    let starts = sort_near(unique_times(starts), base.start);
    let mut cues = vec![base.in_start];
    cues.extend(phrase_cues(inc, in_phrases));
    let cue_to = inc.beat_at(base.in_start) + (MAX_BARS + MIN_BARS) * inc.beats_per_bar();
    cues.extend(bar_lines_between(
        inc,
        0.0,
        inc.seconds_at(cue_to).min(inc.duration),
    ));
    let cue_window = (MAX_BARS + MIN_BARS) * inc.beats_per_bar().max(1.0);
    cues.retain(|&s| {
        s >= 0.0
            && s < inc.duration
            && (inc.beat_at(s) - inc.beat_at(base.in_start)).abs() <= cue_window + 1e-6
    });
    let cues = sort_near(unique_times(cues), base.in_start);

    let lengths_for = |start: f64| -> Vec<f64> {
        let room = bars(out, start, sound_end).floor();
        let max = room.min(MAX_BARS) / PHRASE_BARS * PHRASE_BARS;
        let mut v: Vec<f64> = (1..=(max / PHRASE_BARS) as usize)
            .map(|k| k as f64 * PHRASE_BARS)
            .filter(|&l| l >= MIN_BARS)
            .collect();
        v.sort_by(|a, b| {
            (a - base_len)
                .abs()
                .total_cmp(&(b - base_len).abs())
                .then(b.total_cmp(a))
        });
        v
    };
    // 1. Instrumental tail into instrumental head, then any no-clash
    // phrase-boundary overlap of at least 8 bars.
    for both_instrumental in [true, false] {
        for &start in &starts {
            for &in_start in &cues {
                let cap = intro_cap(inc, in_phrases, in_start);
                for len in lengths_for(start) {
                    if cap.is_some_and(|c| len > c + 1e-3) {
                        continue;
                    }
                    let end = out
                        .seconds_at(out.beat_at(start) + bar_beats * len)
                        .min(sound_end);
                    let beats = out.beat_at(end) - out.beat_at(start);
                    if bars(out, start, end) < len - 1e-3 || !incoming_fits(inc, in_start, beats) {
                        continue;
                    }
                    let ok = if both_instrumental {
                        instrumental_overlap(out, inc, start, end, in_start, ov, iv)
                    } else {
                        !overlap_clashes(out, inc, start, end, in_start, ov, iv)
                    };
                    if ok {
                        return Some(make_plan(
                            out_phrases,
                            out,
                            sound_end,
                            &base,
                            start,
                            end,
                            in_start,
                            Vocal::Instrumental,
                        ));
                    }
                }
            }
        }
    }
    // 2. Longest no-clash gap, even under 8 bars.
    let gap_starts = starts;
    for bars_len in (1..=(MAX_BARS as usize)).rev() {
        let len = bars_len as f64;
        for &start in &gap_starts {
            if bars(out, start, sound_end) < len - 1e-3 {
                continue;
            }
            let end = out
                .seconds_at(out.beat_at(start) + bar_beats * len)
                .min(sound_end);
            let beats = out.beat_at(end) - out.beat_at(start);
            for &in_start in &cues {
                let cap = intro_cap(inc, in_phrases, in_start);
                if cap.is_some_and(|c| len > c + 1e-3) {
                    continue;
                }
                if !incoming_fits(inc, in_start, beats) {
                    continue;
                }
                if !overlap_clashes(out, inc, start, end, in_start, ov, iv) {
                    return Some(make_plan(
                        out_phrases,
                        out,
                        sound_end,
                        &base,
                        start,
                        end,
                        in_start,
                        Vocal::Gap,
                    ));
                }
            }
        }
    }
    // 3. A cut at a shared gap where neither sings.
    let cut_out = gap_starts.iter().copied().find(|&t| !vocal_at(ov, t));
    let cut_in = cues.iter().copied().find(|&t| !vocal_at(iv, t));
    if let (Some(t), Some(c)) = (cut_out, cut_in) {
        let mut p = make_plan(out_phrases, out, sound_end, &base, t, t, c, Vocal::Cut);
        p.swap = None;
        return Some(p);
    }
    // 4. Nothing vocal-free: leave the points and mark the need for a
    // stem-level duck.
    Some(Plan {
        vocal: Vocal::Duck,
        ..base
    })
}

#[allow(clippy::too_many_arguments)]
fn make_plan(
    out_phrases: &[Phrase],
    out: &Track,
    sound_end: f64,
    base: &Plan,
    start: f64,
    end: f64,
    in_start: f64,
    vocal: Vocal,
) -> Plan {
    let from = if (start - base.start).abs() < 1e-3 {
        base.from
    } else if out_phrases
        .iter()
        .any(|p| p.kind == PhraseKind::Outro && (p.start - start).abs() < 1e-3)
    {
        Start::Outro
    } else if bars(out, start, sound_end) >= MIN_BARS {
        Start::Phrase
    } else {
        base.from
    };
    Plan {
        start,
        end,
        swap: swap_point(out_phrases, start, end),
        from,
        in_start,
        vocal,
    }
}

fn any_vocal(levels: &[u8]) -> bool {
    levels.iter().any(|&v| v >= VOCAL_ON)
}

fn vocal_at(levels: &[u8], seconds: f64) -> bool {
    if seconds < 0.0 {
        return false;
    }
    let i = (seconds * vocals::RATE).floor() as usize;
    levels.get(i).is_some_and(|&v| v >= VOCAL_ON)
}

fn has_vocals_between(levels: &[u8], a: f64, b: f64) -> bool {
    if b <= a {
        return vocal_at(levels, a);
    }
    let steps = ((b - a) * vocals::RATE).ceil().max(1.0) as usize;
    (0..=steps).any(|k| vocal_at(levels, a + (b - a) * k as f64 / steps as f64))
}

fn incoming_end(inc: &Track, in_start: f64, out_beats: f64) -> f64 {
    inc.seconds_at(inc.beat_at(in_start) + out_beats)
}

fn incoming_fits(inc: &Track, in_start: f64, out_beats: f64) -> bool {
    in_start >= 0.0
        && in_start < inc.duration
        && incoming_end(inc, in_start, out_beats) <= inc.duration + 1e-3
}

/// Whether both tracks sing at the same beat while the mix overlaps.
fn overlap_clashes(
    out: &Track,
    inc: &Track,
    start: f64,
    end: f64,
    in_start: f64,
    out_levels: &[u8],
    inc_levels: &[u8],
) -> bool {
    let (b0, b1) = (out.beat_at(start), out.beat_at(end));
    if b1 <= b0 + 1e-9 {
        return false;
    }
    let ib = inc.beat_at(in_start);
    let n = ((b1 - b0) * 8.0).ceil().max(1.0) as usize;
    (0..n).any(|k| {
        let beat = b0 + (b1 - b0) * k as f64 / n as f64;
        let a = out.seconds_at(beat);
        let b = inc.seconds_at(ib + (beat - b0));
        vocal_at(out_levels, a) && vocal_at(inc_levels, b)
    })
}

fn instrumental_overlap(
    out: &Track,
    inc: &Track,
    start: f64,
    end: f64,
    in_start: f64,
    out_levels: &[u8],
    inc_levels: &[u8],
) -> bool {
    let beats = out.beat_at(end) - out.beat_at(start);
    let in_end = incoming_end(inc, in_start, beats);
    !has_vocals_between(out_levels, start, end) && !has_vocals_between(inc_levels, in_start, in_end)
}

fn phrase_starts(t: &Track, phrases: &[Phrase]) -> Vec<f64> {
    phrases
        .iter()
        .filter(|p| p.start > 1e-3 && p.start < t.duration)
        .map(|p| p.start)
        .collect()
}

fn phrase_cues(t: &Track, phrases: &[Phrase]) -> Vec<f64> {
    let bar = t.beats_per_bar().max(1.0);
    phrases
        .iter()
        .map(|p| {
            let line = (t.beat_at(p.start) / bar - 1e-6).ceil() * bar;
            t.seconds_at(line).max(0.0)
        })
        .filter(|&s| s < t.duration)
        .collect()
}

/// The mix's incoming-intro cap in bars, as the ordinary plan uses it.
fn intro_cap(inc: &Track, phrases: &[Phrase], in_start: f64) -> Option<f64> {
    phrases
        .iter()
        .find(|p| p.start > in_start + 1e-3)
        .filter(|_| inc.bpm > 0.0)
        .map(|p| bars(inc, in_start, p.start).round().max(MIN_BARS))
}

fn bar_lines_between(t: &Track, from: f64, to: f64) -> Vec<f64> {
    if t.bpm <= 0.0 || to <= from {
        return Vec::new();
    }
    let bar = t.beats_per_bar().max(1.0);
    let first = (t.beat_at(from) / bar + 1e-6).floor() as i64;
    let last = (t.beat_at(to) / bar - 1e-6).ceil() as i64;
    (first..=last)
        .filter_map(|k| {
            let s = t.seconds_at(k as f64 * bar);
            (s >= -1e-6 && s <= to + 1e-3).then_some(s.max(0.0))
        })
        .collect()
}

fn unique_times(mut v: Vec<f64>) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for x in v.drain(..) {
        if x.is_finite() && out.iter().all(|y| (y - x).abs() > 1e-3) {
            out.push(x);
        }
    }
    out
}

fn sort_near(mut v: Vec<f64>, near: f64) -> Vec<f64> {
    v.sort_by(|a, b| {
        (a - near)
            .abs()
            .total_cmp(&(b - near).abs())
            .then(a.total_cmp(b))
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendj_engine::track::Marker;

    /// A 120 BPM track (a bar is 2 s) with phrases starting on these bars.
    fn track(bars: f64, phrases: &[(f64, PhraseKind)]) -> (Track, Vec<Phrase>) {
        let mut t = (*opendj_engine::synth::sample_library()[0]).clone();
        t.bpm = 120.0;
        t.first_beat = 0.0;
        t.grid = Default::default();
        t.duration = bars * 2.0;
        t.info.markers.clear();
        let p = phrases
            .iter()
            .map(|&(bar, kind)| Phrase {
                start: bar * 2.0,
                kind,
                energy: 0,
            })
            .collect();
        (t, p)
    }

    use PhraseKind::*;

    #[test]
    fn intro_over_outro() {
        let (out, op) = track(96.0, &[(0.0, Intro), (16.0, Drop), (80.0, Outro)]);
        let (inc, ip) = track(96.0, &[(0.0, Intro), (16.0, Drop)]);
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        // From the outro's first bar, as long as the intro: 16 bars.
        assert_eq!((p.start, p.end, p.from), (160.0, 192.0, Start::Outro));
    }

    #[test]
    fn a_short_intro_makes_a_short_mix_from_the_outro() {
        let (out, op) = track(96.0, &[(0.0, Intro), (16.0, Drop), (64.0, Outro)]);
        let (inc, ip) = track(96.0, &[(0.0, Intro), (8.0, Drop)]);
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        assert_eq!((p.start, p.end), (128.0, 144.0), "8 bars from bar 64");
        // An intro of 4 bars still gets 8; one of 40, at most 32.
        let (inc, ip) = track(96.0, &[(0.0, Intro), (4.0, Drop)]);
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        assert_eq!(p.end - p.start, 16.0);
        let (inc, ip) = track(96.0, &[(0.0, Intro), (40.0, Drop)]);
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        assert_eq!(p.end - p.start, 64.0);
    }

    #[test]
    fn without_an_outro_the_last_phrase_change_in_reach() {
        // No outro; the last change is 24 bars before the end.
        let (out, op) = track(96.0, &[(0.0, Intro), (16.0, Drop), (72.0, Chorus)]);
        let (inc, ip) = track(96.0, &[]);
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        assert_eq!((p.start, p.end, p.from), (144.0, 192.0, Start::Phrase));
        // A last change only 4 bars from the end, and none in reach: no plan.
        let (out, op) = track(96.0, &[(0.0, Intro), (92.0, Outro)]);
        assert!(plan(&out, &op, out.duration, &inc, &ip, 0.0, None).is_none());
    }

    #[test]
    fn an_imported_fade_out_point_wins() {
        let (mut out, op) = track(96.0, &[(0.0, Intro), (16.0, Drop), (80.0, Outro)]);
        out.info.markers.push(Marker {
            kind: MarkerKind::Automix,
            seconds: 170.0,
            end: None,
            name: FADE_OUT.into(),
            color: None,
            detected: false,
        });
        let (inc, ip) = track(96.0, &[(0.0, Intro), (16.0, Drop)]);
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        assert_eq!((p.start, p.end, p.from), (170.0, 192.0, Start::Imported));
    }

    #[test]
    fn the_pairs_saved_mix_comes_first() {
        let (mut out, op) = track(96.0, &[(0.0, Intro), (16.0, Drop), (80.0, Outro)]);
        out.info.markers.push(Marker {
            kind: MarkerKind::Automix,
            seconds: 170.0,
            end: None,
            name: FADE_OUT.into(),
            color: None,
            detected: false,
        });
        let (inc, ip) = track(96.0, &[(0.0, Intro), (16.0, Drop)]);
        let paired = Paired {
            out_seconds: 128.0,
            in_seconds: 32.0,
            bars: 12.0,
        };
        let p = plan(&out, &op, out.duration, &inc, &ip, 32.0, Some(paired)).unwrap();
        // 12 bars of 2 s from 128 s, ahead of the fade-out point.
        assert_eq!((p.start, p.end, p.from), (128.0, 152.0, Start::Paired));
        // A saved point past the track's sound is ignored.
        let late = Paired {
            out_seconds: 191.5,
            ..paired
        };
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, Some(late)).unwrap();
        assert_eq!(p.from, Start::Imported);
    }

    #[test]
    fn mix_lengths_are_whole_phrases() {
        // A 40-bar outro into a 40-bar intro: only whole 8-bar phrases,
        // never 12 or 20 bars.
        let (out, op) = track(120.0, &[(0.0, Intro), (40.0, Drop), (80.0, Outro)]);
        let (inc, ip) = track(120.0, &[(0.0, Intro), (40.0, Drop)]);
        let mut lengths = Vec::new();
        for cue_bars in [0.0, 8.0, 12.0, 16.0, 20.0, 28.0, 32.0] {
            let p = plan(&out, &op, out.duration, &inc, &ip, cue_bars * 2.0, None).unwrap();
            let length = bars(&out, p.start, p.end);
            assert_eq!(length % 8.0, 0.0, "cue at bar {cue_bars}: {length} bars");
            assert!((8.0..=32.0).contains(&length), "{length} bars");
            lengths.push(length as usize);
        }
        lengths.sort();
        lengths.dedup();
        assert_eq!(lengths, [8, 16, 24, 32]);
    }

    #[test]
    fn an_end_stays_on_the_outgoing_phrase_grid() {
        // The outro starts on phase 2 (bar 86): its 8-bar phrase grid runs
        // from there, not from bar 1.
        let (out, op) = track(120.0, &[(0.0, Intro), (46.0, Drop), (86.0, Outro)]);
        let (inc, ip) = track(96.0, &[(0.0, Intro), (20.0, Drop)]);
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        assert_eq!(bars(&out, p.start, p.end), 16.0);
        assert_eq!(p.end, 102.0 * 2.0);
    }

    #[test]
    fn bass_swaps_on_the_phrase_change_nearest_the_middle() {
        let (out, op) = track(96.0, &[(0.0, Intro), (64.0, Breakdown), (72.0, Outro)]);
        let (inc, ip) = track(96.0, &[(0.0, Intro), (16.0, Drop)]);
        // No outro of 8 bars... it has one: 24 bars from bar 72; intro caps at 16.
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        assert_eq!((p.start, p.end), (144.0, 176.0));
        assert_eq!(p.swap, None, "no change inside the mix");
        let (out, op) = track(96.0, &[(0.0, Intro), (64.0, Outro), (72.0, Breakdown)]);
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        assert_eq!((p.start, p.swap), (128.0, Some(144.0)));
    }

    #[test]
    fn the_incoming_track_starts_on_its_first_bar() {
        let (mut t, p) = track(96.0, &[(0.0, Intro), (16.0, Drop)]);
        // Sound a little after the downbeat: back to the phrase's start.
        assert_eq!(in_point(&t, &p, 0.3), 0.0);
        // Sound only from bar 5 of the intro: on its bar line.
        assert_eq!(in_point(&t, &p, 9.1), 8.0);
        // A pickup before bar 1: cue on bar 1, not on the pickup.
        let mut picked = t.clone();
        picked.first_beat = 0.75;
        picked.grid = opendj_engine::BeatGrid::constant(120.0, 0.75).starting_at(0.75);
        assert_eq!(in_point(&picked, &p, 0.1), 0.75);
        t.info.markers.push(Marker {
            kind: MarkerKind::Automix,
            seconds: 4.0,
            end: None,
            name: REAL_START.into(),
            color: None,
            detected: false,
        });
        assert_eq!(in_point(&t, &p, 0.3), 4.0, "an imported start point wins");
    }

    fn vocal_levels(duration: f64, windows: &[(f64, f64)]) -> Vec<u8> {
        let rate = opendj_engine::vocals::RATE;
        let mut levels = vec![0u8; (duration * rate).ceil() as usize + 1];
        for &(a, b) in windows {
            let from = (a * rate).floor() as usize;
            let to = ((b * rate).floor() as usize).min(levels.len());
            if from < to {
                levels[from..to].fill(255);
            }
        }
        levels
    }

    #[test]
    fn a_pair_with_no_vocals_plans_as_before() {
        let (out, op) = track(96.0, &[(0.0, Intro), (16.0, Drop), (80.0, Outro)]);
        let (inc, ip) = track(96.0, &[(0.0, Intro), (16.0, Drop)]);
        let base = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        let ov = vocal_levels(out.duration, &[]);
        let iv = vocal_levels(inc.duration, &[]);
        let p = plan_with_vocals(
            &out,
            &op,
            out.duration,
            &inc,
            &ip,
            0.0,
            None,
            Some(&ov),
            Some(&iv),
        )
        .unwrap();
        assert_eq!(p, base);
        assert_eq!(p.vocal, Vocal::None);
    }

    #[test]
    fn vocal_plan_finds_instrumental_tail_and_head() {
        let (out, op) = track(
            96.0,
            &[(0.0, Intro), (16.0, Drop), (80.0, Outro), (88.0, Chorus)],
        );
        let (inc, ip) = track(
            96.0,
            &[(0.0, Intro), (8.0, Drop), (16.0, Chorus), (32.0, Drop)],
        );
        let ov = vocal_levels(out.duration, &[(160.0, 176.0)]);
        let iv = vocal_levels(inc.duration, &[(0.0, 16.0)]);
        let p = plan_with_vocals(
            &out,
            &op,
            out.duration,
            &inc,
            &ip,
            0.0,
            None,
            Some(&ov),
            Some(&iv),
        )
        .unwrap();
        assert_eq!(p.vocal, Vocal::Instrumental, "{p:?}");
        assert!(!overlap_clashes(
            &out, &inc, p.start, p.end, p.in_start, &ov, &iv
        ));
    }

    #[test]
    fn vocal_plan_falls_back_to_the_longest_gap() {
        let (out, op) = track(40.0, &[(0.0, Intro), (8.0, Drop), (24.0, Outro)]);
        let (inc, ip) = track(40.0, &[(0.0, Intro), (8.0, Drop)]);
        let ov = vocal_levels(out.duration, &[(0.0, 72.0)]);
        let iv = vocal_levels(inc.duration, &[(0.0, 80.0)]);
        let p = plan_with_vocals(
            &out,
            &op,
            out.duration,
            &inc,
            &ip,
            0.0,
            None,
            Some(&ov),
            Some(&iv),
        )
        .unwrap();
        assert_eq!(p.vocal, Vocal::Gap, "{p:?}");
        assert!(!overlap_clashes(
            &out, &inc, p.start, p.end, p.in_start, &ov, &iv
        ));
    }

    #[test]
    fn vocal_plan_falls_back_to_a_cut_then_a_duck() {
        let (out, op) = track(40.0, &[(0.0, Intro), (8.0, Drop), (24.0, Outro)]);
        let (inc, ip) = track(40.0, &[(0.0, Intro), (8.0, Drop)]);
        let rate = opendj_engine::vocals::RATE;
        let mut ov = vec![255u8; (out.duration * rate).ceil() as usize + 1];
        let mut iv = vec![255u8; (inc.duration * rate).ceil() as usize + 1];
        let base = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        ov[(base.start * rate).floor() as usize] = 0;
        iv[0] = 0;
        let cut = plan_with_vocals(
            &out,
            &op,
            out.duration,
            &inc,
            &ip,
            0.0,
            None,
            Some(&ov),
            Some(&iv),
        )
        .unwrap();
        assert_eq!(cut.vocal, Vocal::Cut, "{cut:?}");
        assert_eq!(cut.start, cut.end);
        let ov = vec![255u8; ov.len()];
        let iv = vec![255u8; iv.len()];
        let ducked = plan_with_vocals(
            &out,
            &op,
            out.duration,
            &inc,
            &ip,
            0.0,
            None,
            Some(&ov),
            Some(&iv),
        )
        .unwrap();
        assert_eq!(ducked.vocal, Vocal::Duck, "{ducked:?}");
        assert_eq!((ducked.start, ducked.end), (base.start, base.end));
    }

    #[test]
    fn vocal_plan_stays_near_the_planned_mix() {
        let (out, op) = track(96.0, &[(0.0, Intro), (16.0, Drop), (80.0, Outro)]);
        let (inc, ip) = track(40.0, &[(0.0, Intro), (8.0, Drop), (16.0, Chorus)]);
        // An instrumental opening pair exists far away (out 0-16 s into inc
        // 16-32 s), but the planned mix is the outro at 160 s.
        let ov = vocal_levels(out.duration, &[(128.0, 192.0)]);
        let iv = vocal_levels(inc.duration, &[(0.0, 16.0), (32.0, 80.0)]);
        let p = plan_with_vocals(
            &out,
            &op,
            out.duration,
            &inc,
            &ip,
            0.0,
            None,
            Some(&ov),
            Some(&iv),
        )
        .unwrap();
        assert!(p.start > 120.0, "stays near the outro: {p:?}");
    }

    #[test]
    fn a_seven_beat_meter_measures_the_mix_in_its_bars() {
        let bar = 7.0 * 0.5; // 7 beats at 120 BPM
        let mut out = (*opendj_engine::synth::sample_library()[0]).clone();
        out.bpm = 120.0;
        out.first_beat = 0.0;
        out.set_grid(opendj_engine::BeatGrid::constant(120.0, 0.0).with_beats_per_bar(7.0));
        out.duration = 80.0 * bar;
        out.info.markers.clear();
        let op = vec![
            Phrase {
                start: 0.0,
                kind: Intro,
                energy: 0,
            },
            Phrase {
                start: 40.0 * bar,
                kind: Drop,
                energy: 0,
            },
            Phrase {
                start: 64.0 * bar,
                kind: Outro,
                energy: 0,
            },
        ];
        let mut inc = out.clone();
        inc.duration = 40.0 * bar;
        let ip = vec![
            Phrase {
                start: 0.0,
                kind: Intro,
                energy: 0,
            },
            Phrase {
                start: 8.0 * bar,
                kind: Drop,
                energy: 0,
            },
        ];
        let p = plan(&out, &op, out.duration, &inc, &ip, 0.0, None).unwrap();
        assert_eq!(p.from, Start::Outro);
        let start_bar = out.beat_at(p.start) / 7.0;
        assert!((start_bar - start_bar.round()).abs() < 1e-3, "{start_bar}");
        let length = (out.beat_at(p.end) - out.beat_at(p.start)) / 7.0;
        assert_eq!(length % 8.0, 0.0, "{length} bars");
        assert!((8.0..=32.0).contains(&length), "{length} bars");
        assert_eq!(in_point(&inc, &ip, 0.1), 0.0);
        let at_bar = inc.seconds_at(8.0 * 7.0);
        assert_eq!(in_point(&inc, &ip, at_bar + 0.05), at_bar);
    }
}
