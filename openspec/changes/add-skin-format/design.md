# Design

## Decisions (2026-12-06)

- The word is **Skins**, as in VirtualDJ and Mixxx.
- Skins that ship with openDJ, and skins listed by openDJ, have original looks. Some may come later as add-ons, but none modelled on another DJ app.
- openDJ Studio gets its own skins in the same format (`app = "studio"`), because most of its widgets differ from openDJ's.
- Colour scheme files (issue #921) are the first part of this change, not a format of their own.

## Principles

1. **Override, never copy.** Every skin starts from Dark or Light (and, from layer 4, a built-in layout) and lists only what it changes, so openDJ updates reach old skins.
2. **One action language.** From layer 4, buttons and menus in a skin run openDJscript, the same lines keyboard shortcuts and controller mappings use.
3. **Parts, not pixels.** Skins place and style openDJ's real parts (deck waveform, pads, jog, mixer strip, library), so a skin never loses a feature. Waveforms and jogs stay native GPU drawing, styled by tokens.
4. **Typed and checked.** Every file has a JSON Schema; `opendj skin validate` reports problems with their line before a skin loads.
5. **Safe to share.** Skins hold no programs.
6. **Versioned.** `skin_api` in the manifest. A renamed token or part keeps its old name as an alias for one major version, and the validator warns.

## Package

```
Midnight.opendjskin            zip, or a plain folder in Skins/
  skin.toml                    manifest and options
  schemes/dark.toml            colour and style token overrides
  schemes/blue.toml
  previews/dark.png            shown in Settings
  icons/play.svg               layer 3: replaces the built-in icon of that name
  knobs/face.svg               layer 3
  fonts/Inter-Tabular.ttf      layer 3, OFL fonts only
  layouts/performance.toml     layer 4
  widgets/phase_meter.slint    layer 5
```

## Layers

| Layer | What a skin can change | Change |
| --- | --- | --- |
| 1 Colours | Any `Theme` colour token by name, deck and cue colours, the accent | add-skin-format (v1.0) |
| 2 Style | Corner radius, ring and arc widths, pill fill, font size steps | add-skin-format (v1.0) |
| 3 Assets | Icons, knob faces, fader caps, jog rings and fonts by slot name, with built-in fallbacks | later change (v1.x) |
| 4 Layouts | Start from a built-in layout, then show, hide, move or resize parts in named slots; buttons run openDJscript; typed options shown in Settings | later change (v1.x), building on add-layout-customization |
| 5 Widgets | `.slint` files loaded with `slint-interpreter`, using only a small public skin API (Deck, Mixer, Library and FX globals plus openDJscript) | after 1.0 |

## Files

```toml
# skin.toml
id = "io.github.someone.midnight"
name = "Midnight"
version = "1.2.0"
author = "someone"
license = "CC-BY-SA-4.0"
skin_api = 1
app = "opendj"
base = "dark"
schemes = ["schemes/dark.toml", "schemes/blue.toml"]
previews = ["previews/dark.png"]

# Options are read from layer 4 on; layers 1-2 ignore them.
[options.show_fx]
label = "FX panel"
type = "bool"
default = false
```

```toml
# schemes/blue.toml
name = "Blue"
base = "dark"

[colors]
accent = "#5aa0ff"
panel = "#14161c"

[style]
radius = 2
knob-arc-width = 2.5
```

- Token names are the `Theme` property names in `crates/app/ui/theme.slint`. The token table in Rust is the one list of them; the JSON Schema and **Make a copy** are generated from it, so they can't drift.
- A scheme's `base` can differ from the skin's (a skin can have a dark and a light scheme).
- Unknown names, wrong value types and bad colours are warnings: the rest of the scheme applies.
- The chosen skin and scheme are saved as `skin = "<id>"` and `skin_scheme = "<name>"`. If the skin is gone at start, openDJ falls back to Dark or Light, whichever was the skin's base.
- The accent picker still works on top of a skin: a picked accent wins over the scheme's, and **Skin accent** goes back to it.

## Loading

- At start and when the window regains focus, openDJ lists `Skins/`: folders with a `skin.toml`, and `.opendjskin` zips (read in memory, never unpacked).
- A zip over 20 MB, or a file in it with `..` or an absolute path, is refused with a warning.
- Rust parses the active scheme over the base table and sets every `Theme` token in one pass.

## Validator

`opendj skin validate <folder or .opendjskin>` prints one line per problem, `file:line: message`, and exits 1 on errors (unreadable files, missing `id`, `name`, `license` or `skin_api`) and 0 on warnings only. Warnings: unknown token or field, wrong type, text under 4.5:1 against its background, a preview over 2 MB. The same check runs when Settings loads a skin.
