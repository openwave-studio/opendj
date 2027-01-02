## ADDED Requirements

### Requirement: Song sections
Analysis SHALL name each section of a track as one of Intro, Verse, Pre-Chorus, Chorus, Post-Chorus, Bridge, Instrumental, Interlude, Outro, Break, Breakdown, Buildup, Drop, Groove or Trim, from the track's levels, drums, bass, vocals, harmony and repeats, and never from its genre. A section with vocals through most of it SHALL get a song part name (Verse, Pre-Chorus, Chorus, Post-Chorus, Bridge) and one without an energy part name (Groove, Drop, Instrumental, Interlude); Intro, Outro, Break, Breakdown, Buildup and Trim SHALL be named the same either way.

#### Scenario: Sung or not
- **WHEN** two sections have the same bass and level, one sung and one not
- **THEN** the sung one is a Verse or Chorus and the other a Groove or Instrumental

#### Scenario: Break or Breakdown
- **WHEN** the drums and bass stop for 2 bars and come back
- **THEN** that is a Break, and a 16-bar part without drums and bass is a Breakdown

#### Scenario: Long break before a drop
- **WHEN** a 32-bar part without bass rises only in its last 8 bars before a Drop
- **THEN** the first 24 bars are a Breakdown and the last 8 a Buildup

#### Scenario: Trim
- **WHEN** a track has 1.5 seconds of noise before its first downbeat
- **THEN** that stretch is Trim and the Intro starts on the first bar

### Requirement: Renamed sections
The DJ SHALL be able to rename a section to any of the fifteen names; the name SHALL be stored and analysis SHALL NOT change it.

#### Scenario: Kept
- **WHEN** the DJ renames a Groove to Chorus and the track is analysed again
- **THEN** the section is still called Chorus
