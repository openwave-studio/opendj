# Design

## Where phrases come from

`opendj_engine::phrases::detect(track)` once the waveform is ready (its cuts follow the track's measured period and phase), otherwise the phrases stored with the track (imported phrases are kept as they are). This is what Quick review's Tab already does (`browser/cues.rs::jump_phrase`). A `Phrase` has `start` and `kind`; a phrase ends where the next one starts, the last one at the track's end.

Imported automix points are `markers` with `MarkerKind::Automix`: VirtualDJ's `fadeStart` (out) and `realStart` (in), Traktor's FADE OUT and FADE IN (imported with the same names).

## The mix plan (Phrases length)

Worked out when the next track is cued, and again if the outgoing deck's grid changes.

1. **Out point** on the outgoing track, first that applies:
   - an imported `fadeStart` point;
   - the start of the detected Outro, if it is at least 8 bars before the sound end;
   - the last phrase start that is 8 to 32 bars before the sound end;
   - none: fall back.
2. **In point** on the incoming track, first that applies:
   - an imported `realStart` point;
   - the bar nearest `sound_start` (Automix's current cue point), moved back to bar 1 of the phrase it falls in when that is within 2 bars;
   - none: the current cue point.
3. **Length** in bars: the bars from the out point to the sound end, capped by the bars of the incoming intro (from the in point to its first phrase change), rounded down to a whole phrase (8 bars), clamped to 8-32. The mix runs from the out point for that many bars, so the incoming track's first phrase change lands as it ends; the rest of a longer outro is no longer heard. An imported fade-out point mixes from there to the sound end. Built in `app/src/automix_phrases.rs`; the plan is worked out once per pair of tracks (by address) while the next track waits cued.
4. **Beatmatch**: as the 16/32-bar lengths do today (`beat_match`, within the tempo fader range). Without it, the Phrases length falls back to 15 s from the sound end, which is today's behaviour.
5. **Vocals**: when both tracks' cached vocal levels are available and the ordinary plan overlaps their lead vocals, the plan searches for a mix and incoming cue that keep them apart, ranking an instrumental tail into an instrumental head, then the longest vocal gap even under 8 bars, then a cut at a shared gap, then a stem-level duck. A pair with no overlapping vocals keeps the ordinary plan.

Bars follow the grid's meter (the median beats between downbeats, 4 when unknown): every mix start (including the 12 s, 15 s and 30 s lengths and the fallbacks) and every incoming cue lands on a bar. The mix still starts on a bar (`planned_start`). `Mix` gains nothing new beyond the chosen start and end; `spans()` keeps showing it.

## Bass swap on a phrase

`apply()` swaps over the middle tenth of the mix today. With a phrase plan, the swap is centred on the outgoing phrase change nearest the middle, or the incoming one if the outgoing track has none inside the mix, still lasting a tenth of the mix.

## Start on phrase

Quantize sizes live in the SYNC quantize popover. Adding Phrase there: with a synced deck paused and its leader playing with phrases, PLAY arms the deck (`play_armed`), the engine starts it on the sample where the leader's next phrase starts, phase-locked as usual. Without leader phrases, Phrase acts as 8 bars on the leader's grid. Pressing PLAY again, or CUE, disarms. A controller's PLAY does the same; its LED blinks as for paused.

The engine needs the leader's phrase starts: the app sends them with the track when it loads (as it does the grid), so the audio thread only compares positions.

## Countdown

The deck header shows "<next kind> · N bars left" from 32 bars before a phrase change, counting whole bars on the deck's grid; nothing without phrases or on the last phrase. Small, muted text under the title (no new colours), hidden in Player layout.

## Settings

`automix_length` stores an index into `LENGTHS`. Phrases goes at the end so saved choices keep their meaning; the panel and phone remote list it after 32 bars. New installs default to Phrases.

## Research notes (background, 2026-12-14)

Background research kept for sources and rationale; the design above supersedes its proposed approach where they differ.

### Summary

1. **Both ends of a mix belong on a phrase boundary.** In EDM the unit is 4, 8
   or 16 bars; 16 is the most common phrase, 8 the next. Cue points placed by
   professional DJs cluster on multiples of 8 and 16 bars, and transitions
   cluster on multiples of 8 bars.
2. **The out point is the end of a section, not N bars counted back from the
   end of the track.** This is what djay Pro 6's Automix 2.0 describes, and what
   the switch-point rules formalise. openDJ currently does the latter.
3. **The in point should be the start of a section that can stand on its own**
   (the salience rule), which usually means bar 1 of the incoming intro or of
   its first verse, not "wherever the sound starts".
4. **"Never two vocals" is a selection constraint, not a mixing move.** EQ
   cannot separate two voices sharing 200 Hz–4 kHz, so the fix is to pick
   windows where only one track is singing — and to fall back to a shorter
   overlap or a cut when no such window exists.
5. **Tempo and key barely move in real mixes:** 86% of tracks within 5% of
   their own tempo, 94.5% within 10%; only 2.5% of tracks transposed at all.
   Automix retuning tracks is a bigger deviation from practice than it looks.

### Evidence

#### Real-world mixes: Kim et al., ISMIR 2020

"A Computational Analysis of Real-World DJ Mixes using Mix-to-Track Subsequence
Alignment" — 1,557 mixes, 13,728 tracks, 20,765 transitions, from 1001Tracklists;
mostly House and Trance. Cue points extracted by beat-synchronous DTW.

Their vocabulary, worth adopting:

| Term | Definition |
|---|---|
| cue-out | the outgoing track starts fading out (and the incoming starts fading in) |
| cue-in | the outgoing track is fully gone |
| transition region | between cue-out and cue-in |

Numbers that matter for design:

| Measure | Result |
|---|---|
| Transition lengths | peaks on each 32-beat (8-bar) multiple, tail out to 224 beats |
| Tempo change from the original | 86.1% under 5%, 94.5% under 10%, 98.6% under 20% |
| Key transposition | 2.5% of tracks; 94.3% of those by one semitone |
| Agreement between DJs on a cue point for the same track | 23.6% identical, 40.4% within 4 beats, 73.6% within 32 beats |
| Which cue a listener treats as "the track change" | cue-in 52%, cue-out 30%, midpoint 18% |

The agreement figure is the encouraging one: cue choice is subjective but far
from random, so a rule-based choice can land where a DJ would.

#### What makes a point mixable: Zehren, Alunno & Bientinesi, ISMIR 2020

"Automatic Detection of Cue Points for DJ Mixing" — rules derived from
interviews with professional DJs, then implemented and evaluated on 134
hand-annotated EDM tracks.

They separate **intra-mixability** (how suitable a point is in one track,
independent of what comes next) from **inter-mixability** (whether two tracks
work together). Only the first is solved there. Three rules:

1. **Novelty.** A switch point marks a change on the surface: rhythmic density,
   loudness, timbre, harmony.
2. **Period.** It sits on a downbeat, at the start of a period. In EDM that is a
   4-bar grid; candidates off the grid are discarded.
3. **Salience.** The section *after* the point must stand on its own. Their test
   is deliberately crude — harmonic energy over the following 4 bars at least
   0.4 of the track's maximum — and it is what makes the surviving points usable.

With all three rules: precision 86%, recall 49%. Precision is what an automix
needs, since it only ever uses one point per transition.

Two asides that matter here: boundaries alone are poor switch points (structural
analysis scoring ~30% precision against their annotations), and voice detection
is the established way to keep a cut from landing inside a sung line (they cite
medley generation for this).

#### Where pros put cue points: Argüello et al., ISMIR 2024 (CUE-DETR)

"Fine-tuned object detection model" on 21,461 hand-placed cue points from four
professional DJs across 4,710 EDM tracks (EDM-CUE).

- Cue positions peak on multiples of 8 and 16 bars; **16-bar phrases are the
  most represented, 8-bar next.**
- Their model reaches 0.62 precision on 16-bar phrase-aligned ground truth,
  against 0.24 for the rule-based Automix and 0.21 for Mixed In Key 10.
- Their stated limitation is the interesting part: annotations came from club
  DJs, and they expect *other* styles to place cues "around vocals or pickups
  instead of the first downbeat of phrases". Vocal-aware cueing is a
  recognised gap, not an exotic idea.

#### Commercial behaviour: Algoriddim djay Pro 6 (Automix 2.0, TrackSense)

From the user manual and the TrackSense page:

> "It brings the next track in at a fitting point, such as the start of its
> first verse, and mixes out of the playing track when a section ends."

> "Every transition follows the structure of both songs, starting and ending on
> musical phrases with the timing of a studio-produced DJ set."

Structure is modelled as beats → bars → phrases → sections, phrases being "2, 4,
8, 16 etc. bars". In djay 6 the automix picks its own points from the sections
and ignores the DJ's saved points unless told to. Its vocal handling is manual
(Pre-Trigger can mute a vocal at the next phrase), not automatic avoidance.

#### Practice, not evidence: the vocal clash

DJ-teaching sources (Crossfader, Icon DJ School, DJKit, Mixgraph, Uncle Studio)
agree on the rule and the reason:

- One lead vocal owns the front of the mix at a time; drums, bass and
  percussion can overlap, lead vocals cannot.
- Voices occupy roughly 200 Hz–4 kHz, where hearing is most sensitive, and two
  voices there cost each other intelligibility rather than blending.
- EQ cannot cleanly separate a recorded singer from a mix; timing can.
- The safe pattern is the instrumental head and tail of dance records: bring the
  next track in over the outgoing outro, finish before its vocal arrives.
- When there is no instrumental window: wait longer, blend shorter, or cut.

These are secondary sources. Treat the rule as practice, and the acoustics as
the reason, not as measured evidence.

### Context at the time of research

| Piece | Where | State |
|---|---|---|
| Phrase detection (Intro, Build, Drop, Breakdown, Outro, Chorus, Verse) | `crates/engine/src/phrases.rs` | done; sections 8–32 bars, 4-bar steps, nudged to bass entries |
| Phrase plan (out, in, length, bass-swap point) | `crates/app/src/automix_phrases.rs` `plan()` | starts at the Outro or a phrase change 8–32 bars before the sound end; ends at the sound end |
| In point | `automix_phrases::in_point()` | imported `realStart`, else bar 1 of the phrase its sound starts in, else the bar line |
| Vocal levels (0–255 per second, Spleeter) | `crates/engine/src/vocals.rs`, cached per file; `crates/app/src/vocal_pass.rs` | done; used for tinting waveforms, not by Automix |
| Vocal levels from complete stems | `crates/engine/src/stems.rs` `vocal_levels()` | done; used by the Stems waveform look |
| Per-stem volume/mute on each deck | `crates/engine/src/controls.rs` (`stem_group`) | done |
| Mix lengths and styles | `crates/app/src/automix.rs` | appended-only arrays, settings store the index |

So the analysis needed for both parts of this question already ships. What is
missing is: the out point is chosen by bar arithmetic rather than by section, and
nothing consults vocals.

Maintainer's position to respect: stem-based transitions — "vocals out before the
incoming vocals come in" — are explicitly out of scope of
`openspec/changes/add-phrase-aware-automix` and belong with
`add-stem-fx-and-acapella`. That makes stem muting a later step, while *choosing
better points* is fair game now.

### Proposed approach (at the time)

Additive: a new `Length` (working name **"Phrases, vocals apart"**), appended so
saved indices keep their meaning, falling back to the current Phrases behaviour
whenever the constraint cannot be met. No change to the existing four lengths
and four styles.

#### Out point

Ranked candidates, all on a phrase boundary / downbeat:

1. start of the outgoing track's **Outro** phrase;
2. otherwise the last phrase change that leaves 8–16 bars before the sound ends
   (today: 8–32);
3. reject a candidate whose phrase boundary cuts through a sung line — the
   vocal level on both sides of the boundary must be low, or the boundary must
   sit inside a pause between lines.

#### In point

1. imported `realStart`, as today;
2. bar 1 of the incoming Intro;
3. otherwise the first phrase that passes the salience test, so the incoming
   still has something to say when the mix finishes.

#### Vocal constraint

Vocal-active windows come from the cached vocal levels: a window is vocal where
the level is at least a share of that track's peak (threshold to be tuned; 0.75 s
smoothing is already applied when the levels are produced).

```
overlap = [out.start, out.end] on A  ×  [in.start, in.end] on B
require: no t in overlap where A is vocal and B is vocal, with ~1 bar of margin
```

Ranked fallbacks, so it never both plays two vocals and refuses to mix:

1. an overlap-free pair of section boundaries, ≥ 8 bars;
2. the longest vocal gap, even if shorter than 8 bars;
3. a **Cut** at the gap instead of a blend;
4. with stems available later: duck or mute A's vocal stem for the overlap.

#### Open questions

- Is vocal level alone enough, or do we need a "sung line" segmentation? A
  backing vocal or ad-lib under an instrumental section would trip a plain
  threshold; `vocals.rs` smoothing helps but does not classify.
- Timing: vocal levels are computed by a background pass on loaded decks. The
  incoming track is only loaded when it is cued, so the plan may have to be
  recomputed when its vocals land (`refresh_plan` already re-runs on track
  changes; it would need a vocals-arrived trigger).
- Pop/R&B/logical-edit material may have no 8-bar instrumental window at all.
  Does the fallback chain above hold up, or does the DJ need to be told why the
  mix is short?
- Should the new length also shorten the maximum from 32 bars? The evidence
  (transitions peaking on 8-bar multiples, 8 and 16 the common phrase lengths)
  points at 8–16, but changing Phrases is out of scope here.

### Sources

Primary / peer reviewed:

- T. Kim, M. Choi, E. Sacks, Y.-H. Yang, J. Nam. *A Computational Analysis of
  Real-World DJ Mixes using Mix-to-Track Subsequence Alignment.* ISMIR 2020.
  <https://arxiv.org/abs/2008.10267>
- M. Zehren, M. Alunno, P. Bientinesi. *Automatic Detection of Cue Points for DJ
  Mixing.* ISMIR 2020. <https://arxiv.org/abs/2007.08411>
  (code: <https://github.com/MZehren/Automix>)
- G. Argüello, L. A. Lanzendörfer, R. Wattenhofer. *Cue Point Estimation using
  Object Detection.* ISMIR 2024. <https://arxiv.org/abs/2407.06823>

Product documentation:

- Algoriddim, *Automix* manual — <https://help.algoriddim.com/user-manual/djay-pro-windows/mixing/automix>
- Algoriddim, *TrackSense: Song Structure, Understood* — <https://www.algoriddim.com/tracksense>
- Pioneer DJ forum, rekordbox automix in/out points are the phrase INTRO and
  OUTRO segments — <https://forums.pioneerdj.com/hc/en-us/community/posts/360042592471-how-can-i-manage-the-automix-function>

Practice (secondary, for the vocal rule only):

- Crossfader, *How To Avoid a Clash of Vocals While Mixing*
- Icon DJ School, *Mix vocals like they are the lead instrument*
- DJKit, *DJing for Dummies, Part 12: the vocal clash*
