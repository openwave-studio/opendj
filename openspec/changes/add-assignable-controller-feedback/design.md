# Design

## Connect messages

`on_connect` / `on_disconnect` are arrays of hex strings (`"F0 00 20 29 02 0C 0E 01 F7"`, `"9F 0C 7F"`). They live in the device file, because they belong to the hardware and every mapping needs the same ones. A mapping may add its own `on_connect` after the device's, for a layout it picks. The runtime sends them after the script's `init` and before `shutdown`, so scripted mappings keep their order. `opendj mapping test` prints them.

## Screens

A screen control's `text` is the message with `{field}`, `{text}` and optional `{target}` placeholders. `fields` maps names to bytes, and `length` cuts the text. The LCXL3 one is `F0 00 20 29 02 15 06 {target} {field} {text} F7`, with fields `title` 0 and `value` 1, and targets `flash` 0x36 and `resting` 0x35. Text is ASCII: anything else becomes `?`.

A light row for a screen has `text` instead of `bind`/`script`:
- `"touched"`: name and value text of the parameter of the last row that moved (from the app control's metadata: plugin parameter names and value text, or the control's label). It shows on the flash target for `hold_ms` (default 1500), then the resting target shows the deck or page name.
- `"pickup": true` on that light: while a `takeover: pickup` row hasn't caught its value, the value field reads `Raise to 64%` or `Lower to 12%`.
- A plain string with `{name}` words reads app state (`"{deck} {page_name}"`).

## Macro controls

Today `[InstrumentN],parameter1..32` and `knob_page` exist, and Map Macros keeps the picked parameters per plugin. The new `macro1..8` are aliases resolved on each page change: `macroK` → the parameter at page×8+K of the macro list. They also carry `macroK_name`, `macroK_text` and `macroK_steps`, plus `macro_page_color` (RGB). Aliases keep soft takeover working, because the alias moves and the takeover state resets on a page change.

Stepped parameters (`macroK_steps` > 0) count encoder clicks: 4 clicks per step. `fine` on a row (`"fine": "shift"`, a condition) divides moves by 10.

## Value lights

`"show": "value"` with `"color": "#B69CFF" | "page" | palette name`. Brightness is v² for RGB lights (scaled to the light's range) and v for dimmable ones; single lights are on above 0.5.

## Ports

When the mapping's device file has `match.midi_ports`, the mapping is offered only on those ports (prefix match, as the spec already says). This replaces Mixxx's `<info><ports>` for version 2 files. A converted Mixxx file with `<info><ports>` gets them into its device file's `match` (they're already there for the APCs).

## Not in this change

Per-plugin shareable macro-page files (lcxl3bridge-style name-based profiles) and MCP tools that write macro pages stay ideas for later.
