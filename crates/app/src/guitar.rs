//! A guitar on the instrument deck (`opendj_engine::guitar`): loaded from
//! the Jam list, its sound from the audio input picked in its setup, played
//! through the pedalboard on the deck (gate, drive, amp, cab, level) with a
//! tuner on top.
//!
//! The amp is a `.nam` capture and the cab an impulse response, each picked
//! from a file; ‹ › on the pedal step through the other files of the same
//! kind in that file's folder. The setup (interface, input) and the files
//! picked are kept in settings, and loaded again with the guitar.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use opendj_control::ControlRegistry;
use opendj_engine::guitar::Guitar;
use opendj_engine::{input_devices, AudioEngine, InputRole, InputRoute};
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::hardware_synths::{input_label, short_device};
use crate::{instruments, settings, AppWindow, GuitarUi};

/// Settings: the guitar's setup and the files it plays through.
const KEY: &str = "guitar";

const GROUP: &str = "[Instrument1]";

/// File kinds the amp and the cab pedals step through.
const AMP_EXTENSIONS: &[&str] = &["nam"];
const CAB_EXTENSIONS: &[&str] = &["wav", "wave", "flac", "aif", "aiff"];

/// What is kept in settings.
#[derive(Clone, Debug, Default, PartialEq)]
struct Setup {
    /// The audio interface and its input (from 0), empty for none.
    device: String,
    input: u16,
    amp: Option<PathBuf>,
    cab: Option<PathBuf>,
}

impl Setup {
    fn read(v: &Value) -> Self {
        let path = |k: &str| v[k].as_str().filter(|p| !p.is_empty()).map(PathBuf::from);
        Self {
            device: v["device"].as_str().unwrap_or_default().to_string(),
            input: v["input"].as_u64().unwrap_or(0).min(u64::from(u16::MAX)) as u16,
            amp: path("amp"),
            cab: path("cab"),
        }
    }

    fn write(&self) -> Value {
        let path = |p: &Option<PathBuf>| {
            p.as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        json!({
            "device": self.device,
            "input": self.input,
            "amp": path(&self.amp),
            "cab": path(&self.cab),
        })
    }
}

struct State {
    setup: Setup,
    /// The interfaces with inputs and how many each has, as the setup
    /// lists them.
    devices: Vec<(String, u16)>,
}

/// The files of `extensions` in `file`'s folder, sorted by name.
fn siblings(file: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let Some(dir) = file.parent() else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
        })
        .collect();
    found.sort_by_key(|p| p.file_name().map(|n| n.to_ascii_lowercase()));
    found
}

/// The file `delta` places from `file` among its folder's files of
/// `extensions`, wrapping round.
fn step(file: &Path, extensions: &[&str], delta: i32) -> Option<PathBuf> {
    let all = siblings(file, extensions);
    if all.is_empty() {
        return None;
    }
    let n = all.len() as i32;
    let at = all.iter().position(|p| p == file).map_or(0, |i| i as i32);
    Some(all[(at + delta).rem_euclid(n) as usize].clone())
}

fn stem(p: &Path) -> String {
    p.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn save(s: &State) {
    settings::set(KEY, s.setup.write());
}

/// Which pedal a file goes to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pedal {
    Amp,
    Cab,
}

/// Loads `path` on `pedal` in the background, then shows it (or why it
/// didn't load) and keeps it.
fn load_file(
    app: &slint::Weak<AppWindow>,
    guitar: &Guitar,
    state: &Rc<RefCell<State>>,
    pedal: Pedal,
    path: PathBuf,
) {
    let (weak, guitar) = (app.clone(), guitar.clone());
    let st = Rc::downgrade(state);
    // The state is the UI thread's; only the result comes back to it.
    let st = SendWeak(st);
    std::thread::spawn(move || {
        let result = check_kind(pedal, &path).and_then(|()| match pedal {
            Pedal::Amp => guitar.load_amp(&path).map(|i| i.name),
            Pedal::Cab => guitar.load_cab(&path).map(|i| i.name),
        });
        // The reason alone: the name is shown before it.
        let result = result.map_err(|e| reason(&e, &path));
        let _ = slint::invoke_from_event_loop(move || {
            let st = st;
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<GuitarUi>();
            match result {
                Ok(name) => {
                    let name = if name.is_empty() { stem(&path) } else { name };
                    match pedal {
                        Pedal::Amp => ui.set_amp_name(name.into()),
                        Pedal::Cab => ui.set_cab_name(name.into()),
                    }
                    ui.set_note("".into());
                    if let Some(state) = st.0.upgrade() {
                        let mut s = state.borrow_mut();
                        match pedal {
                            Pedal::Amp => s.setup.amp = Some(path),
                            Pedal::Cab => s.setup.cab = Some(path),
                        }
                        save(&s);
                    }
                }
                Err(e) => ui.set_note(format!("{} didn't load: {e}", stem(&path)).into()),
            }
        });
    });
}

/// Whether `path` is the kind of file `pedal` plays, by its extension: an
/// amp capture picked for the cab (or a sound file for the amp) says so
/// rather than failing to read.
fn check_kind(pedal: Pedal, path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is = |list: &[&str]| list.contains(&ext.as_str());
    match pedal {
        Pedal::Cab if is(AMP_EXTENSIONS) => Err(
            "it's an amp capture (.nam); load it on AMP. CAB takes an impulse response (.wav)"
                .into(),
        ),
        Pedal::Amp if is(CAB_EXTENSIONS) => Err(
            "it's a sound file; load an impulse response on CAB. AMP takes a .nam capture".into(),
        ),
        Pedal::Amp if !is(AMP_EXTENSIONS) => Err("AMP takes a .nam capture".into()),
        Pedal::Cab if !is(CAB_EXTENSIONS) => {
            Err("CAB takes an impulse response (.wav, .flac or .aiff)".into())
        }
        _ => Ok(()),
    }
}

/// An error without the file's path in front, which the note has no room
/// for.
fn reason(error: &str, path: &Path) -> String {
    let shown = path.display().to_string();
    error
        .strip_prefix(shown.as_str())
        .map(|r| r.trim_start_matches(':').trim_start())
        .unwrap_or(error)
        .to_string()
}

/// A weak handle carried through a thread and back to the UI thread,
/// where alone it is upgraded.
struct SendWeak(std::rc::Weak<RefCell<State>>);
// SAFETY: it is only created and upgraded on the UI thread; the worker
// thread only moves it back through `invoke_from_event_loop`.
unsafe impl Send for SendWeak {}

/// Routes the guitar's input as the instrument's (mono), or none.
fn route_input(app: &AppWindow, engine: &AudioEngine, s: &State) {
    let mut setup = settings::audio_setup();
    setup.inputs.retain(|r| r.role != InputRole::Instrument);
    if !s.setup.device.is_empty() {
        setup.inputs.push(InputRoute {
            role: InputRole::Instrument,
            device: s.setup.device.clone(),
            channel: s.setup.input,
            mono: true,
        });
    }
    settings::set_audio_setup(&setup);
    engine.set_inputs(&setup);
    instruments::show_routes(app, &engine.input_status(), &engine.status());
}

/// Fills the setup panel's lists and picks.
fn show_setup(app: &AppWindow, s: &mut State) {
    s.devices = input_devices()
        .into_iter()
        .map(|d| (d.name, d.channels))
        .collect();
    if !s.setup.device.is_empty() && !s.devices.iter().any(|(d, _)| *d == s.setup.device) {
        s.devices.push((s.setup.device.clone(), 0));
    }
    let device = s.devices.iter().position(|(d, _)| *d == s.setup.device);
    let channels = device.map_or(0, |i| s.devices[i].1);
    let input = (device.is_some() && s.setup.input < channels).then_some(s.setup.input);
    let model = |v: Vec<String>| {
        ModelRc::new(VecModel::from(
            v.into_iter().map(SharedString::from).collect::<Vec<_>>(),
        ))
    };
    let ui = app.global::<GuitarUi>();
    ui.set_devices(model(
        s.devices
            .iter()
            .map(|(d, n)| {
                if *n == 0 {
                    format!("{} (not found)", short_device(d))
                } else {
                    short_device(d).to_string()
                }
            })
            .collect(),
    ));
    ui.set_device(device.map_or(-1, |i| i as i32));
    ui.set_inputs(model(
        (0..channels).map(|c| format!("In {}", c + 1)).collect(),
    ));
    ui.set_input(input.map_or(-1, i32::from));
    ui.set_input_label(
        input
            .map(|c| input_label(&s.setup.device, c))
            .unwrap_or_default()
            .into(),
    );
}

/// Puts the guitar on the instrument slot: the plugin and any hardware
/// synth come off, its input is routed, and its amp and cab load again.
fn load(app: &AppWindow, engine: &AudioEngine, reg: &ControlRegistry, state: &Rc<RefCell<State>>) {
    if let Some(c) = reg.get(GROUP, "instrument") {
        c.set(0.0);
    }
    engine.hardware_synth(0).set(None);
    if let Some(c) = reg.get(GROUP, "guitar") {
        c.set_bool(true);
    }
    let first = settings::load()[KEY].is_null();
    let setup = {
        let mut s = state.borrow_mut();
        s.setup = Setup::read(&settings::load()[KEY]);
        show_setup(app, &mut s);
        route_input(app, engine, &s);
        s.setup.clone()
    };
    let ui = app.global::<GuitarUi>();
    ui.set_note("".into());
    ui.set_amp_name("".into());
    ui.set_cab_name("".into());
    let guitar = engine.guitar(0);
    for (pedal, path) in [(Pedal::Amp, setup.amp), (Pedal::Cab, setup.cab)] {
        match path {
            Some(path) if path.exists() => load_file(&app.as_weak(), &guitar, state, pedal, path),
            _ => match pedal {
                Pedal::Amp => guitar.clear_amp(),
                Pedal::Cab => guitar.clear_cab(),
            },
        }
    }
    if first || setup.device.is_empty() {
        ui.set_setup_open(true);
    }
}

pub fn install(app: &AppWindow, engine: Rc<AudioEngine>, reg: Arc<ControlRegistry>) {
    let state = Rc::new(RefCell::new(State {
        setup: Setup::read(&settings::load()[KEY]),
        devices: Vec::new(),
    }));
    let ui = app.global::<GuitarUi>();

    let (weak, st, e, r) = (app.as_weak(), state.clone(), engine.clone(), reg.clone());
    ui.on_load(move || {
        if let Some(app) = weak.upgrade() {
            load(&app, &e, &r, &st);
        }
    });

    for pedal in [Pedal::Amp, Pedal::Cab] {
        let (weak, st, e) = (app.as_weak(), state.clone(), engine.clone());
        let pick = move || {
            let (weak, st, guitar) = (weak.clone(), st.clone(), e.guitar(0));
            let prompt = match pedal {
                Pedal::Amp => "Pick an amp capture (.nam)",
                Pedal::Cab => "Pick a cabinet impulse response",
            };
            // The system's dialog waits for the user: off the UI thread.
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(crate::prefs::system_dialog(prompt, false));
            });
            let timer = Rc::new(slint::Timer::default());
            let t = timer.clone();
            timer.start(
                slint::TimerMode::Repeated,
                std::time::Duration::from_millis(100),
                move || match rx.try_recv() {
                    Ok(path) => {
                        t.stop();
                        if let Some(path) = path {
                            load_file(&weak, &guitar, &st, pedal, path);
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                    Err(_) => t.stop(),
                },
            );
        };
        match pedal {
            Pedal::Amp => ui.on_pick_amp(pick),
            Pedal::Cab => ui.on_pick_cab(pick),
        }

        let (weak, st, e) = (app.as_weak(), state.clone(), engine.clone());
        let step_by = move |delta: i32| {
            let current = {
                let s = st.borrow();
                match pedal {
                    Pedal::Amp => s.setup.amp.clone(),
                    Pedal::Cab => s.setup.cab.clone(),
                }
            };
            let extensions = match pedal {
                Pedal::Amp => AMP_EXTENSIONS,
                Pedal::Cab => CAB_EXTENSIONS,
            };
            if let Some(next) = current.and_then(|c| step(&c, extensions, delta)) {
                load_file(&weak, &e.guitar(0), &st, pedal, next);
            }
        };
        match pedal {
            Pedal::Amp => ui.on_step_amp(step_by),
            Pedal::Cab => ui.on_step_cab(step_by),
        }
    }

    let (weak, st, e) = (app.as_weak(), state.clone(), engine.clone());
    ui.on_clear_amp(move || {
        e.guitar(0).clear_amp();
        let mut s = st.borrow_mut();
        s.setup.amp = None;
        save(&s);
        if let Some(app) = weak.upgrade() {
            app.global::<GuitarUi>().set_amp_name("".into());
        }
    });
    let (weak, st, e) = (app.as_weak(), state.clone(), engine.clone());
    ui.on_clear_cab(move || {
        e.guitar(0).clear_cab();
        let mut s = st.borrow_mut();
        s.setup.cab = None;
        save(&s);
        if let Some(app) = weak.upgrade() {
            app.global::<GuitarUi>().set_cab_name("".into());
        }
    });

    let (weak, st) = (app.as_weak(), state.clone());
    ui.on_refresh_setup(move || {
        if let Some(app) = weak.upgrade() {
            show_setup(&app, &mut st.borrow_mut());
        }
    });
    let (weak, st, e) = (app.as_weak(), state.clone(), engine.clone());
    ui.on_set_device(move |i| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let mut s = st.borrow_mut();
        let Some((name, channels)) = s.devices.get(i.max(0) as usize).cloned() else {
            return;
        };
        s.setup.device = name;
        if s.setup.input >= channels {
            s.setup.input = 0;
        }
        save(&s);
        route_input(&app, &e, &s);
        show_setup(&app, &mut s);
    });
    let (weak, st, e) = (app.as_weak(), state.clone(), engine.clone());
    ui.on_set_input(move |i| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let mut s = st.borrow_mut();
        s.setup.input = i.max(0) as u16;
        save(&s);
        route_input(&app, &e, &s);
        show_setup(&app, &mut s);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setup_reads_back_as_written() {
        let setup = Setup {
            device: "MOTU M4".into(),
            input: 2,
            amp: Some(PathBuf::from("/caps/Plexi.nam")),
            cab: None,
        };
        assert_eq!(Setup::read(&setup.write()), setup);
        assert_eq!(Setup::read(&Value::Null), Setup::default());
    }

    #[test]
    fn the_pedals_step_through_their_folder_and_wrap() {
        let dir = std::env::temp_dir().join(format!("opendj-guitar-app-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["b.nam", "A.nam", "c.NAM", "cab.wav", "notes.txt"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        let names = |v: Vec<PathBuf>| v.iter().map(|p| stem(p)).collect::<Vec<_>>();
        assert_eq!(
            names(siblings(&dir.join("b.nam"), AMP_EXTENSIONS)),
            ["A", "b", "c"]
        );
        assert_eq!(
            stem(&step(&dir.join("c.NAM"), AMP_EXTENSIONS, 1).unwrap()),
            "A"
        );
        assert_eq!(
            stem(&step(&dir.join("A.nam"), AMP_EXTENSIONS, -1).unwrap()),
            "c"
        );
        assert_eq!(
            names(siblings(&dir.join("cab.wav"), CAB_EXTENSIONS)),
            ["cab"]
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
