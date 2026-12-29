# Tasks

## 1. Mix math in app-core

- [x] 1.1 Normalise per-deck levels to mix shares that sum to 1 while anything is heard, and to 0 when silent; round percents so they sum to 100
- [x] 1.2 History ring of mix shares, sampled in time, with the playhead a fixed fraction of the timeline
- [x] 1.3 Upcoming interpolation: Automix mix and cued mix toward the incoming deck; hold the current mix when mixing by hand
- [x] 1.4 Beat-tracker phase on a deck's beatgrid and meter; liquid divider offsets from level and beat
- [x] 1.5 Unit tests for share normalisation, percent rounding, timeline sampling, preview interpolation and beat phase

## 2. Mix view

- [x] 2.1 Theme tokens for the four live fills, their upcoming fills and the percent/beat inks (jewel tones on black)
- [x] 2.2 Mix Visualizer in the waveform band: stacked-area paths, white playhead with triangles, readout columns, beat rows
- [x] 2.3 Mix button in the top bar's view pill; setting `mix_visual_visible`; 2-Deck and 4-Deck; hidden in Player and Prep
- [x] 2.4 Wire mixer, Automix schedule and beatgrids into the view each frame while Mix is shown

## 3. Docs

- [x] 3.1 Guide: Mix in the layouts page
- [x] 3.2 app-layout spec delta: Mix in the view pill beside WAVEFORMS
