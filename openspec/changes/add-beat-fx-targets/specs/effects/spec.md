## MODIFIED Requirements

### Requirement: Beat FX
The FX bar SHALL show the Beat FX unit (unit 5), Pioneer style: one effect, its targets, ON, beat length, Release and LEVEL. Its targets SHALL be shown as chips: decks 1 and 2 and the main mix in the 2-Deck layouts, decks 1 to 4 and the main mix in the 4-Deck layouts. A lit chip SHALL be a target the unit is sent to and a click SHALL switch that target on or off. Setting `route` (a controller's CH SELECT) SHALL light exactly its targets: MST SHALL send the effect to the main mix and turn the deck routes off. When the lit targets are a set `route` has no value for, `route` SHALL keep its last value. Where the unit is sent SHALL be remembered between sessions. By default the Beat FX SHALL be shown once a controller whose mapping has a Beat FX section has connected in the session, or while one of its effects is on; a setting SHALL allow always or never showing it. The BEAT FX sections of Pioneer controllers SHALL drive it the same way: FX SELECT steps forward (SHIFT back), BEAT ◀ ▶ halve and double the length (SHIFT: AUTO and TAP), LEVEL/DEPTH sets its depth, ON/OFF toggles it (SHIFT: release), and CH SELECT MASTER selects MST.

#### Scenario: FLX4 Beat FX
- **WHEN** BEAT FX ON is pressed on a DDJ-FLX4
- **THEN** unit 5 turns on and the on-screen ON lights

#### Scenario: MASTER from a controller
- **WHEN** CH SELECT is set to MASTER on a DDJ-400
- **THEN** the Beat FX plays on the main mix, the decks' routes are off and chip M alone is lit

#### Scenario: CH SELECT shows on screen
- **WHEN** CH SELECT on a connected controller moves to channel 3
- **THEN** only chip 3 is lit and the Beat FX sounds on deck 3

#### Scenario: A click sends it to the main mix
- **WHEN** the DJ clicks chip M with chips 1 and 2 lit and then clicks 1 and 2
- **THEN** the Beat FX sounds on the main mix only

#### Scenario: No controller with a Beat FX section
- **WHEN** the setting is on Auto, no controller with a Beat FX section has connected in the session and the Beat FX's effects are off
- **THEN** the FX bar shows the deck units only

#### Scenario: A pulled cable
- **WHEN** a controller with a Beat FX section disconnects during a session
- **THEN** the Beat FX stays on screen

## ADDED Requirements

### Requirement: Deck units in the 4-Deck layouts
In the 4-Deck layouts FX 1 SHALL start on decks 1 and 3 and FX 2 on decks 2 and 4, so every deck has effects. The 2-Deck and the 4-Deck layouts SHALL each keep their own sends, between sessions too, and a switch between them SHALL not change the sends of a unit that has an effect on.

#### Scenario: Deck 3 has effects
- **WHEN** a 4-Deck layout opens for the first time and an FX 1 effect is switched on
- **THEN** it sounds on decks 1 and 3
