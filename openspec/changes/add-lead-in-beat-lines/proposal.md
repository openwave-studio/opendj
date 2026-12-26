# Proposal

Planned for: **v0.9.9 · More test releases before 1.0** (a user request after mockups, issue #1921, 2026-12-26)

## Why

Since #1722, a track that opens with a quiet pickup gets a beat grid that starts at the first beat of the music (`BeatGrid::start`). The large waveform still draws the beat and bar lines before that beat exactly like the rest, so nothing shows where the music's grid starts. Hiding them was tried in #1722 and dropped: DJs set cue points and loops in a lead-in, often 16 beats before bar 1, and need the lines there.

## What Changes

- **Settings › Appearance › Waveform gets a "Grid before first beat" row: Full, Dimmed or Hidden.** Dimmed is the default.
- **Dimmed** draws the beat lines, bar lines and bar numbers before a pickup track's first beat at about a third of their strength. **Full** draws them like the rest, as today; **Hidden** leaves them out.
- Only tracks whose grid starts after a pickup change. Every other track, a live deck and a grid being edited draw every line in full.
- The user guide's waveform section explains the row.

Mockups (real renders of the waveform shader): `/mnt/project-files/waveform-drawing/lead-in-lines-options.png` in the project files; the dimmed look was picked.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `waveforms`: lines before a pickup's first beat, Full, Dimmed or Hidden

## Out of Scope

- Dimming the waveform itself, or the overview: the overview draws no beat lines.
- Moving bar 1 or the bar numbers: they keep counting as today.
- A per-deck choice.

## Difficulty

**Small: one PR.**
- The waveform crate: a lead-in strength per view, applied to the beat lines and bar numbers in the shader.
- The setting and its row in the app; the deck view passes the track's grid start.

## Performance

One comparison and one multiply per pixel that draws a beat line or digit; no change to frame time.
