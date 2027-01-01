# Tasks

## 1. Build

- [x] 1.1 `opendj-timecode` crate: xwax decoder port, all timecodes, Kalman speed filter, generator, tests against xwax C
- [x] 1.2 Engine: per-deck timecode inputs, decode in the callback, position-following into the scratch path, Mixxx controls (behind a feature that openDJ Lite leaves out, since the decoder is GPL-3.0-only)
- [x] 1.3 Modes: absolute / relative / constant, needle drop, lead-in, cueing, needle-lift handling, passthrough
- [x] 1.4 UI: Settings › Audio › Vinyl with calibration and signal scope, deck mode badges
- [ ] 1.5 Hardware tuning: latency measurement, filter tuning
- [x] 1.7 Per-mixer channel presets (Settings › Audio › Vinyl › Set up for)
- [x] 1.6 Update the matching user guide page in website/docs/src/content/docs/guide
- [x] 1.8 Scratch-drift tests: strokes that end where they began, with the needle's level following the record's speed, and how far the deck is off afterwards in each mode
- [ ] 1.9 Relative mode keeps the sticker: heal the motion lost in scratches from the record's position, a needle skip of whole turns leaves the track where it is, a needle put down elsewhere still moves nothing
- [ ] 1.10 Set up by itself: find which timecode and 33 or 45 is on each deck, correct swapped or reversed cables, and say when an input is too loud (line on phono) or one side is weak
- [ ] 1.11 Wireless sources (MWM Phase): a signal that stops mid-track leaves the deck playing at the speed it had, with a message on the deck

## Workflow follow-up

- Archive the change once its PR is merged, so the main specs take its requirements.
