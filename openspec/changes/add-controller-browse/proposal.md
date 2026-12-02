# Proposal

Planned for: **v0.9.7 · More test releases before 1.0** (issue #1313, a user request, 2026-12-02)

## Why

A controller can browse the library with its BROWSE knob, and the Jam column answers the same knob because it is a library source. Instrument presets are only reachable through a second set of controls made for keyboards (`[Instrument1]` `preset_next`, `preset_prev`, `preset_load`, `instrument_load`), plugin and FX presets have no controller access, and pad controllers without a knob (APC, Launchpad, Push) have no good way to browse at all.

A fork of openDJ added about ten library-only buttons (`[Library]` BrowseLeft/Right, ColumnLeft/Right, FolderEnter/Leave, SourceNext/Prev/Open, ToggleSidebar). Copying them would give each browsable area (library, Jam, presets, later Studio) its own copy of the same buttons. Their ◀ ▶ also mean "load a deck" in the track list but "open or leave a folder" in the tree, so a focus that moved unnoticed can replace a playing track.

Using the same controllers for DJing and for playing sounds needs one browsing model: a few actions with one meaning each, acting on whatever that controller browses.

## What Changes

- A `[Browse]` group of actions, the same on every controller: `move` (signed steps from a knob), `step` (signed, from next/previous buttons), `enter`, `back`, `column` (signed: ◀ ▶), `load` (and `load_deck` 1-4) and `target` (cycle, or set by value).
- Every controller gets a **category**: DJ controller, Pad controller (Launchpad, Maschine Mikro, Push, APC), Keyboard, Synth, Groove box (Circuit Tracks and the like) or General. A mapping states it (`category="dj|pad|keyboard|synth|groovebox|general"` on the controller); without one, openDJ guesses (a mapping with deck controls = DJ, a HID or MIDI keyboard = Keyboard, a profile in synths/ = Synth, else General), and the DJ can change it in Settings › Controllers. The Controllers list groups devices by category. The category only sets defaults; it doesn't limit what a mapping can do.
- Each controller has its own **browse target**: Library, Instrument or Focus. Library always moves the library browser; Instrument always moves the instrument deck's preset list; Focus follows what the DJ last clicked or typed in (library panes, Jam column, the deck or plugin panel preset picker). The category sets the starting target: DJ controllers Library, Keyboards and Synths Instrument, Pad controllers, Groove boxes and General Focus. Any controller can change its own target with `target`. Two controllers browse different things at once.
- What each action does per target:
  - Library and Jam: the same rules as keyboard browsing (add-keyboard-browsing): `move` in the pane with the keys, `enter` steps right, `back` steps left (closes a folder, else jumps to the rail), `column` moves between rail, tree and list (in Jam, between its sections), `load` loads to a free deck (Jam: the instrument to a free deck), `load_deck` loads to that deck.
  - Instrument presets: turning (`move`) walks the presets in the current group showing names only, and `enter` or `load` loads the one under the cursor, so turning past presets doesn't make every one sound; a next/previous button (`step`) loads the next or previous preset at once, as preset buttons do today. `back` and `column` go to the groups (All, Starred, Mine, sound types or a hardware synth's banks/categories) and back.
- `load` is its own action; `column` and `back` never load or replace a track.
- The item under each controller's cursor and its target name are published as controller texts (`engine.getText`), so screens show what the app highlights; the target name flashes in the app's status line when it changes.
- Existing controls keep working as aliases: `[Library]` MoveVertical, MoveUp/Down, MoveFocusForward/Backward, GoToItem act as `[Browse]` with the Library target; `[Instrument1]` preset_next/prev act as `[Browse],step` and preset_load as `load` with the Instrument target. Bundled, imported and own mappings need no change.
- DDJ-FLX4 and Komplete Kontrol M32 mappings move to `[Browse]` and state their category; the M32's 4-D wheel gets column on left/right.

## Capabilities

### Modified Capabilities

- `controllers`: Controller categories (new requirement); Browse actions with a target per controller (new requirement)

## Out of Scope

- openDJ Studio (Push 2 Browse and Add Device, the plug-in browser): a later change once Studio's browser settles.
- FX plugin presets (no preset list for FX slots yet, add-arturia-presets task 4.1).
- A Settings control to pick each controller's target; the category and the `target` action set it.
- Behaviour beyond browsing that could follow the category later (which devices play instruments, Jam showing set-up synths): today's rules stay.

## Impact

controllers mapping.rs/controller.rs (`category` attribute, guess), manager.rs (category per device, saved choice), host.rs (`[Browse]` resolved per controller to `[BrowseLibrary]`/`[BrowseInstrument]`/`[BrowseFocus]`, target state per Host from the category), catalog.rs (names), texts.rs (cursor text); app Settings › Controllers (category menu, list grouped by category), browser.rs (`poll_controllers` takes the Library actions), presets.rs (`follow_controllers` takes the Instrument actions and the picker's group column), preset picker focus for Focus; website supported-controls.txt, user guide (Controllers, Your collection), mappings DDJ-FLX4 and Keyboard-Instrument.js.
