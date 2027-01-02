# Tasks

## 1. Benchmark first

- [ ] 1.1 phrase-bench maps rekordbox Verse and djay Groove to today's Chorus as the baseline (then to Groove once it exists); numbers on the Raveform set and the checked dance tracks kept outside the repo

## 2. One list of names

- [ ] 2.1 One source of phrase kind names and colours in the engine that Smart Cues, the beat counter and the waveform read (no behaviour change)
- [ ] 2.2 `PhraseKind::Groove`: name, colour (Chorus gets a new one, with a mockup), shader colour and label slot, Smart Cues "All in", beat counter, remote, tablet, OSC (guide notes the new name); app build and frame_bench

## 3. Drop only after a lift (after #1777)

- [ ] 3.1 Label rule: Drop for the first full section after a Build or Breakdown, Groove for the rest; a track without a lift keeps its strongest section as Drop; song or dance from kick steadiness and the repeat test
- [ ] 3.2 Cut a long full section 16 bars after a lift into Drop then Groove; unit test on made-up bar levels
- [ ] 3.3 Before and after phrase-bench numbers in the PR

## 4. Breakdown then Build (after #1777)

- [ ] 4.1 Split a quiet run of 16+ bars before a Drop into Breakdown and Build on the 8-bar line when the halves differ; unit tests (8 + 8 split kept, plain 16-bar Build kept whole); before and after numbers

## 5. Docs

- [ ] 5.1 User guide: the phrase names and what each means; `has:` phrase search (add-phrase-analysis 1.6) takes Groove too
