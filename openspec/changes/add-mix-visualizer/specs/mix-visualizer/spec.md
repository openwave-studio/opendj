# mix-visualizer Specification

## Purpose

A toggleable Mix view of the live mix: each deck as a stacked band of mix share, with recent mix to the left of a playhead, the coming mix to the right, per-track percents, and a beat tracker while two decks are heard.

## Requirements

### Requirement: Mix button
The top bar's view pill SHALL include a Mix segment beside WAVEFORMS. Mix SHALL show or hide the Mix Visualizer in the waveform band (setting `mix_visual_visible`). WAVEFORMS, FX, Stems, Grid, pads and jogs SHALL keep their own switches and shortcuts.

#### Scenario: Show Mix
- **WHEN** Mix is turned on in 2-Deck
- **THEN** the Mix Visualizer fills the waveform band and the large waveforms hide for as long as Mix is on

#### Scenario: Hide Mix
- **WHEN** Mix is turned off and WAVEFORMS is on
- **THEN** the large waveforms show again as they did

#### Scenario: Player and Prep
- **WHEN** the layout is Player or Prep
- **THEN** Mix is not offered and the Mix Visualizer does not show

#### Scenario: 4-Deck Grid
- **WHEN** Mix is turned on in 4-Deck Grid
- **THEN** the Mix Visualizer appears above the grid as an extra band (Grid decks keep their own waveforms) and is sized from leftover height so the library still fits

### Requirement: Stacked mix timeline
The visualizer SHALL draw on a solid black well. Each deck of the layout (two in 2-Deck / 2-Deck Basic, four in 4-Deck / 4-Deck Compact / 4-Deck Grid) SHALL be a horizontal band whose thickness is that deck's normalised share of the mix: channel fader × crossfader side × whether it plays (or a live source plays), normalised so the audible decks sum to 100%. A silent mix SHALL show 0% on every deck.

#### Scenario: Two decks equally up
- **WHEN** decks 1 and 2 play at full fader with the crossfader in the centre
- **THEN** each band is half the height and each percent reads 50%

#### Scenario: Crossfader left
- **WHEN** only the left-hand deck is heard
- **THEN** that deck reads 100% and the others 0%

### Requirement: Playhead, past and upcoming
A thin white vertical playhead with small inward triangles at the top and bottom SHALL sit at a fixed fraction of the width. Left of it SHALL show the recent mix in the decks' bright mix colours. Right of it SHALL show the same hues in deeper, quieter fills. While Automix is mixing or a mix is cued, the upcoming side SHALL interpolate toward the incoming deck. While mixing by hand, the upcoming side SHALL hold the current mix ahead.

#### Scenario: Automix mix
- **WHEN** Automix is halfway through a mix from deck 1 into deck 2
- **THEN** the upcoming side thickens deck 2's band toward 100% by the end of the mix

### Requirement: Liquid dividers
Where two audible bands meet, a solid black line about 2–3 px SHALL follow the boundary and undulate with the playing audio's level and beat. The outer top and bottom of the stack SHALL stay flush with the well. The motion SHALL be path geometry, not a new waveform shader, so frame time stays in line with the rest of the window.

#### Scenario: One deck only
- **WHEN** only one deck is heard
- **THEN** no divider is drawn and that deck fills the well

### Requirement: Per-track readout
Under the timeline, equally spaced columns SHALL show each deck of the layout: the mix percent in large bold type (the deck's mix colour above 0%, muted grey at 0%), the artist in bold, and the title in smaller dim type. Artist, title and meter text SHALL use the mix-vis playhead and zero tokens so they stay readable on the black well in Light mode.

#### Scenario: Empty deck
- **WHEN** a deck in the layout has no track
- **THEN** its column still shows and reads 0%

### Requirement: Beat tracker
When two or more decks have a mix share above 0% and a beatgrid meter, a row per such deck SHALL appear under the columns: the meter (`3/4`, `4/4`, … from the track's beats per bar, denominator 4), a thin line with that many dots, and a dot in the deck's mix colour travelling with that deck's beatgrid.

#### Scenario: One deck audible
- **WHEN** only one deck is heard
- **THEN** the beat tracker does not show

#### Scenario: Live decks with no meter
- **WHEN** two live sources are heard and neither has a beatgrid
- **THEN** the beat tracker does not show

### Requirement: Mix colours
Deck bands, percents above 0% and the travelling beat dots SHALL use rich, deep jewel tones on the black well (burnt amber, ocean teal, burgundy-rose, studio violet for decks 1–4), never neon yellow, cyan or pink. Upcoming fills SHALL be deeper, lower-luminance versions of the same hues. The tones SHALL be Theme tokens so Light mode and skins reach them.

#### Scenario: Tokens
- **WHEN** a skin sets `mix-vis-1`
- **THEN** deck 1's live band uses that colour

### Requirement: App-core math
Normalised mix share, percent rounding that sums to 100, the history ring, upcoming interpolation and beat-tracker phase SHALL live in `opendj-app-core`, with tests, and SHALL not live in the generated UI crate.
