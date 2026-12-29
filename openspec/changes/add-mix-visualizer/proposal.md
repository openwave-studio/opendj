# Proposal

Planned for: **v1.0**

## Why

A DJ mixing two or four decks can hear the blend but cannot see each track's share of the mix at a glance. The scrolling waveforms show each deck on its own lane; they do not show how the faders, the crossfader and Automix stack those decks into one mix, nor how that mix is about to change. A live stacked view of mix share, with the recent mix on one side of a playhead and the coming mix on the other, makes a transition readable in one look.

## What Changes

- A **Mix** segment in the top bar's view pill (beside WAVEFORMS) shows or hides a Mix Visualizer in the waveform band. The setting is kept (`mix_visual_visible`). WAVEFORMS, the FX bar, Stems, Grid, pads, jogs and their shortcuts stay as they are.
- The visualizer is a full-width stacked-area timeline on a solid black well: each loaded deck of the layout (two in 2-Deck, four in 4-Deck) is a horizontal band whose thickness is its normalised live share of the mix (volume, crossfader side and whether it plays), always summing to 100% while anything is heard.
- A thin white playhead with inward triangles splits **past** (bright jewel-tone fills of the recent mix) from **upcoming** (the same hues, deeper and quieter). Upcoming follows Automix's scheduled transition when Automix is mixing or a mix is cued; otherwise it holds the current mix ahead.
- Solid black liquid dividers between adjacent bands undulate with the playing decks' beat and level, without a new GPU waveform pass: path commands, as the instrument scope and Room EQ already draw.
- Under the timeline, a column per deck of the layout: the live mix percent in that deck's mix colour (muted grey at 0%), the artist, and the title.
- When two or more decks are audible, a beat row per audible deck shows its meter (`3/4`, `4/4`, …) and a coloured dot travelling the beatgrid.

Mix-share math, the history ring, upcoming interpolation and beat-tracker phase live in `opendj-app-core`, with unit tests, so the generated Slint crate does not own them.

## Out of Scope

- Replacing the scrolling waveforms, or a Mix mode of a waveform's own look menu.
- Mix share on the tablet app or the phone remote.
- A default keyboard shortcut, and a `[Group],key` for Mix (WAVEFORMS is the same: the Mix button and the `mix_visual_visible` setting are enough).
- Drawing the visualizer with a new wgpu shader.

## Capabilities

### New Capabilities

- `mix-visualizer`: the Mix view of the live mix.

### Modified Capabilities

- `app-layout`: the top bar's view pill gains Mix.

## Difficulty

**Medium: one PR.** The math is new and tested in `app-core`. The view is one Slint screen in the existing waveform band and a Mix button next to WAVEFORMS. No new crate or GPU renderer.
