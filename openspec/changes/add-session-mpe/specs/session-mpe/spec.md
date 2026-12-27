## ADDED Requirements

### Requirement: Per-note expression
`Controls::note_expression(track, pitch, bend, slide, pressure)` SHALL move a note held on the track: `bend` in semitones from its pitch, `slide` and `pressure` from 0 to 1. A note that isn't held SHALL be left alone. The call SHALL be safe from any thread and SHALL NOT allocate on the audio thread.

#### Scenario: One note bends
- **WHEN** a track with MPE on holds C and E and E's expression has bend 2
- **THEN** E sounds as F♯ and C is unchanged

#### Scenario: MPE off
- **WHEN** a track with MPE off holds only the key C (even through a Chord device) and its expression has bend 1
- **THEN** the instrument receives channel pitch bend for 1 semitone on channel 1

### Requirement: MPE switch
A Session track's instrument device SHALL have an MPE switch, saved with the Session (and in Live sets) and off by default. With it on, each held note SHALL play on its own member channel (2 to 16), with a bend range of 48 semitones, and the instrument SHALL receive the MPE Configuration Message first. A reused channel SHALL start with no bend, slide 0.5 and no pressure. Stopping SHALL end every held note on its own channel.

#### Scenario: Sixteen fingers
- **WHEN** 16 notes are held on a track with MPE on
- **THEN** the oldest note is stolen for the 16th and no two held notes share a channel

### Requirement: Expression through MIDI effects
A note made by Scale, Chord or Arp SHALL take the expression of the key that made it.

#### Scenario: A chord glides
- **WHEN** a Chord device turns C into C-E-G and C's bend is 2
- **THEN** all three notes bend 2 semitones

### Requirement: Plug-in formats
A CLAP instrument that takes CLAP note events SHALL receive the expression as note expressions (Tuning, Brightness, Pressure) and SHALL NOT also receive it as member-channel MIDI. A VST3 instrument SHALL receive note expression values where its controller offers them, and member-channel MIDI through its MIDI mapping otherwise. AU instruments and a track's MIDI To port SHALL receive MPE MIDI with the member channels kept.

#### Scenario: CLAP
- **WHEN** a held note on channel 3 has bend 1
- **THEN** a CLAP instrument gets a Tuning note expression of 1 for that note's channel and key, and no pitch bend on channel 3
