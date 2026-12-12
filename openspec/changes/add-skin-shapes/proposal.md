# Proposal

Planned for: **v0.9.9**. A user request after a community skin (Vector Bay) used every part of layers 1-4, issue #1650, 2026-12-12. Layer 5 of the skin format in add-skin-format's design, done as data instead of `.slint` widgets.

## Why

Skins can recolour openDJ, swap icons, five control faces and the fonts, and rearrange bands (add-skin-format, add-skin-assets, add-skin-layouts). They can't change the shape of anything. Panels, cards, buttons, pills and pads are always openDJ's rounded rectangles, and a deck's parts always sit in the same rows. A skin that wants bevelled flight-instrument buttons, curved deck panels or a round deck can only hint at it with colours. Faces also have fixed colours, so a skin's knobs look the same on every scheme, Light included.

## What Changes

- **Faces follow the scheme.** Face and frame SVGs can name colours by token (`var(--panel)`, `var(--accent)`, `var(--deck)`), filled in from the scheme showing. One knob file then works on every scheme and on both sides.
- **Frames.** `frames/<slot>.svg` gives a panel its own art, stretched in nine slices so corners and edges stay crisp at any size. Slots: `deck`, `mixer`, `fx-slot`, `card`, `library`, `top-bar`, `waveforms`.
- **Button, pill and pad faces.** `buttons/<kind>.svg` (`button`, `pill`, `pad`, `play`, `cue`, `sync`, `tab`) with optional `-hover`, `-on` and `-pressed` versions, also nine-sliced. Text and icons are still drawn by openDJ on top.
- **Deck canvas.** A layout can switch a deck to `[deck.canvas]`: a background image and a list of openDJ's own deck controls (jog, play, cue, sync, tempo, pads, loop, header parts, the overview) placed by position and size in a design grid that scales with the deck. The usual deck layout fills in anything not placed.
- **Later: a shaped window.** A see-through window whose outline comes from a frame, behind a setting and only where the system supports it (macOS first).
- **Checked and safe.** Same rules as the other layers: TOML and SVG only, the SVG checks, a 20 MB skin limit, warnings with file and line, safe start skips all of it. `opendj skin validate`, the JSON Schema, the gallery, skin-wasm and the AI skin guide cover it. The Circuit sample gets frames, button faces and a canvas deck.

## Capabilities

### Modified Capabilities

- `app-layout`: skin shapes (faces by token, frames, button faces, deck canvas)

## Out of Scope

- `.slint` widgets and code of any kind in skins.
- New controls: a canvas only places controls openDJ already has.
- Hit areas that follow a shape: a button stays clickable over its whole box.
- openDJ Studio.

## Impact

- `crates/skin`: frames, buttons and canvas parsing and checks; SVG colour fill-in by token.
- `crates/app/ui`: a `Frames` global and a nine-slice frame part used by panels, buttons, pills and pads; the deck draws from a canvas when a layout has one.
- `crates/app`: loading per scheme, the window shape (later stage).
- Docs, schema, gallery, skin-wasm and `website/skins/llms.md`.
