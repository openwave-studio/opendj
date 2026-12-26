//! MPE (MIDI Polyphonic Expression) as the plug-in formats take it: each
//! note on its own member channel (2 to 16), whose pitch bend, CC74 and
//! channel pressure move that note only. A format with per-note
//! expressions of its own (CLAP, VST3) gets them instead of the MIDI.

use crate::shm::Midi;

/// The MPE bend range on a member channel, in semitones either way.
pub const BEND_RANGE: f64 = 48.0;

/// What a member channel's message does to its notes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// Pitch bend: semitones from the note's pitch.
    Tuning(f64),
    /// CC74, 0..1.
    Brightness(f64),
    /// Channel pressure, 0..1.
    Pressure(f64),
}

/// The keys held on each MIDI channel, by bit, kept from the notes that
/// pass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Held([u128; 16]);

impl Held {
    /// Takes up a note on or off.
    pub fn note(&mut self, m: &Midi) {
        if let Some((ch, key, _)) = m.as_note_on() {
            self.0[usize::from(ch)] |= 1 << (key & 127);
        } else if let Some((ch, key)) = m.as_note_off() {
            self.0[usize::from(ch)] &= !(1 << (key & 127));
        }
    }

    /// The keys held on `channel`.
    pub fn keys(&self, channel: u8) -> impl Iterator<Item = u8> {
        let mut bits = self.0[usize::from(channel & 15)];
        std::iter::from_fn(move || {
            (bits != 0).then(|| {
                let key = bits.trailing_zeros() as u8;
                bits &= bits - 1;
                key
            })
        })
    }

    /// The move `m` is for the notes held on its member channel. None for
    /// anything else, or for a channel holding no note. The master channel
    /// (1) bends every note, so it stays MIDI.
    pub fn member_move(&self, m: &Midi) -> Option<(u8, Move)> {
        let ch = m.data[0] & 15;
        if ch == 0 || self.0[usize::from(ch)] == 0 {
            return None;
        }
        let mv = match m.data[0] & 0xF0 {
            0xE0 => {
                let v = (u16::from(m.data[2] & 127) << 7 | u16::from(m.data[1] & 127)) as f64;
                Move::Tuning((v - 8192.0) / 8192.0 * BEND_RANGE)
            }
            0xB0 if m.data[1] == 74 => Move::Brightness(f64::from(m.data[2] & 127) / 127.0),
            0xD0 => Move::Pressure(f64::from(m.data[1] & 127) / 127.0),
            _ => return None,
        };
        Some((ch, mv))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_channel_moves_name_their_notes() {
        let mut held = Held::default();
        let m = |data| Midi { frame: 0, data };
        // Nothing held on channel 3: left as MIDI.
        assert!(held.member_move(&m([0xE2, 0, 96])).is_none());
        held.note(&Midi::note_on(0, 2, 60, 100));
        held.note(&Midi::note_on(0, 2, 64, 100));
        assert_eq!(held.keys(2).collect::<Vec<_>>(), [60, 64]);
        assert_eq!(
            held.member_move(&m([0xE2, 0, 96])),
            Some((2, Move::Tuning(24.0)))
        );
        assert_eq!(
            held.member_move(&m([0xB2, 74, 127])),
            Some((2, Move::Brightness(1.0)))
        );
        assert_eq!(
            held.member_move(&m([0xD2, 0, 0])),
            Some((2, Move::Pressure(0.0)))
        );
        // Another controller, and the master channel, stay MIDI.
        assert!(held.member_move(&m([0xB2, 1, 64])).is_none());
        held.note(&Midi::note_on(0, 0, 60, 100));
        assert!(held.member_move(&m([0xE0, 0, 96])).is_none());
        held.note(&Midi::note_off(0, 2, 60));
        held.note(&Midi::note_off(0, 2, 64));
        assert!(held.member_move(&m([0xE2, 0, 96])).is_none());
    }
}
