# Plan: phrasing, beat detection and Automix

Recorded 2026-12-17. Next steps after the open phrase / grid / Automix pull
requests. This is a working plan, not an OpenSpec change: the remaining tasks
are still owned by `add-phrase-analysis`, `add-phrase-aware-automix` and
`improve-beatgrids`, or by the issues named below. Turn an item into its own
change when its scope is settled.

## Checklist (recommended order)

- [x] **#1776** — waveform draws bar lines and numbers from the grid meter;
      smallest item, finishes the odd-meter pipeline, no new tuning data needed.
      Acceptance: 4/4 pixel-identical, before/after renders on odd-meter tracks,
      `frame_bench` shows no regression. Implemented in PR #1780 (stacked on
      #1775 and #1701, awaiting merge).
- [x] **#1752** — measure phrasing on real material once #1751 lands:
      spot-check the nine neutral recordings; no audio, annotations, titles or
      IDs committed. Results are in the Done section.
- [x] **#1719** — run the local-only Raveform benchmark; no audio,
      annotations, titles or IDs committed. Results are in the Done section.
- [x] **#1692 layer 3 — measured phrase period** — measured from boundary
      events on 28/35 Raveform tracks (was 5/35), with the 8/16 fallback when
      no period stands out; Raveform gate rerun and recorded in the Done
      section.
- [x] **Beat-grid baseline (#1175 / #1176)** — finished as the new
      `beat-bench` crate replacing the old open PR #1176; results are in the
      Done section. Any grid work after it (cross-grid agreement drives
      phrase cuts) gets its own beat-bench before/after numbers first.
- [ ] **#1757** — edit phrase sections from the overview and set hot cues from
      sections; user-visible correction path, feeds Automix and Smart Cues.
- [x] **Phrase quantize / armed PLAY** (`add-phrase-aware-automix` 2.2) —
      engine test, SYNC popover, deck header blinking state, user guide;
      shipped as PR #1781 (Part of #425).
- [x] **#1692 layers 1–2 — aligned fallbacks and vocal-aware in/out** —
      covered by #1778 (in flight, with #1697/#1698); improves Automix mix
      points rather than phrase-boundary F1.
- [ ] **#1692 layer 5 / #1495 — structure labels and song sections** —
      decide on the fifteen-kind plan PR #1496 only after the measurement
      loop; implement the section kinds/families, vocal share and Trim.
- [ ] **Re-run the Raveform gate after #1692 layer 5** — estimated phase and
      `--phase 0`, same 35-track command, results in the plan and issue.
- [x] Verify `add-phrase-analysis` 1.5b and `add-phrase-aware-automix` 2.1
      countdown tasks against `beat_counter.rs` / `deck_header.slint`; tick or
      close them.
- [ ] When an item starts, move its steps into its owning change's `tasks.md`
      (or a new change's) and tick them there in the same PR that ships them.

## Already in flight

- **#1775** — grid meter and odd-meter bars (`BeatGrid::beats_per_bar`, meter
  inference, cache compatibility).
- **#1777** — phrase phase and measured period, cuts on boundary evidence
  (Fixes #1695, #1696, #1750, #1751; Part of #1692). Stacked on #1775.
- **#1778** — phrase-aware Automix: whole-phrase lengths, vocal-aware plans,
  bar-aligned starts and incoming cues, meter-aware bars (Fixes #1697, #1698;
  Part of #1692). Stacked on #1777 and #1775.
- **#1722** — grid starts after a pickup; **#1773** — exact 200 fps beat-phase
  frames and kick guard; **#1772** — keep a pending seek when beat sync snaps.
- **#1781** — Phrase quantize size and armed PLAY (`add-phrase-aware-automix`
  2.2; Part of #425): Phrase is `quantize_beats` 0 in the SYNC and pads
  popovers; PLAY on a paused synced deck arms until the leader's next phrase
  change (8-bar grid fallback), starts in phase, and cancels on PLAY/CUE,
  sync/quantize changes, leader stop or any manual move. Adds `play_armed` for
  the header chip, fast-blinking PLAY and phone remote; the loader detects
  phrases on analysed tracks and grid edits. Ticked 2.1, 2.2, 3.2 and 1.5b;
  docs `guide/decks.md` and `supported-controls.txt`.
- **#1780** — waveform bar lines, numbering and bar spacing follow the grid
  meter (`Fixes #1776`). Stacked on #1775 and #1701 (phrase-bench gallery).

Phrase countdown already appears in the deck header through
`crates/app/src/beat_counter.rs` and `crates/app/ui/deck_header.slint`; check
`add-phrase-analysis` 1.5b and `add-phrase-aware-automix` 2.1 before treating
the countdown as unbuilt. Both are now verified and ticked.

## Open gaps

1. **Edit phrase sections and set hot cues from sections (#1757).**
   Right-click a section on the overview to move a start, split, remove, change
   the label or reset to detected; save the edits as the DJ's own phrases so
   overview, Automix and Smart Cues use them and re-analysis keeps them. Also
   set one hot cue per section, replacing earlier section cues and moving other
   cues on needed pads to memory cues. Library action for selected tracks.
   Overlaps Smart Cues (#1387); touches app UI.

2. **Measure before tuning more.**
   - **#1752** (done) phrasing spot-check on the nine neutral recordings after
     #1750–#1751; it closed the phrasing check tracked in #1725 (5/4 internal
     beats and 7/8 downbeats confirmed; phrase cuts follow the sections).
     Results are in the Done section.
   - **#1719** (done) local-only Raveform benchmark for phrase cuts, with no
     data or audio committed; results are in the Done section.
   - **#1175 / #1176** `beat-bench` for beat-grid before/after numbers, if
     grid work continues. It is an existing old open PR, not a new crate.
   Do not retune phrase weights without these baselines. A visual check is
   useful; `phrase-bench`'s `render_waveforms` gallery already covers bar
   meters, so extend it rather than adding a second viewer unless interactive
   audio playback or a reference-grid overlay is needed.

   What the #1719 Raveform baseline says to do next, in order:
   - **#1692 layer 3 — measured phrase period** (done) replaced the 8/16
     fallback with a period measured from boundary events; the Raveform gate
     was rerun (estimated phase and `--phase 0`) and results are in the Done
     section.
   - **#1692 layer 5 / #1495 — structure labels and song sections** next:
     fifteen section kinds with families, vocal share and Trim target the
     labels score (68%) and section agreement more than raw boundary F1;
     larger change, only after the measurement loop.
   - **Beat-grid work after #1175/#1176**: cross-grid agreement is 88% on
     Raveform, so grid differences still move cuts; grid changes get their
     own beat-bench before/after numbers first.
   - **#1757 — edit sections and set hot cues from sections**: the practical
     correction path for real misses; does not train the detector on this set.
   - **#1692 layers 1–2 — aligned fallbacks and vocal-aware in/out** mainly
     improve Automix mix points, not phrase-boundary F1.

   What the #1719 numbers suggest about the gap: F1@1 (67%) is only slightly
   above F1@4 (71%), so most misses are missed, extra or structurally
   different cuts rather than cuts one or two bars off. Forcing phase 0
   raises on-4-bar/on-8-bar shares to 100%/81% but lowers F1@1 to 58%, so
   hard-locking to the 4-bar grid is not the fix. Outro start error is 2 bars
   against 0 for intro end, so outro placement may be a separate follow-up
   area. Labels at 68% point at the label vocabulary/families (#1495), not
   just boundary placement. Re-run the same command after each layer, file
   detector follow-ups only where the detector genuinely misses, and never
   tune weights to this set.

3. **Structure labels and song sections (#1495, plan PR #1496).**
   The layer-5 direction: fifteen section kinds in song and energy families
   plus Trim, vocal share picking the family, rename-by-right-click, imports
   mapped to the closest kind. Larger detector change; only after the
   measurement loop in item 2.

## Done

- **Beat-grid baseline (#1175 / #1176).** Added the `beat-bench` dev crate
  (`crates/beat-bench`, replacing the old open PR #1176): 15 rendered
  Groove Box test tracks with exact beats and bar 1, `--dir` audio with
  `.beats` files, and `fetch-gtzan.sh` for 30 GTZAN excerpts at pinned
  revisions (audio stays outside the repository). Each track is scored with
  the Standard grid and Beat This!: tempo (right within 4 %, half/double or
  related, wrong), beat and bar-line F1 at 70 ms, bar 1 offset in beats,
  CMLt/AMLt continuity, and Beat This!'s raw beat/downbeat F1 before the fit.

  Decisions: bar lines and the bar 1 offset follow the grid's inferred meter
  (`BeatGrid::beats_per_bar`), not fixed four-beat bars; the offset is signed
  (positive means the grid's bars are later) and wraps to the nearest bar
  line, and the summary counts bar 1 right only when offset 0 covers over
  half the bars; `beatthis::refine_with_beats` returns the network's beats
  and downbeats before phase checks and the fit because `Analysis.downbeats`
  now holds the downbeats aligned to the fitted grid. Tests: 6 unit tests (3
  metrics, meter-aware bar lines, signed bar offset and pickup positions in
  written `.beats`).

  Baseline on this branch (engine with #1775/#1777), run with
  `cargo run --release -p beat-bench -- --dir ~/beat-bench/gtzan` after
  `crates/beat-bench/fetch-gtzan.sh ~/beat-bench/gtzan`:

  | Set / mode | Tempo right | Bar 1 right | Beat F1 | Bar F1 | CMLt | AMLt |
  | --- | ---: | ---: | ---: | ---: | ---: | ---: |
  | Rendered, Standard | 11/15 | 8/15 | 0.74 | 0.58 | 0.67 | 0.79 |
  | Rendered, Beat This! | 14/15 | 11/15 | 0.94 | 0.62 | 0.90 | 0.97 |
  | GTZAN, Standard | 15/30 | 6/30 | 0.50 | 0.18 | 0.38 | 0.62 |
  | GTZAN, Beat This! | 24/30 | 22/30 | 0.82 | 0.71 | 0.74 | 0.93 |

  Beat This!'s raw network beats/downbeats average 0.85/0.66 F1 on rendered
  tracks and 0.85/0.74 on GTZAN. The in-flight #1775 meter inference reads two
  beats per bar on several rendered 4/4 tracks (and five on
  `psytrance-145`), which lowers rendered Beat This! bar F1 and bar 1 right
  despite strong beat F1; recorded as the new baseline, not tuned. No audio,
  annotations, titles or track IDs were committed. Documents changed:
  `Cargo.toml`, `Cargo.lock`, `crates/beat-bench/Cargo.toml`,
  `crates/beat-bench/src/main.rs`, `crates/beat-bench/src/metrics.rs`,
  `crates/beat-bench/src/render.rs`, `crates/beat-bench/fetch-gtzan.sh`,
  `crates/engine/src/beatthis.rs` and this plan.

- **Measured phrase period from boundary events (#1692 layer 3).**
  `phrases::period_estimate` no longer requires a measured period's phase to
  cover a majority of boundary events: that gate rejected strong recurrence
  when fills or extra changes outnumbered real boundaries. A candidate still
  needs at least three boundary events on one phase and lag correlation at
  least `PERIOD_SCORE`; the shorter period now wins a near tie within 10%
  (`PERIOD_NEAR` 0.98 -> 0.90), and only a divisor of the strongest period
  can win that tie, so a 32-bar harmonic no longer replaces its 16-bar base
  period and an unrelated one-bar-off period cannot win either. No phrase
  weights were retuned; the 8/16-bar prior remains the explicit fallback when
  no candidate stands out. Added the regression test
  `period_ignores_scattered_extra_changes_and_harmonics` (16-bar sections
  with a swell inside each and a 128-bar track where the 32-bar harmonic
  repeats) and `many_irregular_changes_have_no_period`; the 12-bar/8-bar/
  no-period tests already cover the layer-3 acceptance fixtures.

  Raveform gate rerun on the same 35 matched tracks (278 reference cuts),
  `current` method; nothing tuned to the set:

  | Phase | F1@0 | P@1 | R@1 | F1@1 | F1@4 | sect.F1@1 | Labels | on4% | on8% | intro± | outro± | two-grids within 1 bar |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
  | estimated before | 65% | 67% | 67% | 67% | 71% | 61% | 68% | 78% | 63% | 0.0 | 2.0 | 254/288 (88%), Beat This! 283 cuts |
  | estimated after | 62% | 69% | 62% | 65% | 71% | 62% | 69% | 75% | 61% | 0.0 | 2.0 | 232/276 (84%), Beat This! 273 cuts |
  | forced 0 before | 56% | 62% | 55% | 58% | 71% | 54% | 68% | 100% | 81% | 0.0 | 4.0 | 223/264 (84%), Beat This! 263 cuts |
  | forced 0 after | 48% | 59% | 43% | 49% | 62% | 49% | 66% | 100% | 97% | 2.0 | 5.0 | 179/222 (81%), Beat This! 227 cuts |

  Measured phrase periods rose from 5/35 tracks to 28/35 (8 bars x11, 16 bars
  x11, 32 bars x4, 24 bars x2; fallback 30/35 -> 7/35). Applying them moves
  the cut fit: estimated F1@1 67% -> 65% and two-grid agreement 254/288 ->
  232/276; forced-phase 0 falls 58% -> 49% and two-grid 223/264 -> 179/222
  because a measured period now pins the bar grid tighter than the old 4-bar
  fallback did (on-8-bar 81% -> 97%). These are recorded, not retuned; no
  detector follow-up was filed from this gate. No audio, annotations, titles
  or IDs were committed. Reproduce with
  `OPENDJ_MODELS=~/.opendj-models cargo run --profile fast -p phrase-bench -- --raveform ~/raveform --dir ~/raveform/audio --both-grids`
  and add `--phase 0`. Documents changed:
  `crates/engine/src/phrases.rs`,
  `openspec/changes/add-phrase-analysis/tasks.md`,
  `openspec/changes/add-phrase-analysis/specs/track-analysis/spec.md`
  and this plan.

- **Raveform phrase-cut benchmark (#1719, Part of #1691).** Added
  `phrase-bench --raveform RAVEFORM --dir AUDIO_DIR` to read Raveform
  directly from a local folder (no sidecars written): local audio files are
  matched by Raveform track ID in their filename, labels map to the bench
  families (`intro`/`altintro` -> Intro, `buildup` -> Up, `drop` -> Chorus,
  `breakdown`/`bridge`/`cooldown` -> Down, `outro`/`altoutro` -> Outro; the
  trailing `end` marker is skipped), neighbouring same-family sections merge
  for intro/outro edges, and section starts count bars on a beat grid built
  from Raveform's annotated downbeats. Raveform's dataset is CC BY 4.0 (paper
  and Hugging Face card); annotations stayed under `~/raveform` and local
  audio was downloaded from Raveform's linked tracks under
  `~/raveform/audio`, both outside the repository. No annotations, sidecars,
  audio, titles or track IDs were committed, attached or uploaded.

  Reproduce with
  `cargo run --release -p phrase-bench -- --raveform ~/raveform --dir ~/raveform/audio --both-grids`
  and add `--phase 0` for the forced phase; the local private folder runs
  with `--dir ~/music --both-grids` and `--phase 0`. On the 35 matched
  Raveform tracks (278 reference cuts), `current`:

  | Phase | F1@0 | P@1 | R@1 | F1@1 | F1@4 | sect.F1@1 | Labels | on4% | on8% | intro± | outro± | two-grids within 1 bar |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
  | estimated | 65% | 67% | 67% | 67% | 71% | 61% | 68% | 78% | 63% | 0.0 | 2.0 | 254/288 (88%), Beat This! 283 cuts |
  | forced 0 | 56% | 62% | 55% | 58% | 71% | 54% | 68% | 100% | 81% | 0.0 | 4.0 | 223/264 (84%), Beat This! 263 cuts |

  Forced phase 0 lifts the 4/8-bar shares (100%/81%) but lowers boundary
  F1@0/@1 (@1 58% vs 67%), so the estimated phase stays the default and no
  detector weights were retuned. The local private folder present (17 tracks;
  the older ten-track folder has since grown) has no reference sidecars, so
  only alignment and cross-grid numbers apply: estimated phase `current` on
  4-bar 86/139 (62%) and 8-bar 35/139 (25%), two-grids 118/142 (83%); forced
  phase 0 on 4-bar 121/121 (100%) and 8-bar 56/121 (46%), two-grids 102/117
  (87%). No follow-up detector fix was filed from this baseline; the planned
  improvements and readings of these numbers are under Open gaps item 2.
  Documents changed: `crates/phrase-bench/src/main.rs`,
  `crates/phrase-bench/Cargo.toml`, `Cargo.lock` and this plan.

- **Phrasing spot-check and aggregate (#1752).** Re-ran `phrase-bench`,
  `odd_meter_check` and `render_waveforms` (the latter two from #1701/#1780)
  on the nine private neutral recordings (four steady 5/4, three steady
  seven-beat, two mixed-meter) on the #1777 detector. Phrase period stayed
  `none (8/16 fallback)` on 9/9 before and after; interior cuts changed on
  all nine (32 -> 44, all on bar lines):

  | Group | Phrase period before -> after | Interior cuts before -> after | On 4-bar | On 8-bar |
  |---|---|---|---|---|
  | steady 5/4 | none x4 -> none x4 | 16 -> 21 | 10/16 (62%) -> 8/21 (38%) | 3/16 (19%) -> 2/21 (10%) |
  | steady seven-beat | none x3 -> none x3 | 9 -> 14 | 0/9 -> 0/14 | 0/9 -> 0/14 |
  | mixed-meter | none x2 -> none x2 | 7 -> 9 | 0/7 -> 2/9 (22%) | 0/7 -> 0/9 |
  | all nine | none 9/9 -> none 9/9 | 32 -> 44 | 10/32 (31%) -> 10/44 (23%) | 3/32 (9%) -> 2/44 (5%) |

  On the nine recordings the corrected grids measure: steady 5/4 all 5
  beats/bar (on-grid median 76%, beat offset 15 ms, 100% downbeats on one
  phase, unsure 1/4); steady seven-beat all 7 (91%, 12 ms, 100%, unsure
  0/3); mixed-meter 7 and 12 (52%, 52 ms, 100%, unsure 1/2). Synthetic
  fixtures still infer 5/4 and 7/8 as 5 and 7 beats per bar with 0 ms beat
  offset, one downbeat phase, no duplicates, unsure false and an 8-bar
  measured phrase period. The spot-check on the neutral worksheet confirmed
  5/4 internal beat alignment and preserved 7/8 downbeats; phrase cuts follow
  the actual sections, including the mixed-meter boundary one bar off the
  4-bar phase. The lower on-4-bar share is expected: the old hard-locked 4-bar
  phase put cuts on four-bar lines without matching the sections, while the
  new cuts follow boundary evidence and stay on bar lines. Aggregate recorded
  on #1692; the private spot-check page and gallery are transient, under
  `/tmp/odd-meter-check`, and no audio, annotations, titles or IDs are
  committed. Documents changed: this plan only (docs-only; no crate checks).

- **Phrase quantize and armed PLAY (#1781, Part of #425).** Phrase is a new
  quantize size (`quantize_beats` 0) in the SYNC and pads popovers; cues, loops
  and jumps treat it as a bar. With quantize on and Phrase picked, PLAY on a
  paused synced deck arms it until the leader's next phrase change (or the
  leader grid's next 8-bar line when it has no phrases), then starts it in
  phase. PLAY, CUE, leaving sync, changing quantize/size, stopping the leader,
  seeking/hot cues/jog/scrub/reverse, or loading/analysing/grid-editing the
  track cancels it. Adds `play_armed` for the deck header chip, fast-blinking
  PLAY, PlayButton tooltip and phone remote armed state; controller LEDs keep
  the paused blink.
  Decisions: `quantize_beats` 0 means Phrase; the loader detects phrases on
  analysed tracks and grid edits so the audio thread reads starts from the
  loaded track; the armed start happens on the buffer where the leader reaches
  the target beat, phase-locked by `land_in_phase` (same granularity as pending
  quantized hot cues).
  Documents changed: `website/docs/src/content/docs/guide/decks.md`,
  `website/docs/supported-controls.txt`,
  `openspec/changes/add-phrase-aware-automix/tasks.md` (2.1, 2.2, 3.2),
  `openspec/changes/add-phrase-analysis/tasks.md` (1.5b).

- **Waveform bars follow the grid meter (#1776, PR #1780).** `GridSection`
  carries `beats_per_bar` and `Params` packs a per-section `grid_meter` uniform;
  invalid or unknown meters become whole beats in 1..=16, else 4 (matching
  `Track::beats_per_bar`). Shader bar lines, bar numbering and bar spacing use
  the section's meter, leaving 4/4 arithmetic unchanged. Tests cover 7- and
  5-beat bars and numbers, unknown/invalid fallback, non-zero first bar and a
  meter change between sections; `render_waveforms` uses
  `Track::beats_per_bar()` / `Track::first_bar_beat()` and shows beats/bar in
  the gallery metadata. App wiring: `beat_counter.rs`, `deck_display.rs`,
  `live_trace.rs`, `main.rs` and `browser/cues.rs`. Docs: `guide/music.md`,
  `guide/decks.md`, `CONTRIBUTING.md`, `CLAUDE.md`. Waiting on #1775 and #1701
  to merge.

## Working rules

- One change per PR. Link its issue (`Fixes #N` / `Part of #N`) and set the
  milestone from `openspec/roadmap.md`; technical wording only.
- Tick shipped steps in the owning change's `tasks.md` in the same PR. Do not
  write progress in `roadmap.md`.
- Keep new work out of `crates/app` and `crates/ui` when possible: the Slint
  UI crate needs about 16.5 GB to build. Use `cargo check -p <crate>` while
  iterating and the `fast` profile for the app.
- Never commit private audio, annotations, track titles or track IDs; Raveform
  data and derived sidecars stay outside the repository.
