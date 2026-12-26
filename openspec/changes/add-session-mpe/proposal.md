# Proposal

Planned for: **v0.9.9 · More test releases before 1.0** (a user request after a talk on the iPad Session page's pads, issue #1927, 2026-12-26)

## Why

The iPad Session page's Keys pads follow every finger on its own. Sliding a finger sideways bends that one note, moving it up or down changes its tone, and a Pencil gives its pressure. The Session cannot carry any of that to an instrument note by note:

- `Controls::note` plays a pitch at a velocity, and there is no way to change a note once it has started.
- Plug-ins get notes on MIDI channel 1 only, so a pitch bend or CC74 moves every held note together.
- Polyphonic aftertouch reaches CLAP and VST3 plug-ins as per-note pressure. That is the only per-note expression they receive today.

MPE (MIDI Polyphonic Expression) is the standard way to do this. Each note plays on its own MIDI channel, so the channel's pitch bend, CC74 (slide) and channel pressure belong to that note only. CLAP and VST3 also have their own per-note expressions for the same three things.

## What Changes

- **`Controls::note_expression(track, pitch, bend, slide, pressure)`** moves a held note. `bend` is in semitones from the pressed pitch, and `slide` and `pressure` run from 0 to 1. It is real-time safe and keyed by the pitch that `Controls::note` started. The phone remote and, later, MPE controllers call it.
- **An MPE switch on the instrument device** (its card in the device bar), saved in the Session file and Live sets. When it is on, each live note gets its own member channel (an MPE lower zone, channels 2 to 16, bend range ±48 semitones), and the track's instrument first receives the MPE Configuration Message. When it is off, nothing changes from today: expression falls back to channel pitch bend, CC74 and channel pressure while the track holds one note.
- **Plug-ins hear it in their own terms:**
  - CLAP gets note expressions: Tuning, Brightness and Pressure.
  - VST3 gets note expression values (Tuning and Brightness) and per-note pressure where the plug-in offers them; others, such as most JUCE synths, get MPE MIDI through their MIDI mapping.
  - AU and every MIDI-only path, including a track's MIDI To port, get MPE MIDI.
- **MIDI effects pass expression through.** A note made by Scale, Chord or Arp follows the key that made it. Every note of a chord bends together with its key, and an arpeggio note takes its key's expression when it starts.
- **Built-in instruments** read bend and pressure in a later step: Simpler first, then the Analog synth.

## Capabilities

### New Capabilities

- `session-mpe`: per-note expression for Session tracks.

## Impact

- `studio-engine`:
  - `Command::Expression`.
  - Each track's channel allocator and expression state.
  - The MIDI effects path tags each note with its source key.
  - `.odset` and `.als` gain a per-device `mpe` flag; MIDI To keeps member channels.
- `plugin-host`: an expression event kind in the shared-memory note queue (`shm::Midi`) keeps its format; CLAP reads note dialects, VST3 note ids, note expression and per-channel MIDI mapping.
- `app`: the device card's MPE switch, and the phone remote's handler calling `note_expression`.
- No change for tracks with MPE off, or for decks.
