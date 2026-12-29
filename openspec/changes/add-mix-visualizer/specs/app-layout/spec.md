## MODIFIED Requirements

### Requirement: Top bar
The top bar SHALL hold the layout menu, WAVEFORMS, Mix, MIC, REC and MASTER (which opens the levels and Ableton Link), at 52 px high, with macOS's title bar hidden into it. Mix SHALL sit in the view pill beside WAVEFORMS and SHALL show or hide the Mix Visualizer (`mix_visual_visible`). Mix SHALL not be offered in Player or Prep.

#### Scenario: REC lights
- **WHEN** a recording runs
- **THEN** REC is lit until the recording stops

#### Scenario: Mix in the view pill
- **WHEN** the layout is 2-Deck, 2-Deck Basic, 4-Deck, 4-Deck Compact or 4-Deck Grid
- **THEN** the view pill includes Mix beside WAVEFORMS
