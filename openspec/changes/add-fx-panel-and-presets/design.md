# Design

Mockups: the panel, the plugin panel, presets in the effect list and the
icon were picked from mockups on 2026-12-30 (option 1 with a sliders icon
on hover).

## The cell

- Row 2 stays: band bars, the main control (beat length or a slider),
  then D/W. `FxSwitches` goes. A 16 px sliders icon (new `Icons.sliders`)
  sits centred in the free space between the main control and D/W.
- The icon is shown while the cell is hovered, the panel is open, or any
  switch of the effect is on (then lit in the unit's tint). It has a
  `TipWatch` tip "Effect settings". Hover is the cell's, not the icon's,
  so the icon does not flicker while the pointer crosses the cell.
- One-line rows (4-Deck `with-name`) and the Beat FX use the same icon in
  the same place; where a row is too narrow for it, right-click on the
  name is the way in.
- The name pill shows "Echo · Dub Tape" (preset part in the tint, elided
  first) while the settings are a saved preset's; it goes back to "Echo"
  once a setting is moved away from the preset.

## The panel

- One `PopupWindow` component (`fx_panel.slint`), 330 px wide, under the
  cell, kept inside the window. It closes on a click outside or Esc. Only
  one is open at a time.
- Header: effect name, "Deck 1 · FX 2", preset pill, SAVE.
- Knobs: one `ArcKnob` per `parameterK` with the name from
  `parameter_names` and a value text. The setting D/W drives (`link` in
  effects.rs) is shown as a knob too and moves with D/W: the panel shows
  everything in one place, and there is still only one control behind it.
- A beat-synced effect's length is shown as the same `BeatChooser`, not a
  knob.
- Switches: chips with full names, from `num_button_parameters`.
- Footer: On deck (a menu of the effect's settings), Reset (the effect's
  defaults, switches off, preset cleared), Remove effect.
- Knobs are the shared controls, so Map mode marks (`MapMark`) work on
  them and a controller can be mapped to `parameterK` from the panel.

## On deck

Per effect kind (not per slot), saved in settings as
`fx_main_control: { "Echo": 2 }`. Default is today's (`beats` when the
effect has a length, else `EffectList.slider-params`). The cell draws a
`ParamSlider` for a chosen setting. The engine is unchanged: the cell only
picks which `parameterK` it draws.

## Presets

- A preset: effect name, `parameter1..4` (0..1), switches, `beats`,
  `band`. Not D/W, enabled, stem or routing: those are how it is being
  played, not the sound. Loading a preset therefore never changes how loud
  the effect is in the mix at that moment beyond what its settings do.
- File: one JSON file per preset in `<config>/FX presets/<Effect>/<name>.json`
  with a `"format": 1` field; bundled ones are compiled in and read-only
  (Save on one makes a copy). Names are unique per effect. The reader lives
  in `app-core` (pure, tested) so the tablet can use it later.
- The engine stays preset-free: the app sets the slot's controls. To avoid
  a click, the app sets them in one tick; the effects already smooth their
  parameters. Loading a preset on an effect of another kind loads that
  effect first (`loaded_effect`), then the settings on the next tick, since
  loading an effect resets its settings to defaults.
- "Is the slot on preset X" is worked out by comparing the slot's values
  with the preset's (to 1/1000), not stored, so moving a knob away and back
  shows the name again and nothing can go stale.
- Two per-slot controls for controllers: `[..._EffectK],next_preset` and
  `prev_preset` (push), handled in the app like other app-side controls.

## Plugin effects

- Today a plugin effect gets its first four parameters on
  `parameter1..4` (`plugins.rs`, `MAX_PARAMETERS`). The helper already
  reports every parameter (`info.params`) and page names for instruments.
- The engine's slot controls stay at four (controllers and the tablet rely
  on them). The panel talks to the plugin host directly for the rest:
  `PluginHost::effect_parameters(unit, slot)` (id, name, value text) and
  `set_effect_parameter(unit, slot, id, value)`, sent to every copy of the
  plugin (one per routed deck), off the audio thread as instrument
  parameters are.
- Choose knobs stores eight parameter ids per plugin key
  (`fx_plugin_knobs`), as instrument macros do; page 1 is those, later
  pages the plugin's own order.
- Presets: the plugin's own (VST3/AU preset files, CLAP preset discovery,
  the existing `presets.rs` listing by plugin key) and the DJ's saved
  states. Loading sets the state on every copy. This is the existing
  instrument path (`SoundRequest::Preset`) opened to effect slots.

## Slots remembered

`fx_slots` in settings: per unit and slot the effect (by name or plugin
key, not by number, so a changed plugin list does not load the wrong
one), parameters, switches, beats, band. Saved a moment after the last
change, restored before the audio starts. A plugin's state is already
kept (`kept_sound`).

## Steps

Three PRs that each stand alone: the panel for built-in effects (1), then
presets and remembered slots (2), then plugins (3).

## Risks

- A panel over the browser while playing: it is small, opens under its
  cell and closes on any outside click; it never takes keyboard focus from
  the library search.
- Hover-only icon is invisible on touch screens: long press on the name
  and right-click cover it; the guide says so.
- Setting four parameters and switches at once on a sounding echo could
  click: checked by ear and with the FX quality bench in step 2.
