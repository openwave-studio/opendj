//! MPE (MIDI Polyphonic Expression) as the plug-in formats take it: each
//! note on its own member channel, whose pitch bend, CC74 and channel
//! pressure move that note only. A format with per-note expressions of its
//! own (CLAP, VST3) gets them instead of the MIDI.
//!
//! Only once the MPE Configuration Message (RPN 6 on channel 1) has set
//! up a lower zone: until then, and after it ends the zone, every channel
//! is plain MIDI as before (a keyboard on channel 2 bends by its synth's
//! own range).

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

/// The lower zone and the keys held on each MIDI channel, kept from the
/// messages that pass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Held {
    keys: [u128; 16],
    /// Member channels of the lower zone (2 to 1 + this); 0, none.
    zone: u8,
    /// Channel 1's registered parameter, picked by CC101 and CC100.
    rpn: [u8; 2],
    /// Each member channel's last moves (bend, slide, pressure), sent
    /// before its note starts, as MPE senders do: they reach the note as
    /// its first expressions once it does.
    last: [[Option<Move>; 3]; 16],
}

impl Held {
    /// Takes up a note on or off, the zone's set-up and all notes off.
    pub fn note(&mut self, m: &Midi) {
        let ch = usize::from(m.data[0] & 15);
        if let Some((_, key, _)) = m.as_note_on() {
            self.keys[ch] |= 1 << (key & 127);
        } else if let Some((_, key)) = m.as_note_off() {
            self.keys[ch] &= !(1 << (key & 127));
        } else if m.data[0] & 0xF0 == 0xB0 {
            match m.data[1] {
                // All sound off, all notes off.
                120 | 123 => self.keys[ch] = 0,
                101 if ch == 0 => self.rpn[0] = m.data[2],
                100 if ch == 0 => self.rpn[1] = m.data[2],
                // RPN 6, the MPE Configuration Message: how many member
                // channels the lower zone has.
                6 if ch == 0 && self.rpn == [0, 6] => {
                    self.zone = m.data[2].min(15);
                    self.last = Default::default();
                }
                _ => {}
            }
        }
    }

    /// Forgets every held key (a reset).
    pub fn clear(&mut self) {
        self.keys = [0; 16];
    }

    /// The keys held on `channel`.
    pub fn keys(&self, channel: u8) -> impl Iterator<Item = u8> {
        let mut bits = self.keys[usize::from(channel & 15)];
        std::iter::from_fn(move || {
            (bits != 0).then(|| {
                let key = bits.trailing_zeros() as u8;
                bits &= bits - 1;
                key
            })
        })
    }

    /// The move `m` is for the notes on its member channel, with the zone
    /// set up, kept as the channel's last; None for anything else (the
    /// master channel, channel 1, bends every note: it stays MIDI). With
    /// no note held yet it moves nothing now, but the note that starts
    /// there takes it up ([`Held::starting`]).
    pub fn member_move(&mut self, m: &Midi) -> Option<(u8, Move)> {
        let ch = m.data[0] & 15;
        if ch == 0 || ch > self.zone {
            return None;
        }
        let (slot, mv) = match m.data[0] & 0xF0 {
            0xE0 => {
                let v = (u16::from(m.data[2] & 127) << 7 | u16::from(m.data[1] & 127)) as f64;
                (0, Move::Tuning((v - 8192.0) / 8192.0 * BEND_RANGE))
            }
            0xB0 if m.data[1] == 74 => (1, Move::Brightness(f64::from(m.data[2] & 127) / 127.0)),
            0xD0 => (2, Move::Pressure(f64::from(m.data[1] & 127) / 127.0)),
            _ => return None,
        };
        self.last[usize::from(ch)][slot] = Some(mv);
        Some((ch, mv))
    }

    /// The moves a note starting on `channel` takes up first.
    pub fn starting(&self, channel: u8) -> impl Iterator<Item = Move> + '_ {
        let ch = usize::from(channel & 15);
        let on = ch != 0 && ch <= usize::from(self.zone);
        self.last[ch].iter().flatten().copied().filter(move |_| on)
    }
}

/// The MPE Configuration Message for a lower zone of `members` channels,
/// on channel 1.
pub fn configuration(members: u8) -> [[u8; 3]; 3] {
    [[0xB0, 101, 0], [0xB0, 100, 6], [0xB0, 6, members.min(15)]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(data: [u8; 3]) -> Midi {
        Midi { frame: 0, data }
    }

    #[test]
    fn without_a_zone_every_channel_is_plain_midi() {
        let mut held = Held::default();
        held.note(&Midi::note_on(0, 2, 60, 100));
        assert!(held.member_move(&m([0xE2, 0, 96])).is_none());
    }

    #[test]
    fn member_channel_moves_name_their_notes() {
        let mut held = Held::default();
        for c in configuration(15) {
            held.note(&m(c));
        }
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
        assert!(held.member_move(&m([0xE0, 0, 96])).is_none());
        // All notes off clears the channel.
        held.note(&m([0xB2, 123, 0]));
        assert_eq!(held.keys(2).count(), 0);
        // The zone ends: plain MIDI again.
        for c in configuration(0) {
            held.note(&m(c));
        }
        assert!(held.member_move(&m([0xE2, 0, 96])).is_none());
    }

    #[test]
    fn a_move_before_its_note_is_the_notes_first() {
        let mut held = Held::default();
        for c in configuration(15) {
            held.note(&m(c));
        }
        assert_eq!(
            held.member_move(&m([0xE3, 0, 96])),
            Some((3, Move::Tuning(24.0)))
        );
        held.note(&Midi::note_on(0, 3, 60, 100));
        assert_eq!(held.starting(3).collect::<Vec<_>>(), [Move::Tuning(24.0)]);
        assert_eq!(held.starting(4).count(), 0);
    }
}
