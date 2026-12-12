## ADDED Requirements

### Requirement: Skin shapes
A skin SHALL be able to give panels, buttons, pills and pads their own shapes with SVG frames and faces stretched in nine slices, name colours in its SVGs by token so they follow the scheme showing, and place a deck's existing controls freely on a deck canvas from a layout file. Anything a skin leaves out SHALL keep openDJ's own look. Shapes SHALL be data only (TOML and checked SVG), and safe start SHALL skip them.

#### Scenario: A knob face follows the scheme
- **WHEN** a skin's knob face fills its body with `var(--raised)` and the DJ switches from a dark scheme to the skin's light scheme
- **THEN** the knobs redraw in the light scheme's raised colour without another file

#### Scenario: A bevelled button
- **WHEN** a skin has `buttons/button.svg` and `buttons/button-on.svg` with `data-slice` borders
- **THEN** every plain button draws that art at its own size with crisp corners, switches to the "on" art while lit, and keeps its label and icon on top

#### Scenario: A canvas deck
- **WHEN** the layout showing has a `[deck.canvas]` that places `jog`, `play` and `cue` on a background image
- **THEN** each deck draws those controls at their positions, scaled to the deck, mirrored on the right-hand deck, and they work as usual

#### Scenario: An unknown part
- **WHEN** a canvas places a part `crossfader` that a deck doesn't have
- **THEN** the layout still loads without it, and `opendj skin validate` names the file and line
