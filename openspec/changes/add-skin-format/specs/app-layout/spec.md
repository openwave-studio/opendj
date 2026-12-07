## ADDED Requirements

### Requirement: Skins
openDJ SHALL load skins from its data folder's `Skins/` folder, as folders or `.opendjskin` zips, each with a `skin.toml` manifest naming an id, name, version, licence, skin API version, base (Dark or Light) and one or more scheme files. A scheme SHALL start from Dark or Light and MAY override any Theme colour or control style value by name; values it leaves out SHALL keep the base value and unknown names SHALL be reported without failing. Settings SHALL offer each skin and scheme found next to Dark, Light and Match system, SHALL save the choice, and SHALL offer a copy of the current look as a new skin with every value in it. A changed skin SHALL take effect when the window regains focus, without a restart. Text whose contrast against its background falls under 4.5:1 SHALL be named in Settings and by `opendj skin validate`. Skins SHALL NOT run code. The large waveforms SHALL keep their own colour setting.

#### Scenario: A DJ's skin
- **WHEN** the DJ saves `Skins/Sunset/skin.toml` with `base = "dark"` and a scheme with a new accent and panel colour, then picks Sunset in Settings › Layouts
- **THEN** the accent changes on every pill, power button, knob arc and menu at once, the panels change, everything else stays Dark, and openDJ opens in Sunset next time

#### Scenario: Editing while open
- **WHEN** the DJ edits the active scheme in a text editor and switches back to openDJ
- **THEN** the new colours show without a restart

#### Scenario: Checking a skin
- **WHEN** the DJ runs `opendj skin validate Sunset` on a skin with a misspelt token and text under 4.5:1
- **THEN** it prints each problem with its file and line, exits 0 because both are warnings, and Settings shows the same warnings while the skin still applies

#### Scenario: Missing skin
- **WHEN** the saved skin has been removed from `Skins/`
- **THEN** openDJ opens in the skin's base, Dark or Light
