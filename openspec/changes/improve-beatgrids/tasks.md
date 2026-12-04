# Tasks

## 1. Research

- [x] 1.1 Compare djay Pro, rekordbox, Serato, Traktor and VirtualDJ grids and editing; compare open detectors (licence, accuracy, speed, size) on a labelled benchmark from a test collection; write the recommendation

## 2. Detection

- [x] 2.1 Build the chosen detector; better downbeats; dynamic sections only where needed; unsure mark

## 3. Saving and editing

- [x] 3.1 Saved grids: lock, source shown, back to analysed; file tags if the research says so
- [ ] 3.2 Grid edit mode on the waveform with undo; screenshot
- [x] 3.3 Update the matching user guide page in website/book/src/guide

## 4. Grid modes and tempo labels

- [x] 4.1 Grid mode per track (Auto, Fixed, Flexible): detected beats kept in the analysis cache so a mode change re-fits without analysing again; mode saved per track; Settings › Analysis › Grids default; mode switch in Edit Grid and the grid menu; track right-click › Grid for a selection; `grid:` search
- [x] 4.2 BPM labels on the big waveforms where the tempo changes (whole BPM, only when it changes, 16 bars apart; every anchor in edit mode), ticks on the overview, merged with a phrase flag on the same beat; WAVE menu BPM labels On/Off
- [x] 4.3 No steady beat: tracks whose beats miss any steady grid are marked (cutoff checked against a 480-track library compared with another app's tempos); "no beat" in the lists (sorted as one group, out of tempo searches); a faint grid to quantize to, no tempo and no sync on the deck; Track Info and the prep checklist say so; `is:nobeat`; track right-click › Grid sets or clears it, and analysis keeps the DJ's word

## Workflow follow-up

- Archive the change once its PR is merged, so the main specs take its requirements.
