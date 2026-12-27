# Design

## The API

`Controls::note_expression(track: usize, pitch: u8, bend_semitones: f32, slide: f32, pressure: f32)` moves a held note. The iPad thread agreed this signature on 2026-12-26.

- The values are absolute, not deltas. `pitch` is the key passed to `Controls::note`. Two fingers on one pitch share a voice, which keeps today's rule of one note per pitch per track.
- Expression does not go on the 256-slot command ring, which launches and scenes share. Each track has a fixed table of 128 pitches. Each entry holds the bend, slide and pressure as atomics plus a dirty bit. The call writes the table and sets the track's "expression waiting" flag. At the start of each block, the audio thread reads the dirty entries.
- A flood of moves therefore costs nothing extra, and it never pushes a launch out of the ring.
- An entry for a pitch that isn't held is cleared and ignored.

## One place notes leave a track

Notes leave the engine by two paths today:

- `play_note`: live keys with no MIDI effects.
- The events loop: clip notes, and everything after `midi_effects`.

Each path builds note bytes three ways: for the MIDI To port, for a plug-in and for a built-in instrument. Both paths will call a single new `Column::emit_note(frame, pitch, velocity, source)`. That function owns:

- the voice table
- the channel choice
- the channel's clean start
- All Notes Off

Clip notes come in with source 255 (none) and play on the master channel (1). Only live keys get member channels, because only live keys can move.

## Voices and channels

Each `Column` gets a fixed voice table (`MAX_LIVE` entries). An entry holds the output pitch, the source key, the member channel and the last values sent.

- **With MPE on**, a note on works like this:
  - It takes the free member channel (2 to 16) that was released longest ago, the usual MPE rotation.
  - If all 15 are busy, it steals the oldest voice: note off first.
  - The channel's last bend, CC74 and pressure are sent only if they aren't already at rest. The track remembers what each channel was last sent.
  - Note off frees the channel.
  - All Notes Off and a route change send a note off for every voice in the table, on its own channel. They no longer send only CC123 on channel 1.
- **With MPE off**, notes stay on channel 1. Expression is sent as channel pitch bend (±2 semitones), CC74 and channel pressure, but only while the track holds exactly one source key. The count is of held keys, not output voices, so a chord from one key still bends. This moves the iPad thread's stand-in fallback into the engine.
- **Setup:** when MPE turns on or the instrument starts, the instrument gets the MPE Configuration Message: RPN 6 = 15 on channel 1, which is 4 CCs. An MPE receiver then sets ±48 semitones on its member channels by itself, so there is no RPN 0 per channel.
- **Each block:** at most one value per voice and kind is sent, and only when it has changed. Notes are queued ahead of expression. When the shared-memory queue's 128 events would overflow, expression is dropped first, never a note.

## Through the MIDI effects

Today every hop copies only the note: `push(out, beat, note)`, the `Later` queue, `Voices::on/off`, `moved[p]`, the Arp's `held`, the rack's `run_notes` (`add(out, e.beat, e.note)`) and the engine's `Kind::On(p, v)`.

- `midifx::NoteEvent` gets `src: u8` (the source pitch; 255 = none), and `push` takes it.
- `Voices` keeps `src: [u8; 128]` for the output pitch's source.
- `Kind::On` carries the source too.
- `Column.live` becomes `(pitch, velocity, src)` pairs; a live key is its own source.

What each effect does with the tag:

- **Scale, Pitch, Velocity, Random and Note Length:** keep the source.
- **Chord:** every note it makes keeps the source, so the whole chord glides with its key.
- **Arp:** each note keeps the source of the held key it came from.
- **Note Echo:** echoes keep the source while the key is held. An echo that sounds after its key is released carries 255.

Expression for a key applies to every voice with that source.

## To plug-ins

`shm::Midi` stays `{frame, data: [u8; 3]}`. Member channels are plain MIDI, and the helper keeps the status byte's channel end to end.

- **CLAP.** The host stops offering a fixed `CLAP | MIDI` and adds `MIDI_MPE` to its supported dialects. When the plug-in activates, the helper reads the dialects of the plug-in's input note port.
  - If the plug-in supports the CLAP dialect:
    - Member-channel pitch bend becomes `NoteExpressionType::Tuning`, in semitones.
    - CC74 becomes `Brightness`.
    - Channel pressure becomes `Pressure`.
    - That raw MIDI is not also passed on. Tuning adds to bend, so passing both would bend the note twice.
    - Poly AT keeps its current double path. It is a level, so sending it twice is harmless.
  - Otherwise the plug-in gets the raw MPE MIDI only.
  - The helper reports `MIDI_MPE` support back to studio-engine through the shared header.
- **VST3.** The helper keeps a fixed 16 × 128 table that maps a channel and key to the noteId set at note on (today it sends -1).
  - If the controller implements `INoteExpressionController` and lists Tuning:
    - bend → `kNoteExpressionValueEvent` with `kTuningTypeID` (normalised as `0.5 + semitones / 240`)
    - CC74 → `kBrightnessTypeID`
    - pressure → `PolyPressureEvent` with the noteId, the path vst3.rs already uses (`kExpressionTypeID` is CC11-style expression, not pressure)
  - If not (most JUCE synths), `MidiMap` maps member-channel bend, CC74 and pressure through `getMidiControllerAssignment(0, ch, ..)` for channels 1 to 15, not only channel 0.
- **AU and Pd** get the MIDI as it is. `MusicDeviceMIDIEvent` keeps the channel.
- **MIDI To port** (`crates/studio/src/midi.rs`): it overwrites the channel with the track's own today. With MPE on, `MidiOut` carries a "keep channel" flag, and member channels are counted from the track's channel (the lower zone starts one above it). An instrument plug-in's own MIDI out stays on one channel. Only notes the engine sends carry MPE.

## The switch

`mpe: bool` is per device, on `DeviceInfo`, with `#[serde(default, skip_serializing_if = "Not::not")]`. That is the pattern `clip.rs` already uses, and older `.odset` files read as off.

- Live stores MPE on the plug-in device, so `als.rs` reads it and `als_write.rs` writes it. Which element holds it is checked against a set saved with MPE on, before the code is written.
- The track's voices use MPE when its instrument device has it on. Swapping the instrument takes the new device's flag.
- It shows as an "MPE" pill on the instrument's device card, with the tooltip "Each note bends on its own". It also shows on the Session deck face's instrument title.
- A CLAP plug-in that reports `MIDI_MPE` turns it on when added. Anything else starts off. Note expressions alone don't count, because every CLAP-dialect plug-in has them.

## Tests

- The voice table rotates and steals. 15 notes on in the block that turns MPE on all arrive.
- With MPE off, the one-held-key fallback holds through a Chord device.
- Stopping with three MPE notes held ends every one, on its own channel.
- A Chord's and an Arp's notes carry their source, and an echo after release carries 255.
- CLAP: no raw member-channel bend reaches a CLAP-dialect plug-in, and Tuning is right in semitones.
- VST3: noteId table, Tuning normalisation, and the per-channel `IMidiMapping` path.
- MIDI To keeps member channels with MPE on.
- `.odset` round trip, with old files read as off.

## Not in this change

- Recording expression into clips and drawing it in the piano roll (Studio).
- MPE MIDI keyboards as input (Settings › Controllers).
- An upper zone.
- MIDI 2.0.
- MPE on a plug-in's own MIDI out.
