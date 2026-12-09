//! The faces of decks that play a Session track on its own: the track's
//! chain as chips, the picked device's knobs (the instrument at first), and
//! on a MIDI track SCALE, CHORD and ARP, the parts of its Scale · Chord ·
//! Arp rack (a MIDI Effect Rack put before the instrument on the first
//! press).

use std::rc::Rc;

use opendj_studio_engine::clip::{DeviceInfo, Sound};
use opendj_studio_engine::control::Controls;
use opendj_studio_engine::devices::Settings;
use opendj_studio_engine::plugins::Plugins;
use opendj_studio_engine::rack::{self, Kind, ARP_AT, CHORD_AT, ON, SCALE_AT, SCALE_CHORD_ARP};
use slint::{Color, Model, ModelRc, VecModel};

use crate::session::{device_rows, show_rows, with_running, DevRow};
use crate::{DeckFace, SessionDevice, SessionKnob, SessionTrack, SessionUi};

const DECKS: usize = opendj_engine::NUM_DECKS;

/// The rack's parts in the order the deck shows them: Scale, Chord, Arp.
const PARTS: [usize; 3] = [SCALE_AT, CHORD_AT, ARP_AT];

/// One deck's face, as last shown.
#[derive(Default)]
struct Face {
    track: Option<usize>,
    /// The chip picked on the deck; None for the default.
    picked: Option<usize>,
    devices: Rc<VecModel<SessionDevice>>,
    knobs: Vec<Rc<VecModel<SessionKnob>>>,
    rows: Vec<DevRow>,
}

pub(crate) struct Faces {
    model: Rc<VecModel<DeckFace>>,
    faces: Vec<Face>,
}

impl Faces {
    pub(crate) fn new() -> Self {
        let faces: Vec<Face> = (0..DECKS).map(|_| Face::default()).collect();
        let model = Rc::new(VecModel::from(
            faces
                .iter()
                .map(|f| DeckFace {
                    track: -1,
                    picked: -1,
                    rack: -1,
                    devices: ModelRc::from(f.devices.clone()),
                    ..Default::default()
                })
                .collect::<Vec<_>>(),
        ));
        Faces { model, faces }
    }

    pub(crate) fn model(&self) -> ModelRc<DeckFace> {
        ModelRc::from(self.model.clone())
    }

    /// Shows each deck's track (`shown`, deck by deck); `force` reads the
    /// chains again even where the tracks stayed (the set changed).
    pub(crate) fn update(
        &mut self,
        c: &Controls,
        plugins: &Plugins,
        lanes: &VecModel<SessionTrack>,
        shown: [Option<usize>; DECKS],
        force: bool,
    ) {
        for (d, (face, t)) in self.faces.iter_mut().zip(shown).enumerate() {
            let moved = face.track != t;
            if !moved && !force {
                continue;
            }
            if moved {
                face.picked = None;
            }
            let Some(t) = t else {
                face.track = None;
                face.rows.clear();
                face.devices.set_vec(Vec::new());
                if let Some(mut row) = self.model.row_data(d) {
                    row.track = -1;
                    self.model.set_row_data(d, row);
                }
                continue;
            };
            let rows = device_rows(c, plugins, t, None);
            show_rows(&face.devices, &mut face.knobs, &face.rows, !moved, &rows);
            face.rows = rows;
            face.track = Some(t);
            let chain = c.devices(t);
            let picked = face
                .picked
                .filter(|&p| p < chain.len())
                .or_else(|| default_pick(&chain));
            let (rack, parts) =
                note_rack(&chain).map_or((-1, [false; 3]), |(at, p)| (at as i32, p));
            let row = DeckFace {
                track: t as i32,
                color: lanes
                    .row_data(t)
                    .map_or(Color::from_rgb_u8(0xB6, 0x9C, 0xFF), |l| l.color),
                midi: c.tracks().get(t).is_some_and(|i| i.sound != Sound::Audio),
                picked: picked.map_or(-1, |p| p as i32),
                devices: ModelRc::from(face.devices.clone()),
                rack,
                scale: parts[0],
                chord: parts[1],
                arp: parts[2],
            };
            let same = self.model.row_data(d).is_some_and(|old| {
                old.track == row.track
                    && old.color == row.color
                    && old.midi == row.midi
                    && old.picked == row.picked
                    && old.rack == row.rack
                    && (old.scale, old.chord, old.arp) == (row.scale, row.chord, row.arp)
            });
            if !same {
                self.model.set_row_data(d, row);
            }
        }
    }

    /// Deck `d`'s chip `device` picked.
    fn pick(&mut self, d: usize, device: usize) {
        if let Some(f) = self.faces.get_mut(d) {
            f.picked = Some(device);
        }
    }

    /// A device went in at place `at` of track `t`: picks on its decks
    /// past it move along.
    fn inserted(&mut self, t: usize, at: usize) {
        for f in self.faces.iter_mut().filter(|f| f.track == Some(t)) {
            if let Some(p) = f.picked.as_mut().filter(|p| **p >= at) {
                *p += 1;
            }
        }
    }
}

/// The chip a deck picks first: the instrument, else the first device.
fn default_pick(chain: &[DeviceInfo]) -> Option<usize> {
    chain
        .iter()
        .position(|d| {
            d.builtin.as_ref().is_some_and(Settings::is_instrument)
                || d.plugin.as_ref().is_some_and(|p| p.instrument)
        })
        .or((!chain.is_empty()).then_some(0))
}

/// The chain's Scale · Chord · Arp rack: its place, and Scale, Chord and
/// Arp on. Any MIDI Effect Rack whose first chain runs Chord, Scale and
/// Arpeggiator in its places counts, renamed or not.
fn note_rack(chain: &[DeviceInfo]) -> Option<(usize, [bool; 3])> {
    chain.iter().enumerate().find_map(|(i, d)| {
        let Some(Settings::Rack(r)) = &d.builtin else {
            return None;
        };
        let devices = &r.branches.first()?.devices;
        let named = |at: usize, name: &str| devices.get(at).is_some_and(|x| x.name == name);
        let fits = r.kind == Kind::Midi
            && named(CHORD_AT, "Chord")
            && named(SCALE_AT, "Scale")
            && named(ARP_AT, "Arpeggiator");
        fits.then(|| (i, PARTS.map(|at| devices[at].on)))
    })
}

/// Switches part `part` (0 Scale, 1 Chord, 2 Arp) of track `t`'s Scale ·
/// Chord · Arp rack. With none yet, puts one before the instrument with
/// only that part on; returns its place then.
fn toggle_part(c: &Controls, plugins: &Plugins, t: usize, part: usize) -> Option<usize> {
    let at = *PARTS.get(part)?;
    if let Some((d, parts)) = note_rack(&c.devices(t)) {
        let on = if parts[part] { 0.0 } else { 1.0 };
        c.set_device_param(t, d, rack::inner(0, at, ON), on);
        return None;
    }
    plugins.insert(t, 0, fresh_rack(part))
}

/// A new Scale · Chord · Arp rack with only part `part` on.
fn fresh_rack(part: usize) -> DeviceInfo {
    let mut r = rack::scale_chord_arp();
    for (p, at) in PARTS.iter().enumerate() {
        if p != part {
            r.set(rack::inner(0, *at, ON), 0.0);
        }
    }
    DeviceInfo {
        name: SCALE_CHORD_ARP.into(),
        kind: "Built-in".into(),
        on: true,
        plugin: None,
        builtin: Some(Settings::Rack(r)),
    }
}

/// Runs `f` on deck `deck`'s track and device `device`, then shows it.
fn on_deck(deck: i32, device: i32, f: impl FnOnce(&Controls, &Plugins, usize, usize)) {
    with_running(|r| {
        let (Ok(d), Ok(device)) = (usize::try_from(deck), usize::try_from(device)) else {
            return;
        };
        let Some(t) = r.decks.shown_on(d, r.tracks) else {
            return;
        };
        f(&r.controls, &r.plugins, t, device);
        r.checked = 0;
    });
}

/// Hooks the decks' faces up.
pub(crate) fn install(ui: &SessionUi) {
    ui.on_deck_pick(|deck, device| {
        with_running(|r| {
            if let (Ok(d), Ok(device)) = (usize::try_from(deck), usize::try_from(device)) {
                r.faces.pick(d, device);
                r.checked = 0;
            }
        })
    });
    ui.on_deck_knob(|deck, device, k, value| {
        on_deck(deck, device, |c, _, t, d| {
            let k = usize::try_from(k).unwrap_or(0);
            if let Some(b) = c.builtin(t, d) {
                if let Some(p) = b.params().get(k) {
                    c.set_device_param(t, d, k, p.at_norm(value));
                }
            } else {
                c.set_plugin_knob(t, d, k, value);
            }
        })
    });
    ui.on_deck_switch(|deck, device, k| {
        on_deck(deck, device, |c, _, t, d| {
            let k = usize::try_from(k).unwrap_or(0);
            if let Some(p) = c.builtin(t, d).and_then(|b| b.params().get(k).cloned()) {
                c.set_device_param(t, d, k, p.next());
            }
        })
    });
    ui.on_deck_window(|deck, device| {
        on_deck(deck, device, |_, plugins, t, d| {
            plugins.toggle_window(t, d);
        })
    });
    ui.on_deck_part(|deck, part| {
        with_running(|r| {
            let (Ok(d), Ok(part)) = (usize::try_from(deck), usize::try_from(part)) else {
                return;
            };
            let Some(t) = r.decks.shown_on(d, r.tracks) else {
                return;
            };
            if let Some(at) = toggle_part(&r.controls, &r.plugins, t, part) {
                r.faces.inserted(t, at);
            }
            r.checked = 0;
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built_in(name: &str, s: Settings) -> DeviceInfo {
        DeviceInfo {
            name: name.into(),
            kind: "Built-in".into(),
            on: true,
            plugin: None,
            builtin: Some(s),
        }
    }

    #[test]
    fn a_deck_picks_the_instrument_first() {
        let catalog = opendj_studio_engine::devices::catalog();
        let get = |n: &str| {
            let s = catalog.iter().find(|(x, _)| *x == n).unwrap().1.clone();
            built_in(n, s)
        };
        let chain = vec![get("Arpeggiator"), get("Simpler"), get("Reverb")];
        assert_eq!(default_pick(&chain), Some(1));
        assert_eq!(default_pick(&chain[2..]), Some(0));
        assert_eq!(default_pick(&[]), None);
    }

    #[test]
    fn the_first_press_brings_a_rack_with_only_that_part_on() {
        for part in 0..3 {
            let chain = vec![fresh_rack(part)];
            let (at, parts) = note_rack(&chain).expect("found");
            assert_eq!(at, 0);
            let want: Vec<bool> = (0..3).map(|p| p == part).collect();
            assert_eq!(parts.to_vec(), want);
        }
        // Another MIDI Effect Rack isn't taken for it.
        let other = built_in(
            "MIDI Effect Rack",
            Settings::Rack(rack::RackSettings::new(Kind::Midi)),
        );
        assert!(note_rack(&[other]).is_none());
    }
}
