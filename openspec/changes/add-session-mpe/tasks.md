# Tasks

## 1. The API and mono bend

- [x] 1.1 `Controls::note_expression` with a per-track expression table read each block (not the command ring); with MPE off, channel bend (±2), CC74 and pressure while the track holds one source key (test: through a Chord device)
- [ ] 1.2 The phone remote's note.move calls `note_expression` (the iPad Session page thread)

## 2. Plug-in delivery spike

- [x] 2.1 CLAP: read the plug-in's note dialects; CLAP dialect gets member-channel bend, CC74 and pressure as Tuning, Brightness and Pressure with no raw copy, others raw MPE MIDI; `MIDI_MPE` offered (reporting it back is part of 3.2) (test: `mpe::Held`)
- [x] 2.2 VST3: noteId table; note expression Tuning and Brightness plus poly pressure when the controller has `INoteExpressionController`, else per-channel `IMidiMapping` on channels 1-15 (tests: table, normalisation, mapping)
- [ ] 2.3 Mac check by ear with one CLAP and one JUCE VST3 MPE synth (for example Surge XT and Vital), once 3.1 sends member channels

## 3. MPE voices

- [ ] 3.1 `Column::emit_note` for both note paths; voice table with member channels 2-16, rotation and stealing, clean channel start, MPE Configuration Message, changed values only, notes ahead of expression; All Notes Off per voice (tests: rotation, 15 notes in one block, stop ends every note)
- [ ] 3.2 `mpe` on `DeviceInfo` (saved in `.odset`, read and written in `.als`); a CLAP plug-in reporting MIDI-MPE turns it on when added (test: round trip, old files off)
- [ ] 3.3 Source tags through every MIDI effect and the rack (`NoteEvent.src`, `Voices.src`, `Kind::On`); echoes after release carry none (tests per effect)
- [ ] 3.4 MIDI To keeps member channels with MPE on, counted from the track's channel (test)

## 4. App

- [ ] 4.1 The MPE pill on the instrument's device card and on the Session deck face's title

## 5. Built-in instruments

- [ ] 5.1 Simpler: bend and pressure per voice
- [ ] 5.2 The Analog synth: bend, slide (filter) and pressure per voice
