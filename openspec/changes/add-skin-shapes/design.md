# Design

## Colour by token

Face, frame and button SVGs may write a colour as `var(--<token>)` (any `Theme` token, or `deck` for the deck's own colour). When the scheme or accent changes, openDJ replaces each with the resolved colour and reloads the image. An unknown token is a warning and draws as the `text` colour. Files are filled in once per scheme change, not per frame.

## Nine slices

A frame or button file declares its unscaled border in its root element, `data-slice="12 12 12 12"` (top right bottom left, in SVG units). openDJ rasterises it at the needed scale, then draws corners at their size, stretches the edges along one axis and the middle along both. Slint's nine-slice in `@image-url` is compile-time only, so the app draws the nine pieces with `source-clip` on one runtime image.

## Canvas

```toml
[deck.canvas]
size = [600, 360]          # design units; scales to the deck's box, keeping aspect
background = "frames/deck-canvas.svg"

[[deck.canvas.place]]
part = "jog"
at = [380, 40]
size = [200, 200]

[[deck.canvas.place]]
part = "play"
at = [400, 270]
size = [70, 70]
```

Parts are named from a fixed list (`jog`, `play`, `cue`, `sync`, `tempo`, `pads`, `loop`, `header`, `overview`, `key`, `bpm`, `time`). A part placed twice is a warning; a part not placed shows in the deck's usual layout beside the canvas only if the layout asks with `fill = true`. The deck's 4-Deck and 2-Deck mirrors flip the canvas for the right-hand decks unless `mirror = false`.

## Shaped window (later stage)

The window becomes transparent and borderless, `frames/window.svg` draws its outline and the system shadow is dropped. Clicks outside the shape still land on the window (hit testing stays rectangular). macOS first; elsewhere the setting is hidden. Safe start and a setting turn it off.
