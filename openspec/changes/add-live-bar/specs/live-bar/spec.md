## ADDED Requirements

### Requirement: Live Bar
A row over the library browser (the Live Bar) SHALL show a chip for each deck that plays (a track playing, or an input, Groove Box, looper or Remix deck on) and that the current layout does not show, and for the Session while it plays outside the Jam source. The row SHALL put LIVE in its centre, chips for decks 1 and 3 left of it, chips for decks 2 and 4 right of it, and the Session chip at the right end, about as wide as the side panel. A chip SHALL show the deck's number in its colour (S for the Session), what it plays, a level meter, and a mute button. Clicking a deck chip SHALL switch to a layout that shows the deck; clicking the Session chip SHALL open the Jam source. With nothing to list the row SHALL not show.

#### Scenario: Deck 3 hidden
- **WHEN** deck 3 plays and the layout is 2-Deck
- **THEN** the Live Bar shows a chip "3" with deck 3's title and level

#### Scenario: Back on screen
- **WHEN** the deck 3 chip is clicked
- **THEN** the layout is 4-Deck and the chip is gone

#### Scenario: Session
- **WHEN** the Session plays and the Library source is open
- **THEN** the Live Bar shows an "S" chip; clicking it opens the Jam source

### Requirement: Switching layout keeps sound
Switching layout SHALL NOT stop, mute or unload any deck, input or the Session; what the new layout hides SHALL show in the Live Bar.

#### Scenario: 4-Deck to 2-Deck
- **WHEN** decks 3 and 4 play and the DJ picks 2-Deck
- **THEN** both keep playing and show as chips in the Live Bar
