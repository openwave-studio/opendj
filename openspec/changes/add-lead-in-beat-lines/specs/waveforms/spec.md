## ADDED Requirements

### Requirement: Beat lines before a pickup
Settings › Appearance › Waveform SHALL offer "Grid before first beat": Full, Dimmed or Hidden, Dimmed at first, saved. On a track whose beat grid starts after a pickup, the large scrolling waveform SHALL draw the beat lines, bar lines and bar numbers before the grid's first beat in full for Full, at about a third of their strength for Dimmed, and not at all for Hidden, and SHALL draw every line from the first beat on in full. A track whose grid runs back to its start, a live deck, and a grid being edited SHALL draw every line in full whatever the choice.

#### Scenario: Pickup track, Dimmed
- **WHEN** a track opens with a quiet pickup, its grid starts at 0.75 s, and the row is Dimmed
- **THEN** the beat and bar lines before 0.75 s draw faintly and those from 0.75 s draw as usual

#### Scenario: Cue in the lead-in
- **WHEN** the DJ sets a cue 16 beats before such a track's first beat
- **THEN** the dimmed bar lines still show where the bars fall around the cue

#### Scenario: Editing the grid
- **WHEN** the DJ edits that track's grid
- **THEN** every line draws in full until editing ends

#### Scenario: Track without a pickup
- **WHEN** a track's grid runs back to the start of the track
- **THEN** every line draws in full whatever the row says
