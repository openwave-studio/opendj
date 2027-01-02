# Proposal

Planned for: **v1.0 · Ready for any DJ switching over** (issue #2032, a user request after comparing phrases with djay Pro and VirtualDJ, 2027-01-02)

## Why

Phrase detection has no name for the main groove of a dance track. Loud, steady sections that are not the peak are labelled Chorus, and every full-energy section is a Drop, so a house track shows "Chorus, Drop, Build, Drop". djay Pro and VirtualDJ's Songmap call these sections Groove and keep Drop for the section that lands after a Build or Breakdown. DJs read the phrase bar to find the drop; two or three Drops per track hide it.

On "4 Time" (Clive From Accounts, 127 BPM, checked by ear), djay gives Intro 16, Groove 80, Break 8, Build 8, Drop 16, Groove 32, Outro 16. openDJ puts the cuts at bars 17, 97, 113 and 161 in the right places but misses bar 105 (Breakdown into Build) and bar 129 (Drop back to Groove), and the names agree on only 33% of the bars.

## What Changes

- New phrase kind **Groove**: the beat and bass playing, steady, short of the track's peak. It takes today's Chorus colour (teal), since most of today's Chorus sections are grooves.
- **Drop only after a lift**: the first full-energy section after a Build or Breakdown is a Drop; a full section that carries on without one (or comes back after a Drop) is a Groove. A track without any Build or Breakdown keeps its strongest section as its Drop.
- **Breakdown, Build, Drop as a pattern**: when a quiet run of 16 bars or more leads into a Drop, the fit tries splitting it into a Breakdown (bass out) and a Build (rising into the Drop) on the 8-bar line, and keeps the split when the two halves differ (rising level, drums coming back).
- **Names from the music, not genre tags**: tags are often missing or wrong. A track with a steady kick and no sung chorus uses Groove, Breakdown, Build and Drop. A song with vocal sections coming and going (the vocal pass already finds them) keeps Verse and Chorus. A track without a steady beat (Beat This! finds few beats on the grid) gets **Instrumental** sections in place of Groove, as djay names its ambient tracks.
- Everything that reads phrase names learns the two new ones: the phrase bar and flags, the beat counter, Smart Cues (pad names and which sections get pads), Automix phrase plans, the phone remote, the tablet, OSC, phrase search and the exports (Groove and Instrumental export as rekordbox's Verse; Drop and Chorus as Chorus).
- phrase-bench scores the new names: Groove against rekordbox's Verse and djay's Groove, with checked tracks kept outside the repo (audio is never committed).

## Capabilities

### Modified Capabilities

- `track-analysis`: phrase kinds Groove and Instrumental; Drop only after a lift; Breakdown then Build split

## Impact

- `crates/engine/src/phrases.rs` (kinds, labelling, the split), `smart_cues.rs`; `crates/app-core` (beat counter, Automix phrase plans); `crates/app` (deck display, remote deck, OSC, live trace); `crates/waveform` (phrase colours); `crates/tablet`; `crates/phrase-bench`.
- Stored phrases keep their names; tracks show the new names once analysed again (detected phrases are found again when a track loads).
- Builds on PR #1777 (phrase phase and period), which changes the same file; the code starts after it merges.
