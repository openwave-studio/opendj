## ADDED Requirements

### Requirement: Timecode control
A deck set to timecode SHALL follow the speed, direction and position of the vinyl on its input, in absolute or relative mode.

#### Scenario: Needle drop
- **WHEN** the needle drops halfway in absolute mode
- **THEN** the deck jumps halfway through the track

#### Scenario: Lead-in
- **WHEN** the needle sits in the record's lead-in
- **THEN** the deck waits at the track's start and plays from there once the needle passes the lead-in

#### Scenario: Relative cueing
- **WHEN** the needle drops in relative mode with cueing set to hot cue
- **THEN** the deck jumps to the hot cue nearest to where the needle landed

#### Scenario: Needle lifted
- **WHEN** the needle is lifted
- **THEN** the deck stops where it is

#### Scenario: Record end
- **WHEN** the needle nears the end of the record in absolute mode
- **THEN** the deck keeps playing at the same speed, and follows in relative mode once the needle is put back on the record

#### Scenario: Passthrough
- **WHEN** passthrough is on for a deck
- **THEN** the deck plays its timecode input's audio and the record drives nothing

#### Scenario: Mixer preset
- **WHEN** a DVS mixer from the list is connected and picked under Set up for
- **THEN** each deck it has takes its timecode from that mixer's input pair for that deck, with vinyl control on

#### Scenario: Scratching in relative mode
- **WHEN** a record is scratched in relative mode and then played on
- **THEN** the track is where it would be had the record only played, as the motion lost in the strokes is made up from the record's position

#### Scenario: Needle skip in relative mode
- **WHEN** the needle skips a groove in relative mode
- **THEN** the track plays on from where it was

#### Scenario: Timecode found by itself
- **WHEN** Detect is pressed on the Vinyl tab with the deck's record playing forward
- **THEN** the deck is set to the timecode on it, 33 or 45 and phono or line level, and reads it through swapped or reversed cables, which the tab names

#### Scenario: Wrong input level
- **WHEN** Detect is pressed and the timecode input is so loud that it clips, or one of its sides is much quieter than the other
- **THEN** the Vinyl tab says which, and what to check

#### Scenario: Wireless signal lost
- **WHEN** a deck set to a wireless source loses its signal mid-track
- **THEN** the deck plays on at the speed it had and says the signal is lost
