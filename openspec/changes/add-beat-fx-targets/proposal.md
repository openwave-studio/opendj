# Proposal

Planned for: **v0.9.9**

## Why

The Beat FX unit starts on decks 1 and 2, and nothing on screen says or
changes where it is sent: only a controller's CH SELECT does (issue #1971,
found through #1799). The channel selector the main spec describes went
away with the FX bar redesign. In the 4-Deck layouts this is worse: FX 1
and FX 2 also start on deck 1 and deck 2 only, so decks 3 and 4 have no
effects at all until a unit is sent to them, and a DJ without a Pioneer
style controller sees a third FX section that can't reach half the decks.

Other apps: rekordbox shows its Beat FX with a channel selector when a
mixer-style controller is connected, and FX 1 / FX 2 with assign buttons
otherwise; Serato and Traktor have assignable units only; djay Pro and
VirtualDJ give each deck its own effects.

## What Changes

- **Target chips on Beat FX.** The Beat FX line (4-Deck), header (4-Deck
  Compact and Grid) and section (2-Deck) show its targets as chips: 1, 2
  and M in the 2-Deck layouts, 1 to 4 and M in the 4-Deck layouts. A lit
  chip is a target it is sent to. They follow a controller's CH SELECT
  (`route`) and a click switches one on or off.
- **Beat FX only with a controller that has one.** By default the Beat
  FX section is shown once a controller whose mapping has a Beat FX
  section connects, and then stays for the session (a pulled cable does
  not move the bar mid-set). It is also shown while one of its effects is
  on. Otherwise the bar shows the deck units only: in 4-Deck the bar is
  one line shorter, in the other layouts FX 1 and FX 2 widen to meet
  under the mixer. A setting (Auto, Always, Never) overrides this, so a
  DJ with keyboard or MIDI-learned controls can keep it.
- **No deck without effects in the 4-Deck layouts.** There FX 1 starts on
  decks 1 and 3 and FX 2 on decks 2 and 4, as the bar places them. The
  2-Deck and the 4-Deck layouts each keep their own sends, so a send the
  DJ changed is kept and a default is never mistaken for a choice. A
  layout switch leaves a unit's sends alone while one of its effects is
  on.
- **Kept between sessions**: where Beat FX and each deck unit are sent.
- **16-beat echoes on every target**: the long echo memory grows from
  two decks and a tail to four decks, the main mix and a tail, without
  clearing that much memory in one audio callback.
- **Plugin windows** of the Beat FX are titled "name · Beat FX · Deck 1"
  (or Master) instead of "name · Deck 1 · FX 1".

Controllers with a Beat FX section (DDJ-400, DDJ-800, DDJ-1000, DDJ-FLX4,
FLX6, FLX10, GRV6, DDJ-RB, XDJ-RX3, XDJ-AZ and the like) keep their
mappings and behaviour unchanged.

## Capabilities

### Modified Capabilities

- `effects`: Beat FX targets on screen, when Beat FX is shown, 4-Deck
  starting sends

## Out of Scope

- Dropping the Beat FX unit, or moving Pioneer BEAT FX sections onto FX 1
  and FX 2 (considered and decided against: those controllers are built
  around one effect that CH SELECT moves).
- The Traktor Kontrol S4 MK3's per-channel FX assign buttons (a mapping
  follow-up).
- Microphone, sampler and crossfader A/B as Beat FX targets.

## Impact

Step 1 (engine): crates/engine effects.rs (long echo memory and how it
is cleared) and plugins.rs (window title). The engine stays unaware of
layouts.
Step 2 (app): crates/controllers (a Beat FX flag per loaded mapping, from
its rows and a marker in mappings whose scripts build the unit's name),
crates/app-core (starting sends per deck count), crates/app (settings
saved like `fx_trails`, the Auto/Always/Never setting),
crates/app/ui/fxbar.slint (one shared chips component with the unit
headers, hiding the section), tutorials, guide/fx.md. The tablet's Beat
FX panel is not changed.

`rework-beat-fx` (all tasks done) changes the same Beat FX requirement
and is archived first, so this change's delta applies on top of it.
