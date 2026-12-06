# Tasks

## 1. Engine

- [x] 1.1 Guitar source on the instrument slot: Instrument input summed to mono, drive, noise gate, output level, out in stereo through the deck's scope and effects
- [x] 1.2 Amp block: `.nam` captures through `nam-rs`, loaded off the audio thread, resampled when the rates differ
- [x] 1.3 Cab block: impulse response by partitioned FFT convolution, off when the capture includes a cab
- [x] 1.4 Tuner (note and cents, mute while tuning) and the latency readout

## 2. App

- [ ] 2.1 Guitar in the Jam list; the input picked as for a hardware synth
- [ ] 2.2 Deck controls for the guitar after mockups; load a capture and an impulse response, kept between sessions
- [ ] 2.3 Docs page for playing a guitar through openDJ
