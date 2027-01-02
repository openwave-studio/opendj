# Tasks

## 1. Names

- [ ] 1.1 `PhraseKind::Groove` and `PhraseKind::Instrumental` in the engine, with names, colours and every match that reads a kind (deck display, beat counter, remote, tablet, OSC, waveform, Smart Cues, Automix)
- [ ] 1.2 Label rule: Drop only for the first full section after a Build or Breakdown; other full sections are Groove; a track without a lift keeps its strongest section as Drop
- [ ] 1.3 Song or dance from the music: vocal sections keep Verse and Chorus; no steady beat gives Instrumental
- [ ] 1.4 Exports and phrase search map the new kinds (Groove and Instrumental as rekordbox Verse)

## 2. Breakdown then Build

- [ ] 2.1 Split a quiet run of 16+ bars before a Drop into Breakdown and Build on the 8-bar line when the halves differ
- [ ] 2.2 Unit tests on made-up bar levels: 8 + 8 split kept, plain 16-bar Build kept whole

## 3. Checks

- [ ] 3.1 phrase-bench maps Groove to rekordbox Verse and djay Groove; before and after numbers on the Raveform set and the checked dance tracks (4 Time: bars 105 and 129 found, labels above 33%)
- [ ] 3.2 User guide: the phrase names and what each means
