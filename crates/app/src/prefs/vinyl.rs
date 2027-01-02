//! Settings › Audio › Vinyl: timecode vinyl (DVS), one deck at a time. Its
//! timecode input, the record, and how the record drives the deck.

use std::time::{Duration, Instant};

use opendj_engine::vinyl::{detect, forget, heard};
use opendj_engine::{AudioEngine, VinylFault, VinylFound};
use opendj_i18n::{tr, tr_str};

use super::*;
use crate::vinyl;

/// The row showing the timecode input's signal scope (vinyl_scope.slint).
const VINYL_SCOPE: i32 = 27;
/// Lead-in times offered, in seconds.
const LEAD_INS: [f64; 6] = [0.0, 5.0, 10.0, 15.0, 20.0, 30.0];
/// Input boosts offered, in dB (`[VinylControl],gain`).
pub(super) const BOOSTS: [f64; 5] = [0.0, 6.0, 12.0, 18.0, 24.0];
/// Where the boost is saved.
pub(super) const BOOST_KEY: &str = "vinyl_boost_db";

/// `[VinylControl],gain` for a boost of `db`.
pub(super) fn boost_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// How long Detect waits for its stretch of input before it says there is
/// no signal: the input isn't running.
const LISTEN_MOST: Duration = Duration::from_secs(4);

/// Detect listening to a deck's input.
pub(super) struct Listening {
    deck: usize,
    rate: u32,
    since: Instant,
    /// The input was heard and is being worked out.
    heard: bool,
}

/// What Detect found on a deck.
pub(super) type Found = (usize, Result<VinylFound, VinylFault>);

/// What Detect says when it found no timecode.
fn fault_text(fault: VinylFault) -> String {
    match fault {
        VinylFault::NoSignal => tr!("No signal. Play the record or CD and try again."),
        VinylFault::TooLoud => tr!(
            "Too loud. Set the mixer or interface input to Line, or lower its gain or Input boost."
        ),
        VinylFault::WeakLeft => {
            tr!("The left side is weak. Check the cable, then the headshell wires.")
        }
        VinylFault::WeakRight => {
            tr!("The right side is weak. Check the cable, then the headshell wires.")
        }
        VinylFault::Unknown => {
            tr!("No timecode found. Play the record or CD forward at normal speed and try again.")
        }
    }
}

/// What Detect says it found: the record (`name`, as the Timecode menu
/// shows it), its speed and any cable fault.
fn found_text(name: &str, found: &VinylFound) -> String {
    // A CD has no 33 or 45.
    let mut text = if found.timecode.ends_with("_cd") {
        tr!("Found {}.", name)
    } else {
        tr!(
            "Found {} at {} rpm.",
            name,
            if found.rpm45 { "45" } else { "33" }
        )
    };
    if found.swapped {
        text.push(' ');
        text.push_str(&tr!(
            "Left and right are swapped. openDJ corrects it, but check the cables."
        ));
    }
    if found.reversed {
        text.push(' ');
        text.push_str(&tr!(
            "One side is wired backward. openDJ corrects it, but check the headshell wires."
        ));
    }
    text
}

/// What `vinylcontrol_status` says, for the row under the settings.
fn status_text(status: f64) -> &'static str {
    match status.round() as i32 {
        1 => tr_str!("Reading timecode."),
        2 => tr_str!("Speed only: no position read yet, or the needle is near the record's end."),
        3 => tr_str!(
            "No signal: the needle is up, or the input is too quiet (try Phono or a boost)."
        ),
        _ => tr_str!("Off."),
    }
}

impl Prefs {
    /// Each deck's `vinylcontrol_status`, to fill the page again when one
    /// changes.
    pub(super) fn vinyl_statuses(&self) -> [f64; NUM_DECKS] {
        std::array::from_fn(|d| {
            self.registry
                .get(&format!("[Channel{}]", d + 1), "vinylcontrol_status")
                .map_or(0.0, |c| c.get())
        })
    }

    /// The input menu: "None", then each pair of channels of each input
    /// device; the saved one if it isn't plugged in. Each choice's device
    /// and first channel.
    fn vinyl_inputs(&self, deck: usize) -> (Vec<String>, Vec<(String, u16)>, usize) {
        let setup = settings::audio_setup();
        let saved = setup
            .inputs
            .iter()
            .find(|r| r.role == InputRole::VINYLS[deck]);
        let mut shown = vec![tr!("None")];
        let mut picks = vec![(String::new(), 0)];
        for d in input_devices().iter().filter(|d| d.channels >= 2) {
            for first in (0..d.channels - 1).step_by(2) {
                shown.push(format!("{} · {}", d.name, channel_names(first, 2)));
                picks.push((d.name.clone(), first));
            }
        }
        let mut chosen = 0;
        if let Some(r) = saved {
            chosen = match picks
                .iter()
                .position(|(d, c)| *d == r.device && *c == r.channel)
            {
                Some(i) => i,
                None => {
                    let name = if r.device.is_empty() {
                        tr_str!("System default")
                    } else {
                        &r.device
                    };
                    shown.push(tr!(
                        "{} · {} (not connected)",
                        name,
                        channel_names(r.channel, 2)
                    ));
                    picks.push((r.device.clone(), r.channel));
                    picks.len() - 1
                }
            };
        }
        (shown, picks, chosen)
    }

    pub(super) fn vinyl_items(&mut self) -> Vec<PrefItem> {
        let timecodes = AudioEngine::vinyl_timecodes();
        if timecodes.is_empty() {
            return vec![item(
                "",
                NOTE,
                "",
                &tr!("Timecode vinyl isn't part of this edition of openDJ."),
            )];
        }
        let deck = self.vinyl_deck.min(NUM_DECKS - 1);
        let v = vinyl::load(deck);
        let (inputs, _, input) = self.vinyl_inputs(deck);
        let wired = input > 0;
        let status = self.vinyl_statuses()[deck];
        let boost = settings::number(BOOST_KEY, 0.0);
        let mut items =
            vec![
            item(
                "",
                NOTE,
                "",
                &tr!("Beta. Play tracks from a turntable or CDJ with a timecode record or \
                 CD (DVS). Connect it to a DVS mixer or an audio interface with phono or \
                 line inputs."),
            ),
            PrefItem {
                choices: strings(&(1..=NUM_DECKS).map(|d| d.to_string()).collect::<Vec<_>>()),
                chosen: deck as i32,
                ..item("vinyl_deck", SEGMENTED, &tr!("Deck"), "")
            },
            PrefItem {
                choices: strings(&inputs),
                chosen: input as i32,
                ..item(
                    "vinyl_input",
                    MENU,
                    &tr!("Input"),
                    &tr!("The pair of input channels the turntable or CDJ is on."),
                )
            },
            PrefItem {
                on: v.enabled && wired,
                ..item(
                    "vinyl_enabled",
                    SWITCH,
                    &tr!("Vinyl control"),
                    &tr!("The record drives the deck: speed, direction and where the needle is."),
                )
            },
            PrefItem {
                // No button without an input, or while a deck is listened to.
                action: if wired && self.vinyl_listening.is_none() {
                    tr_str!("Detect")
                } else {
                    ""
                }
                .into(),
                ..item(
                    "vinyl_detect",
                    BUTTON,
                    &tr!("Record and cables"),
                    &tr!("Sets Timecode, Record speed and Input level from the playing record."),
                )
            },
            PrefItem {
                choices: strings(&timecodes.iter().map(|t| t.1).collect::<Vec<_>>()),
                chosen: timecodes
                    .iter()
                    .position(|t| t.0 == v.timecode)
                    .unwrap_or(0) as i32,
                ..item(
                    "vinyl_timecode",
                    MENU,
                    &tr!("Timecode"),
                    &tr!("The control record or CD."),
                )
            },
            PrefItem {
                choices: strings(&["33", "45"]),
                chosen: i32::from(v.rpm45),
                ..item("vinyl_speed", SEGMENTED, &tr!("Record speed"), "")
            },
            PrefItem {
                choices: strings(&[tr!("Line"), tr!("Phono")]),
                chosen: i32::from(v.phono),
                ..item(
                    "vinyl_level",
                    SEGMENTED,
                    &tr!("Input level"),
                    &tr!("Phono: the turntable goes straight into the interface. Line: a CDJ, \
                     or a mixer's or interface's phono preamp in between."),
                )
            },
            PrefItem {
                choices: strings(&[tr!("Absolute"), tr!("Relative"), tr!("Constant")]),
                chosen: v.mode as i32,
                ..item(
                    "vinyl_mode",
                    MENU,
                    &tr!("Mode"),
                    &tr!("Absolute: the deck plays where the needle is. Relative: it follows the \
                     record's speed only, so loops and hot cues work. Constant: it keeps \
                     the record's speed; the needle can be lifted."),
                )
            },
            PrefItem {
                choices: strings(&[tr!("Off"), tr!("Cue point"), tr!("Nearest hot cue")]),
                chosen: v.cueing as i32,
                ..item(
                    "vinyl_cueing",
                    MENU,
                    &tr!("Needle drop"),
                    &tr!("In relative mode, where dropping the needle takes the deck."),
                )
            },
            PrefItem {
                choices: strings(
                    &LEAD_INS
                        .iter()
                        .map(|&s| {
                            if s == 0.0 {
                                tr!("None")
                            } else {
                                format!("{s:.0} s")
                            }
                        })
                        .collect::<Vec<_>>(),
                ),
                chosen: LEAD_INS
                    .iter()
                    .position(|&s| (s - v.lead_in).abs() < 0.5)
                    .unwrap_or(0) as i32,
                ..item(
                    "vinyl_lead_in",
                    MENU,
                    &tr!("Lead-in"),
                    &tr!("Record before the track starts: the needle there waits at the \
                     track's start."),
                )
            },
            item("", HEADING, &tr!("All decks"), ""),
            PrefItem {
                choices: strings(
                    &std::iter::once(tr_str!("Choose…"))
                        .chain(vinyl::MIXERS.iter().map(|m| m.name))
                        .collect::<Vec<_>>(),
                ),
                chosen: 0,
                ..item(
                    "vinyl_mixer",
                    MENU,
                    &tr!("Set up for"),
                    &tr!("Picks each deck's input and level for a DVS mixer or interface."),
                )
            },
            PrefItem {
                choices: strings(
                    &BOOSTS
                        .iter()
                        .map(|&db| {
                            if db == 0.0 {
                                tr!("None")
                            } else {
                                format!("+{db:.0} dB")
                            }
                        })
                        .collect::<Vec<_>>(),
                ),
                chosen: BOOSTS
                    .iter()
                    .position(|&db| (db - boost).abs() < 0.5)
                    .unwrap_or(0) as i32,
                ..item(
                    "vinyl_boost",
                    MENU,
                    &tr!("Input boost"),
                    &tr!("Raises quiet timecode before it is read."),
                )
            },
        ];
        let state = if !wired {
            tr_str!("Pick an input to use vinyl control on this deck.")
        } else {
            status_text(status)
        };
        let note = if self.vinyl_note.is_empty() {
            state.to_string()
        } else if self.vinyl_alone {
            // Detect listening or naming a fault: the deck's state would
            // only say it twice or say otherwise.
            self.vinyl_note.clone()
        } else {
            format!("{state} {}", self.vinyl_note)
        };
        items.insert(4, item("vinyl_status", NOTE, "", &note));
        if wired {
            items.insert(5, item("vinyl_scope", VINYL_SCOPE, "", ""));
        }
        vinyl::show_scope(deck);
        items
    }

    /// A Vinyl row changed; true if it was one.
    pub(super) fn vinyl_picked(&mut self, id: &str, index: usize) -> bool {
        let deck = self.vinyl_deck.min(NUM_DECKS - 1);
        let mut v = vinyl::load(deck);
        self.vinyl_alone = false;
        match id {
            "vinyl_deck" => {
                self.vinyl_deck = index.min(NUM_DECKS - 1);
                self.vinyl_note.clear();
                self.refresh();
                return true;
            }
            "vinyl_input" => {
                let (_, picks, _) = self.vinyl_inputs(deck);
                let Some((device, first)) = picks.get(index).cloned() else {
                    return true;
                };
                let role = InputRole::VINYLS[deck];
                let mut setup = settings::audio_setup();
                setup.inputs.retain(|r| r.role != role);
                if index > 0 {
                    setup.inputs.push(InputRoute {
                        role,
                        device,
                        channel: first,
                        mono: false,
                    });
                }
                settings::set_audio_setup(&setup);
                (self.inputs.changed)();
                // Other cables: what Detect put right no longer holds.
                v.swapped = false;
                v.reversed = false;
            }
            "vinyl_timecode" => {
                let Some((name, _)) = AudioEngine::vinyl_timecodes().get(index).copied() else {
                    return true;
                };
                v.timecode = name.to_string();
            }
            "vinyl_speed" => v.rpm45 = index == 1,
            "vinyl_level" => v.phono = index == 1,
            "vinyl_mode" => v.mode = index.min(2) as u8,
            "vinyl_cueing" => v.cueing = index.min(2) as u8,
            "vinyl_lead_in" => v.lead_in = LEAD_INS.get(index).copied().unwrap_or(0.0),
            "vinyl_mixer" => {
                if let Some(preset) = index.checked_sub(1).and_then(|i| vinyl::MIXERS.get(i)) {
                    self.vinyl_set_up_for(preset);
                }
                return true;
            }
            "vinyl_boost" => {
                let db = BOOSTS.get(index).copied().unwrap_or(0.0);
                settings::set(BOOST_KEY, json!(db));
                self.set("[VinylControl]", "gain", boost_gain(db));
                self.refresh();
                return true;
            }
            _ => return false,
        }
        vinyl::save(deck, &v);
        self.vinyl_apply(deck);
        true
    }

    /// The Vinyl control switch; true if it was it.
    pub(super) fn vinyl_toggled(&mut self, id: &str, on: bool) -> bool {
        if id != "vinyl_enabled" {
            return false;
        }
        let deck = self.vinyl_deck.min(NUM_DECKS - 1);
        let mut v = vinyl::load(deck);
        v.enabled = on;
        vinyl::save(deck, &v);
        self.vinyl_apply(deck);
        true
    }

    /// Points each deck the mixer has at its timecode input and turns
    /// vinyl control on there.
    fn vinyl_set_up_for(&mut self, preset: &vinyl::MixerPreset) {
        let devices: Vec<String> = input_devices().into_iter().map(|d| d.name).collect();
        let Some(device) = vinyl::preset_device(preset, &devices).map(str::to_string) else {
            self.vinyl_note = tr!("Connect the {} first.", preset.name);
            self.vinyl_alone = false;
            self.refresh();
            return;
        };
        let mut setup = settings::audio_setup();
        for (deck, &first) in preset.firsts.iter().enumerate() {
            let role = InputRole::VINYLS[deck];
            setup.inputs.retain(|r| r.role != role);
            setup.inputs.push(InputRoute {
                role,
                device: device.clone(),
                channel: first,
                mono: false,
            });
        }
        settings::set_audio_setup(&setup);
        (self.inputs.changed)();
        let mut problems = Vec::new();
        for deck in 0..preset.firsts.len() {
            let mut v = vinyl::load(deck);
            v.phono = preset.phono;
            v.enabled = true;
            vinyl::save(deck, &v);
            if let Err(e) = (self.inputs.vinyl)(deck) {
                problems.push(tr!("Deck {}: {}.", deck + 1, e));
            }
        }
        let decks = preset.firsts.len();
        self.vinyl_note = tr!(
            "Decks 1-{} set up for the {}. {} {}",
            decks,
            preset.name,
            opendj_i18n::translate(preset.hint),
            problems.join(" ")
        )
        .trim_end()
        .to_string();
        self.vinyl_shown = self.vinyl_statuses();
        self.refresh();
    }

    fn vinyl_apply(&mut self, deck: usize) {
        self.vinyl_alone = false;
        self.vinyl_note = match (self.inputs.vinyl)(deck) {
            Ok(()) => String::new(),
            Err(e) => format!("{e}."),
        };
        self.vinyl_shown = self.vinyl_statuses();
        self.refresh();
    }

    /// The Detect button; true if it was it.
    pub(super) fn vinyl_pressed(&mut self, id: &str) -> bool {
        if id != "vinyl_detect" {
            return false;
        }
        if self.vinyl_listening.is_none() {
            let deck = self.vinyl_deck.min(NUM_DECKS - 1);
            self.vinyl_listening = Some(Listening {
                deck,
                rate: (self.inputs.vinyl_listen)(deck),
                since: Instant::now(),
                heard: false,
            });
            self.vinyl_note = tr!("Listening… Play the record or CD forward.");
            self.vinyl_alone = true;
            self.refresh();
        }
        true
    }

    /// Takes Detect a step on: hands what was heard to a thread to work
    /// out, and sets the deck up as found. True if the tab has to be
    /// filled again.
    fn vinyl_detect_poll(&mut self) -> bool {
        if let Some(l) = &mut self.vinyl_listening {
            if !l.heard {
                if let Some(frames) = heard(l.deck) {
                    l.heard = true;
                    let (deck, rate) = (l.deck, l.rate);
                    let tx = self.vinyl_found_tx.clone();
                    std::thread::spawn(move || {
                        // Another deck may be playing to the room.
                        opendj_engine::background::lower_priority();
                        let _ = tx.send((deck, detect(&frames, rate)));
                    });
                } else if l.since.elapsed() > LISTEN_MOST {
                    // Nothing came in: the input isn't running.
                    forget(l.deck);
                    let _ = self
                        .vinyl_found_tx
                        .send((l.deck, Err(VinylFault::NoSignal)));
                    l.heard = true;
                }
            }
        }
        let Ok((deck, found)) = self.vinyl_found_rx.try_recv() else {
            return false;
        };
        self.vinyl_listening = None;
        let note = match &found {
            Ok(found) => {
                let mut v = vinyl::load(deck);
                v.timecode = found.timecode.clone();
                v.rpm45 = found.rpm45;
                v.phono = found.phono;
                v.swapped = found.swapped;
                v.reversed = found.reversed;
                vinyl::save(deck, &v);
                let name = AudioEngine::vinyl_timecodes()
                    .iter()
                    .find(|t| t.0 == found.timecode)
                    .map_or(found.timecode.as_str(), |t| t.1);
                let text = found_text(name, found);
                match (self.inputs.vinyl)(deck) {
                    Ok(()) => text,
                    Err(e) => format!("{text} {e}."),
                }
            }
            Err(fault) => fault_text(*fault),
        };
        // Said on the deck it was for, if that is still the one shown.
        if deck == self.vinyl_deck.min(NUM_DECKS - 1) {
            self.vinyl_note = note;
            self.vinyl_alone = found.is_err();
        }
        true
    }

    /// Fills the Vinyl tab again when a deck's status changed while it shows.
    pub(super) fn vinyl_poll(&mut self) {
        let detected = self.vinyl_detect_poll();
        let statuses = self.vinyl_statuses();
        if statuses == self.vinyl_shown && !detected {
            return;
        }
        self.vinyl_shown = statuses;
        let shown = self.app.upgrade().is_some_and(|app| {
            let g = app.global::<Preferences>();
            g.get_open()
                && g.get_page() == AUDIO_PAGE
                && g.get_query().is_empty()
                && g.get_tab() as usize == VINYL_TAB
        });
        if shown {
            self.refresh();
        }
    }
}

/// Applies the saved input boost (see [`apply_saved`]).
pub(super) fn boost_saved() -> f64 {
    boost_gain(settings::number(BOOST_KEY, 0.0))
}
