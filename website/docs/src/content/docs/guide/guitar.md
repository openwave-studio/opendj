---
title: Guitar
---

openDJ can play a guitar on the instrument deck, through a rig built in: a
noise gate, an octave pedal, an amp, a tone stack, a cabinet, low and high
cuts and an output level, with a tuner on its own page. It plays in the mix
like any deck, through the deck's effects and fader.

## Plug in and load

1. Plug the guitar into an instrument (Hi-Z) input on your audio interface.
2. Click **Jam** in the rail at the far left and drag **Guitar** onto a
   deck (or double-click it).
3. The first time, **Guitar setup** opens over the deck: pick the
   **Interface** and the **Audio in** the guitar is on. **SETUP** in the
   deck's title opens it again. The input is kept for next time.

The guitar uses the instrument slot, so it takes the place of an
instrument plugin or a hardware synth; loading one of those later takes
the guitar off. The deck's title shows how late the guitar sounds, in ms,
from the input to the outputs. A smaller audio buffer (Settings › Audio)
makes it shorter.

## The knobs

The deck looks like an instrument's: **PLAY** shows eight knobs, **TUNE**
the tuner.

- **Input** sets how hard the guitar hits the amp, from -24 to +24 dB.
- **Gate** sets how quiet the guitar must get before the noise gate closes.
- **Bass**, **Middle** and **Treble** shape the sound after the amp, flat
  at 5. The round **EQ** button in the bottom row turns them on and off.
- **Low cut** and **High cut** trim rumble and fizz after the cabinet.
- **Output** sets the level.

The bottom row:

- **GATE**: its light turns the gate on and off, **‹ ›** set the
  threshold in 2 dB steps.
- **AMP** plays an amp capture: a `.nam` file (Neural Amp Modeler). Click
  the tile's name to pick one. Captures at another sample rate are
  resampled, and every capture is levelled to the same loudness so
  switching doesn't jump in volume.
- **CAB** plays a speaker cabinet from an impulse response (a short WAV,
  FLAC or AIFF file). When a capture already includes its cabinet, CAB
  turns off on its own; turn it back on to stack both.
- **OCT** adds the guitar one octave down (**-1**) or up (**+1**); drag
  **Mix** to set how much.

Each tile's light turns it on and off.

## Rigs, amps and cabinets

The box in the middle of the deck's title is the rig: an amp, a cabinet and
every knob, saved under a name. **‹ ›** step through your rigs, and the
heart saves the sound (over the rig playing, or under a new name). A `*`
after the name means a knob or a file moved since.

Click the name to open the picker:

- **RIGS** lists your rigs. Hover one and click its ✕ to delete it.
- **AMPS** and **CABS** list your folders on the left and their files on
  the right; click a file to hear it. **+ Add folder…** adds a folder, and
  the folder of any file you load joins on its own. **Load a file…** picks
  one file anywhere. The search looks through every folder.

The rig, or the amp and cabinet, you played last load again next time you
load the guitar.

## Amp and Cab on Session tracks

The amp and the cabinet are also built-in devices for any Session or
openDJ Studio track: drag **Amp** or **Cab** from the audio effects in the
Jam list (or Studio's browser) onto a track, like Saturator or EQ. The chip in the device's title shows the file it plays;
click it to pick a `.nam` capture (Amp) or an impulse response (Cab).
Changing the file keeps the knobs.

- **Amp**: Input, Bass, Middle, Treble and Output.
- **Cab**: Low cut, High cut and Output.

Put Amp then Cab on an audio track that listens to your guitar input, or
on a recorded clip to re-amp it. The set keeps each device's file and
reads it again when it opens.

## Tuner

Click **TUNE** next to PLAY. The page shows the note, how far off it is in
cents and its pitch; it turns green within 3 cents. While **MUTE** is lit
the deck is silent as you tune. The tuner only listens on this page. The
reference A (440 Hz by default) is in **Guitar setup**.

## Controllers

Every knob and switch is a control in `[Instrument1]`, so it can be mapped
to a controller like any other: `guitar_gate`, `guitar_gate_threshold`,
`guitar_drive`, `guitar_amp`, `guitar_eq`, `guitar_bass`,
`guitar_middle`, `guitar_treble`, `guitar_cab`, `guitar_low_cut`,
`guitar_high_cut`, `guitar_oct`, `guitar_oct_shift`, `guitar_oct_mix`,
`guitar_level`, `tuner` and `tuner_mute`. See the
[list of supported controls](https://github.com/openwave-studio/opendj/blob/main/website/docs/supported-controls.txt).
