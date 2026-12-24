# Tasks

## 1. Phrase-aware Automix

- [x] 1.1 Mix plan: out point, in point, length from phrases and imported automix points, with fallbacks (unit tests on synthetic phrase lists)
- [x] 1.2 Phrases length in the Automix panel, phone remote and settings (index at the end; default for new installs)
- [x] 1.3 Bass swap centred on a phrase change
- [x] 1.4 Status line names the out point; overview shading follows the plan
- [ ] 1.4b Screenshot of the panel and shading
- [ ] 1.5 Listen test on the owner's Mac with real tracks (house, techno, ambient), against rekordbox's phrase mixing
- [x] 1.6 Whole-phrase mix lengths (8/16/24/32 bars) ending on the outgoing phrase grid
- [x] 1.7 Bar-aligned mix starts and incoming cues for every length and fallback, using the grid's meter
- [x] 1.8 Vocal-aware plan: instrumental tail/head, longest gap, shared-gap cut, stem-duck marker; ordinary plan when vocals do not overlap
- [x] 1.9 Measured phrase period/phase and meter-aware bars drive phrase cuts and the mix plan (with #1777/#1775)

## 2. Mixing by hand

- [ ] 2.1 Phrase countdown on the deck header (ticks `add-phrase-analysis` 1.5b too)
- [ ] 2.2 Phrase quantize size and armed PLAY that starts on the leader's next phrase (engine test)

## 3. Docs

- [x] 3.1 Update website/book/src/guide/automix.md
- [ ] 3.2 Update decks.md (Sync and quantize) with Phrase quantize
- [x] 3.3 Describe the phrase changes, bar-aligned starts and vocal-aware plan in automix.md / decks.md

## Workflow follow-up

- Archive the change once its PR is merged, so the main specs take its requirements.
