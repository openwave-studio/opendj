---
title: Guitar
---

openDJ can play a guitar on the instrument deck, through a small pedalboard
built in: a noise gate, a drive, an amp, a cabinet and an output level, with
a tuner on top. It plays in the mix like any deck, through the deck's
effects and fader.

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

## The pedals

The pedals run left to right in the order the sound goes through them.
Each has an LED and a footswitch that turns it on and off.

- **GATE** silences hum and hiss between notes. The knob sets how quiet
  the guitar must get before the gate closes.
- **DRIVE** sets how hard the guitar hits the amp, from -24 to +24 dB.
- **AMP** plays an amp capture: a `.nam` file (Neural Amp Modeler).
  Click **Load…** to pick one. **‹ ›** step through the other captures in
  the same folder, and **✕ Remove** takes it off. Captures at another
  sample rate are resampled, and every capture is levelled to the same
  loudness so switching doesn't jump in volume.
- **CAB** plays a speaker cabinet from an impulse response (a short WAV,
  FLAC or AIFF file), picked and stepped the same way. When a capture
  already includes its cabinet, the CAB pedal turns off on its own;
  turn it back on to stack both.
- **LEVEL** sets the output level. Its footswitch is the tuner's.

The amp and cabinet you picked load again next time you load the guitar.

## Tuner

Press **TUNE** in the strip on top, or the **LEVEL** footswitch. The strip
shows the note, how far off it is in cents and its pitch; it turns green
within 3 cents. While **MUTE** is lit the deck is silent as you tune.
The reference A (440 Hz by default) is in **Guitar setup**.

## Controllers

Every pedal is a control in `[Instrument1]`, so it can be mapped to a
controller like any other: `guitar_gate`, `guitar_gate_threshold`,
`guitar_drive`, `guitar_drive_on`, `guitar_amp`, `guitar_cab`,
`guitar_level`, `tuner` and `tuner_mute`. See the
[list of supported controls](https://github.com/openwave-studio/opendj/blob/main/website/docs/supported-controls.txt).
