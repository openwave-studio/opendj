//! Session tracks on decks. A deck plays one Session track
//! (`[ChannelN],live_input` = [`SESSION_TRACK_LIVE`], the track in
//! `[ChannelN],session_track`, 1 + its number) or the Session mix
//! ([`SESSION_LIVE`]). A track on a deck has one fader: the deck's. Its
//! Session fader follows the deck's, and moving the Session's (on screen or
//! on Push) moves the deck's. Track numbers on decks follow tracks that come
//! and go, and a closed Session leaves its decks empty.

use opendj_control::{ControlHandle, ControlRegistry};
use opendj_engine::inputs::{SESSION_LIVE, SESSION_TRACK_LIVE};
use opendj_studio_engine::control::{Controls, Mix};

const DECKS: usize = opendj_engine::NUM_DECKS;

struct Link {
    live: ControlHandle,
    track: ControlHandle,
    volume: ControlHandle,
    /// The track it showed, and both faders, as last seen.
    seen: Option<(usize, f32, f64)>,
}

pub(crate) struct DeckLinks {
    decks: Vec<Link>,
}

impl DeckLinks {
    pub(crate) fn new(reg: &ControlRegistry) -> Self {
        let decks = (1..=DECKS)
            .map(|d| {
                let g = format!("[Channel{d}]");
                Link {
                    live: reg.free(&g, "live_input"),
                    track: reg.free(&g, "session_track"),
                    volume: reg.free(&g, "volume"),
                    seen: None,
                }
            })
            .collect();
        Self { decks }
    }

    /// The Session track deck `d` (0 to 3) plays on its own.
    fn shown(&self, d: usize, tracks: usize) -> Option<usize> {
        let l = &self.decks[d];
        let t = l.track.get().round() as usize;
        (l.live.get().round() as usize == SESSION_TRACK_LIVE && t > 0 && t <= tracks).then(|| t - 1)
    }

    /// Keeps each shown track's two faders as one. A deck that just took a
    /// track starts at the track's Session level.
    pub(crate) fn sync(&mut self, c: &Controls, tracks: usize) {
        for d in 0..DECKS {
            let shown = self.shown(d, tracks);
            let l = &self.decks[d];
            let seen = match shown {
                None => None,
                Some(t) => {
                    let session = c.mix(t, Mix::Volume);
                    let deck = l.volume.get();
                    match l.seen {
                        Some((was, s, _)) if was == t && s != session => {
                            l.volume.set(f64::from(session));
                            Some((t, session, f64::from(session)))
                        }
                        Some((was, _, v)) if was == t && v != deck => {
                            c.set_mix(t, Mix::Volume, deck as f32);
                            Some((t, deck as f32, deck))
                        }
                        Some((was, s, v)) if was == t => Some((t, s, v)),
                        _ => {
                            l.volume.set(f64::from(session));
                            Some((t, session, f64::from(session)))
                        }
                    }
                }
            };
            self.decks[d].seen = seen;
        }
    }

    /// The first deck's MIDI Session track, for keyboards while the Session
    /// isn't on screen and no deck plays an instrument plug-in.
    pub(crate) fn keys_track(&self, c: &Controls, tracks: usize) -> Option<usize> {
        let instrument = self
            .decks
            .iter()
            .any(|l| matches!(l.live.get().round() as usize, 3 | 12..=14));
        if instrument {
            return None;
        }
        let infos = c.tracks();
        (0..DECKS).filter_map(|d| self.shown(d, tracks)).find(|&t| {
            infos
                .get(t)
                .is_some_and(|i| i.sound != opendj_studio_engine::clip::Sound::Audio)
        })
    }

    /// After a track came in at `at` (`insert`) or left from there: decks
    /// keep showing the same tracks, and one showing the track that left
    /// is emptied.
    pub(crate) fn tracks_moved(&mut self, at: usize, insert: bool) {
        for l in &mut self.decks {
            let t = l.track.get().round() as usize;
            if t == 0 {
                continue;
            }
            let track = t - 1;
            if insert && track >= at {
                l.track.set((t + 1) as f64);
            } else if !insert && track == at {
                l.track.set(0.0);
                if l.live.get().round() as usize == SESSION_TRACK_LIVE {
                    l.live.set(0.0);
                }
            } else if !insert && track > at {
                l.track.set((t - 1) as f64);
            }
            l.seen = None;
        }
    }

    /// The Session closed: decks playing it or one of its tracks are
    /// emptied, so nothing is left playing silence on them.
    pub(crate) fn release(&mut self) {
        for l in &mut self.decks {
            let live = l.live.get().round() as usize;
            if live == SESSION_LIVE || live == SESSION_TRACK_LIVE {
                l.live.set(0.0);
            }
            l.track.set(0.0);
            l.seen = None;
        }
    }
}
