---
title: Skins
---

A skin changes how openDJ looks: its colors, its corners and the weight of
its knob arcs and rings. The layout stays the same. A skin is a few small
text files, so anyone can make one, share it, and keep it in version
control. Skins never run code.

## Picking a skin

**Settings › Appearance › Theme › Skins** has four cards: **Dark**,
**Light**, **High contrast dark** and **High contrast light**. Each is drawn
small in the colors of the skin it uses. Pick a skin and scheme on a card,
and openDJ uses it whenever that appearance is on: Dark and Light follow the
**Theme** setting (or your computer, with **Match system**), and the
high-contrast cards are used when macOS has **Increase contrast** on.

Under the cards is every skin openDJ found, with its author, licence,
version and schemes, and any problems with it in amber. Four come with
openDJ:

- **Ember**: warm charcoal with an orange glow and squarer corners.
- **Paper**: warm off-white with ink blue and rounder corners, for daylight.
- **Nocturne**: deep navy with mint, plus **Nocturne High Contrast** for the
  high-contrast dark card.
- **Circuit**: graphite and lime with its own squared-off icons, notched
  knobs and Share Tech Mono readouts, to show what a skin's icons, faces and
  fonts can do.

**Copy** on one of these puts an editable copy in your Skins folder; the
copy then takes its place in the list. **Show** opens a skin you installed.
**Skins folder** opens the folder itself.

To install a skin, put its folder or its `.opendjskin` file in the Skins
folder. openDJ looks again whenever its window comes back to the front, so
a skin you add or edit shows without a restart.

The accent color you pick under **Accent color** wins over a skin's accent.
**Reset** there gives the accent back to the skin.

## Getting skins from the gallery

[opendj.app/skins](https://opendj.app/skins/) is the gallery of skins DJs
share. Each skin has a page with its schemes drawn in Dark and Light, its
base colors, stars and comments.

In openDJ, **Get skins** at the end of **Settings › Appearance › Theme ›
Skins** lists the gallery. openDJ asks opendj.app for nothing until you
press **Show skins**. Then:

- **Preview** shows the skin on the whole app for now, without keeping it.
  **End preview**, or picking a choice on a card, goes back. A skin made
  only for Light (or Dark) previews while that appearance is on.
- **Get** puts the skin in your Skins folder as `<name>.opendjskin`, checked
  first like `opendj skin validate`. Pressing it during a preview keeps the
  skin and switches to it. Pick it on a card any time after.
- **Update** shows when the gallery has a newer version of a skin you got
  there; it replaces the file. A skin you keep as a folder (your own copy)
  is never replaced.
- **Page** opens the skin's page on opendj.app.

**Open in openDJ** on a skin's page does the same from the browser: openDJ
comes to the front with Settings open, gets the skin and asks before
switching to it.

### If a skin goes wrong

Hold **Shift** while openDJ starts (on macOS and Windows), or start it with
`--default-skin`, and it opens with the built-in look for that run. A skin
that has been removed falls back to the built-in Dark or Light.

## Skins for openDJ Studio

openDJ Studio reads the same Skins folder. A skin for Studio says
`app = "studio"` in its `skin.toml`; openDJ lists only its own skins and
Studio only its own, so one folder holds both. **Skin** in Studio's top bar
lists **Built-in**, each Studio skin and scheme, and **Show Skins Folder**.
Studio comes with one sample, **Ink**: blue-black with a coral accent.

A Studio scheme uses the same `[base-colors]` as an openDJ one, except
the deck colours, which Studio doesn't have. Its `[colors]` take Studio's
token names, listed under openDJ Studio in the
[token reference](../dev/skin-tokens.md). Studio is Dark only for now, and
of `[style]` it reads `radius`. Studio picks up an edited scheme within two
seconds, and `opendj skin validate` checks a Studio skin against Studio's
tokens.

## My tweaks

**My tweaks**, under the skins, changes any skin a little without editing
it, for every skin or only for the one in use (**All skins** or **This
skin**):

- **Brightness** and **Contrast** move every color lighter or darker, and
  further from or nearer to mid grey.
- **Tint** leans every color towards a hue, by **Amount**.

Deck, cue and waveform colors only follow Brightness, so decks keep their
colors. Each change is listed with **×** to undo it, **Reset** clears them,
and **Edit file** opens `my-tweaks.toml` in the Skins folder, where any
color can be changed by name as in a scheme. Tweaks stay when a skin is
updated.

## Making a skin

The quickest start is **Make a copy**: it writes the look you have now,
every color and style value, into a new skin in the Skins folder. Edit its
files in any text editor and switch back to openDJ to see each change.

A skin is a folder (or the same folder zipped and renamed `.opendjskin`)
holding a `skin.toml` and one or more scheme files:

```
Sunset/
  skin.toml
  schemes/sunset.toml
  previews/sunset.png      (optional)
```

`skin.toml` says what the skin is:

```toml
#:schema https://opendj.app/schema/skin/1/skin.json
id = "dana.sunset"          # never changes, even when the name does
name = "Sunset"
version = "1.0.0"
author = "Dana"
license = "CC-BY-4.0"       # an SPDX licence id
skin_api = 1
base = "dark"               # "dark" or "light"
schemes = ["schemes/sunset.toml"]
previews = ["previews/sunset.png"]
```

A scheme starts from Dark or Light (the skin's `base`, or its own) and
changes only what it names. Most skins need only the **base colors**: the
other 400-odd colors follow the base color nearest to them, so lists,
pills, menus, borders and text shades all move together.

```toml
#:schema https://opendj.app/schema/skin/1/scheme.json
name = "Sunset"

[base-colors]
background = "#120e0c"
panel = "#1d1613"
raised = "#28201b"
line = "#3a2d26"
text = "#f6ece6"
muted-text = "#b8a69b"
accent = "#ff8a4c"
selection = "#8a4523"
deck-1 = "#ffb347"
deck-2 = "#ff6b6b"
deck-3 = "#ffd166"
deck-4 = "#f78fb3"
waveform-bg = "#0c0908"

[colors]
knob-arc = "accent"                 # another token
card = "mix(panel, raised, 0.5)"    # half way between two
border = "alpha(text, 0.12)"        # a token, see-through

[style]
roundness = 0.4     # 1 is the built-in corners, 0 square
arc-width = 1.2     # knob arcs, 1 is the built-in width
```

The base colors are `background`, `panel`, `raised`, `line`, `text`,
`muted-text`, `accent`, `selection`, `cue`, `deck-1` to `deck-4`, `good`,
`warning`, `danger` and `waveform-bg`. `[colors]` changes any single
color by its token name, and `[style]` sets corners (`radius`,
`pad-radius`, `small-radius`, `roundness`), `arc-width`, `ring-width`,
`glow-blur` and the font size steps. [Skin tokens](../dev/skin-tokens.md)
lists every name with its built-in Dark and Light value.

A skin can have several schemes, such as a normal and a high-contrast one;
each scheme file names itself with `name`, and may set its own `base`.

A scheme can also give the waveforms their band colors:

```toml
[waveform]
low = "#0050e0"
mid = "#f8a000"
high = "#f0e8d0"
```

They show as **Skin** under **Wave** in the top bar, beside the built-in
colors for **RGB** and **3-Band**, and are picked for you the first time you
pick the skin. Pick any other colors there afterwards and openDJ keeps your
choice. A band the scheme leaves out keeps the built-in color.

### Icons

The sample skin **Circuit** (Settings › Appearance › Skins) uses every
kind of asset below: its own icons, a knob face and a font for readouts.
Copy it to see how the files are laid out.

A skin can bring its own icons: put `icons/<name>.svg` in it, named after
the built-in icon it replaces (`icons/play.svg` replaces every play icon).
Every icon the skin leaves out stays built in. [Skin icons](../dev/skin-icons.md)
lists every name with its picture and the size it's drawn at.

```
Sunset/
  skin.toml
  schemes/sunset.toml
  icons/play.svg
  icons/pause.svg
```

Draw one-colour icons in white on a transparent background: openDJ colours
them from your scheme, the same way it colours its own, so they change with
the scheme. Keep each file a plain picture under 256 KB. openDJ refuses a
file with scripts, animation or links to anything outside it, keeps the
built-in icon instead, and reports the file and line.

### Control faces

A skin can also draw the knobs, faders and jog with its own pictures, one
SVG file each:

| File | Draws |
| --- | --- |
| `knobs/face.svg` | every knob's face, drawn pointing straight up (the knob's middle); it turns with the knob |
| `faders/cap.svg` | the channel and tempo faders' cap, upright |
| `faders/crossfader-cap.svg` | the crossfader's cap |
| `jog/ring.svg` | the jog's platter, turning with the record |
| `jog/center.svg` | the jog's centre, under its readouts; it stays still |

Faces keep their own colours. Draw them square for knobs and the jog; caps
are fitted into the space the built-in cap takes. The arcs round knobs,
the jog's progress ring and the fader tracks stay, drawn in your scheme's
colours. Leave a file out and that control keeps its built-in look. The
same checks as icons apply.

### Fonts

A skin can set the interface font and the font for readouts (BPM, times,
pitch). Put the font files in `fonts/` and name their families in
`skin.toml`:

```toml
[fonts]
ui = "Chivo"
numbers = "Chivo Mono"
```

```
Sunset/
  skin.toml
  fonts/Chivo-Regular.ttf
  fonts/Chivo-Bold.ttf
  fonts/ChivoMono-Regular.ttf
  fonts/OFL.txt
```

Only fonts you may share are used: the skin's `license` is `OFL-1.1` or
`Apache-2.0`, or the font's own licence text (such as `OFL.txt`) is in
`fonts/`. Bring each weight you want as its own `.ttf` or `.otf` file,
under 4 MB each. The numbers font gets digits of one width, so readouts
don't jitter: a font with tabular digits (most UI fonts have them) or a
monospaced one works. Leave `[fonts]` out and openDJ keeps its own fonts.

### Layouts

A skin can also bring layouts: files in `layouts/` that start from a
built-in layout and change only what they name. They show in the layout
menu (the layout pill at the top left) under the skin's name, next to the
built-in ones, while the skin is in use.

```toml
#:schema https://opendj.app/schema/skin/1/layout.json
name = "Stage"
base = "2-deck"
bands = ["top-bar", "waveforms", "decks", "fx-bar", "mic", "tools", "library"]

[band.waveforms]
height = "xl"

[band.fx-bar]
show = false

[deck]
header = ["master"]
transport = "rings"

[[option]]
id = "mic"
label = "Mic strip"
kind = "switch"
default = true
controls = "band.mic.show"
```

- `base` is the layout it starts from: `2-deck`, `player`, `4-deck` or
  `lite`. Anything the file leaves out stays as in that layout.
- `bands` lists the window's strips from top to bottom: `top-bar`,
  `waveforms`, `decks`, `fx-bar`, `tools` (the grid editor and Stems bar),
  `sampler`, `mic` and `library`. The library takes the room left.
  `sampler` and `mic` show only in a layout that lists them.
- `[band.<name>]` sets `show` (shown when the layout is picked; the top
  bar's buttons still switch it), `height` for the waveforms (`small`,
  `medium`, `large` or `xl`) and `slots` for the sampler (8 or 16).
- `[deck]` picks a built-in style for each deck part: `pads` (`tiles` or
  `bars`), `pad-times`, `transport` (`buttons` or `rings` beside the jog),
  `jog-bpm`, `tempo` (`edge`, `beside-jog` or `hidden`) and `header`, the
  labelled buttons in each deck's header (`key-sync`, `beat-sync`,
  `master`).
- `[mixer] knobs` sets the mixer's knob rows from `trim`, `high`, `mid`,
  `low` and `filter`.
- Each `[[option]]` shows in **Settings › Appearance › Theme › Layout
  options** while the layout shows: a `switch` for a `show` or a deck
  switch, a `choice` (with `choices`) for a height, the sampler's slots or a
  deck style. `controls` names what it sets, like `band.mic.show` or
  `deck.pads`. openDJ keeps each DJ's choices with the layout.

A layout only arranges parts openDJ already has, and holds no code. A
misspelt or unknown name is a warning with its file and line, and the base
layout fills in. Starting with **Shift** (safe start) skips skin layouts.
The Circuit sample skin comes with one, Circuit Stage: copy it to see the
file.

### Making a skin with an AI assistant

[opendj.app/skins/llms.md](https://opendj.app/skins/llms.md) tells an AI
assistant everything it needs to write a skin: the files, colors, icons,
faces, fonts and layouts, and the rules a skin follows. Give it that file (or its
address) with a description or a picture of the look you want, then put
the folder it writes in your Skins folder and check it with
`opendj skin validate`.

### Finding a color's name

**Inspect skin** closes Settings and shows, wherever you point, the color
there and the token names drawn in it, and over an icon the icon's name
(the `icons/<name>.svg` that replaces it). Click to copy them, then paste
them into your scheme. **Esc** ends it.

### Checking a skin

Settings lists a skin's problems under it, and so does the command line:

```
opendj skin validate Sunset
```

It takes a skin's name in the Skins folder, a folder or a `.opendjskin`
file, and prints one line per problem, `file:line: message`: an unknown or
misspelt name, a renamed token (with its new name), a value that can't be
read, text with contrast under 4.5:1 against what it sits on, a preview
over 2 MB, or an icon with no built-in icon of its name or that openDJ
refuses. These are warnings: the rest of the skin still applies. It exits
with 1 only when the skin can't load at all (no `id`, `name`, `license` or
`skin_api`, or files it can't read).

Editors that check TOML against a JSON Schema (Taplo, Even Better TOML in
VS Code) read the `#:schema` line at the top of each file and complete and
check names as you type.

### Sharing a skin

Zip the skin's folder, rename the zip to `.opendjskin`, and share it; a
`.opendjskin` file stays under 20 MB. Pick a licence that lets others use
it, such as CC0-1.0 or CC-BY-4.0, and make a look of your own rather than
a copy of another app's.

To list it in the gallery, sign in with GitHub and use **Share a skin** on
[opendj.app/skins](https://opendj.app/skins/). The upload is checked like
`opendj skin validate`: errors stop it, warnings show on its page. The
gallery takes open licences only (CC0, CC BY, CC BY-SA, GPL, MIT, OFL) and
original looks: a skin named after another DJ app isn't listed. The id in
`skin.toml` is yours once uploaded. To publish a new version, raise
`version` and upload again; openDJ then offers **Update** to everyone who
got it.
