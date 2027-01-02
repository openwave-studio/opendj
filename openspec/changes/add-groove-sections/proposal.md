# Proposal

Planned for: **v1.0 · Ready for any DJ switching over** (issue #2032, a user request after comparing phrases with djay Pro and VirtualDJ, 2027-01-02)

## Why

Phrase detection has no name for the main groove of a dance track. Loud, steady sections that are not the peak are labelled Chorus, and every full-energy section is a Drop, so a house track shows "Chorus, Drop, Build, Drop". djay Pro and VirtualDJ's Songmap call these sections Groove and keep Drop for the section that lands after a Build or Breakdown. DJs read the phrase bar to find the drop; two or three Drops per track hide it.

On "4 Time" (Clive From Accounts, 127 BPM, checked by ear), djay gives Intro 16, Groove 80, Break 8, Build 8, Drop 16, Groove 32, Outro 16. openDJ puts the cuts at bars 17, 97, 113 and 161 in the right places but misses bar 105 (Breakdown into Build) and bar 129 (Drop back to Groove), and the names agree on only 33% of the bars.

## What Changes

- New phrase kind **Groove**: the beat and bass playing, steady, short of a Drop. It takes today's Chorus colour (teal, as djay's Groove), since most of today's Chorus sections are grooves; Chorus gets a new colour, picked with a mockup in that step.
- **Drop only after a lift**: the first full-energy section after a Build or Breakdown is a Drop; a full section that carries on without one, or comes back after a Drop, is a Groove. A track without any Build or Breakdown keeps its strongest section as its Drop.
- **Two new cuts** (labels alone can't make them, since neighbours of one kind merge): a long full section after a lift is cut 16 bars in, into Drop then Groove; and a quiet run of 16 bars or more before a Drop is split on the 8-bar line into Breakdown (bass out) then Build (rising into the Drop) when the two halves differ.
- **Song or dance from the music, not genre tags** (tags are often missing or wrong): a steady kick in every full section (the per-bar kick levels analysis already keeps) and no repeated Verse/Chorus pair uses Groove, Breakdown, Build and Drop; a track whose sections repeat as verse and chorus (the existing repeat test) keeps Verse and Chorus. Vocals are not used: the vocal pass runs only when Show vocals is on and after analysis, so the same track would get different names depending on a display setting.
- Everything that reads phrase names learns Groove: the phrase bar and flags (one more colour slot in the waveform shader, which has room for 8), the beat counter, Smart Cues (pad names; "All in" also takes a Groove), Automix phrase plans, the phone remote, the tablet and OSC `/phrase` (the OSC guide says the name list changed, as lighting rigs read it).
- phrase-bench maps Groove to rekordbox's Verse and djay's Groove, first, so each later step carries before and after numbers. Checked tracks are kept outside the repo (audio is never committed).

Not in this change: an **Instrumental** name for tracks without a steady beat (djay uses it on ambient tracks). No stored beat-strength signal exists yet, and each name is stored and sent over OSC, so it waits for its own change.

## Capabilities

### Modified Capabilities

- `track-analysis`: phrase kind Groove; Drop only after a lift; Drop then Groove and Breakdown then Build cuts

## Impact

- `crates/engine/src/phrases.rs` (kinds, labelling, the split), `smart_cues.rs`; `crates/app-core` (beat counter, Automix phrase plans); `crates/app` (deck display, remote deck, OSC, live trace); `crates/waveform` (phrase colours, shader colour and label slots); `crates/tablet`; `crates/phrase-bench`.
- Stored phrases keep their names; tracks show the new names once analysed again (detected phrases are found again when a track loads).
- Builds on PR #1777 (phrase phase and period), which changes the same file and the Phrases requirement of add-phrase-analysis. Steps 1 and 2 don't depend on it; steps 3 and 4 are planned on its segmentation and wait for it (if it stalls, they are replanned on main's).
- Stored names: older builds skip a phrase name they don't know, so a library analysed on a new build shows no Groove sections on an older one until analysed again.
