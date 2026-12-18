# Proposal

Planned for: **v1.0** (issue #1495)

## Why

openDJ names a track's phrases with seven words: Intro, Build, Drop, Breakdown, Outro, Chorus and Verse. Two of them stand for several different things. Chorus covers both a sung hook coming back and an instrumental groove, and Breakdown covers a one-bar fill, a long drum-less break and a pop bridge. Other DJ apps now name sections by what they do in the song, with about fifteen words in two families (song parts and energy parts), and no genre templates. A comparison on reference tracks showed our worst label miss: a long bass-out break before a drop is called Build.

A DJ uses these names to find where to mix in (an instrumental groove, not a sung verse), where to drop a track (after a buildup) and where not to talk over the vocal. Better names make Smart Cues, Automix and the phrase flags more useful without changing where the cuts are.

## What Changes

- **Fifteen section kinds** in two families plus Trim:
  - Song parts: Intro, Verse, Pre-Chorus, Chorus, Post-Chorus, Bridge, Instrumental, Interlude, Outro.
  - Energy parts: Break, Breakdown, Buildup, Drop, Groove.
  - Trim: sound before the first bar of music or after the music ends (count-in, silence, noise, a stray bar).
- **Vocals pick the family.** Each section's share of vocals (from the vocal pass already used for Vocals › Bar) decides whether it is named as a song part (sung: Verse, Pre-Chorus, Chorus, Post-Chorus, Bridge) or an energy part (not sung: Groove, Drop, Instrumental, Interlude). Intro, Outro, Break, Breakdown, Buildup and Trim are named the same either way. The vocal pass runs as part of analysis, so every analysed track has it, not only with Vocals › Bar on.
- **No genre templates.** Labels come from the music (levels, drums, bass, vocals, harmony, repeats), never from genre tags.
- **Sharper energy names:**
  - Break: a short stop (up to 4 bars) where the rhythm carries on; Breakdown: 8 bars or more with drums and bass out.
  - Buildup: only the rising last part before a Drop (at most 8 bars, or 16 when it rises the whole way); a longer bass-out part before it is a Breakdown.
  - Groove: a repeating, full section without vocals that isn't the peak; Drop: the peak, usually after a Buildup or Break.
  - Instrumental: the song's melody played without vocals, inside a sung track; Interlude: a short quieter part between song parts.
- **Sharper song names:**
  - Chorus: the sung part that comes back most and is loudest of the sung parts; Verse: sung, coming back with other words (lower than the chorus).
  - Pre-Chorus: a sung part of 4 to 8 bars that rises into every chorus; Post-Chorus: a part right after a chorus that repeats its hook.
  - Bridge: a part heard once, late in a song, unlike the verse and chorus.
- **Trim** replaces the lead-in that today counts as part of the Intro, and the tail after the last bar.
- **Sections and phrases.** A section keeps its whole length (few long sections, as now); 16-bar phrase ticks inside it, counted from the section's start, show the phrase lengths the DJ mixes on. The ticks also drive the deck countdown ("Groove · 8 bars left").
- **Short tab names** where space is tight: Intro, Verse, Pre, Chorus, Post, Bridge, Inst, Inter, Break, Brkdn, Build, Drop, Groove, Outro, Trim.
- **The DJ's word stands.** Right-click a section on the overview › Rename to any of the fifteen; renamed sections are stored and found again from the grid like the rest, and analysis never changes them.
- **Imports keep their names.** rekordbox and other phrase imports map to the closest kind (rekordbox Up = Buildup, Down = Breakdown, Bridge = Bridge) instead of today's seven.
- **Older names still read.** Phrases stored with the old names keep working: Build reads as Buildup; Chorus and Breakdown are named again on the next analysis.

## Out of scope

- Moving cut points (the segmentation stays as it is; phrase-bench tunes it separately).
- Genre or language specific models.
- Reading another app's sections (they are not stored in a form openDJ can read).

## Capabilities

### Modified Capabilities

- `track-analysis`: fifteen section kinds, vocal-led families, Trim, renaming.
- `waveforms`: colours and tab names for the new kinds, 16-bar phrase ticks.

## Impact

- `crates/engine/src/phrases.rs` (kinds, labelling), `crates/engine/src/vocals.rs` (run in analysis), `crates/app` analysis queue, phrase colours in the waveform shader and the 2-Deck phrase bar, Smart Cues slot rules (add-smart-cues reads the new names), import mappings.
- Analysis takes longer by one vocal pass per track (the Spleeter vocal network alone, as Vocals › Bar does today).
