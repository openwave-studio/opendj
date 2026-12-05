//! The Session: a set's clips from openDJ Studio's engine, on a channel
//! of their own (`[Session1]`), following the master deck's beat.
//!
//! A Session saves as openDJ Studio's own set file (`.odset`) in
//! Music/openDJ/Sessions, under a name asked for the first time; it saves
//! itself every half minute after a change (an unnamed one to a file in
//! openDJ's settings folder, so it comes back on the next start).
//!
//! File › Open Session or Live Set… reads the set on a thread of its own (recordings
//! take a while to decode), then starts the studio on its real-time thread
//! (`opendj_studio_engine::session`) and hands its feed to the audio
//! engine. The Jam source shows its clips to launch while one is open.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use opendj_control::ControlRegistry;
use opendj_engine::AudioEngine;
use opendj_studio_engine::als;
use opendj_studio_engine::clip::{Sound, Track, SCENES};
use opendj_studio_engine::control::{fader_gain, pan_text, UNITY};
use opendj_studio_engine::engine::{Command, Remote, SlotState, Studio};
use opendj_studio_engine::session::{self, SessionThread};
use opendj_studio_engine::set_file::{self, SetFile};
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{AppWindow, SessionRecent, SessionSlot, SessionTrack, SessionUi};

/// How often the grid reads the studio's states and meters.
const TICK: Duration = Duration::from_millis(33);

/// A set read from disk, ready to start.
struct Opened {
    tracks: Vec<Track>,
    tempo: f64,
    scenes: usize,
    name: String,
    note: String,
    /// Returns A and B (a new Session has them; a Live set's own returns
    /// don't come in yet).
    returns: bool,
    /// The main fader (0..1).
    main_volume: f32,
}

/// A set that plays.
struct Running {
    /// The tracks as opened, for saving (the strips' values are put back
    /// in when saving).
    saved: Vec<Track>,
    tempo: f64,
    /// Something changed since the last save.
    dirty: bool,
    remote: Remote,
    /// Kept for as long as the set is open; dropping it stops the thread.
    _thread: SessionThread,
    tracks: usize,
    scenes: usize,
    slots: Rc<VecModel<SessionSlot>>,
    lanes: Rc<VecModel<SessionTrack>>,
    /// Returns A and B, when the set has them.
    returns: Rc<VecModel<SessionTrack>>,
    _timer: slint::Timer,
    /// Saves the Session every [`AUTOSAVE`] while it has changes.
    _autosave: slint::Timer,
}

impl Running {
    /// Changes a return's strip and sends its gain (none while muted).
    fn return_strip(&mut self, bus: i32, change: impl FnOnce(&mut SessionTrack)) {
        let Some(mut lane) = usize::try_from(bus)
            .ok()
            .and_then(|b| self.returns.row_data(b))
        else {
            return;
        };
        change(&mut lane);
        self.dirty = true;
        let gain = if lane.mute {
            0.0
        } else {
            fader_gain(lane.volume)
        };
        self.returns.set_row_data(bus as usize, lane);
        self.send(Command::ReturnVolume {
            bus: bus as usize,
            gain,
        });
    }

    /// The set as it is now, for its file: the tracks with their strips'
    /// values.
    fn snapshot(&self, main_volume: f32) -> SetFile {
        let mut tracks = self.saved.clone();
        for (t, track) in tracks.iter_mut().enumerate() {
            if let Some(l) = self.lanes.row_data(t) {
                track.volume = Some(l.volume);
                track.pan = l.pan;
                track.muted = l.mute;
                track.solo = l.solo;
                track.sends = [l.send_a, l.send_b];
            }
        }
        let mut file = SetFile::new(tracks, self.tempo);
        file.main_volume = main_volume;
        file.returns = self
            .returns
            .iter()
            .map(|r| (r.name.to_string(), RETURN_COLOR))
            .collect();
        file
    }

    fn send(&mut self, cmd: Command) {
        let _ = self.remote.commands.push(cmd);
    }

    /// Changes a track's strip, then sends every track's gain: a solo
    /// silences the tracks without one.
    fn strip(&mut self, track: i32, change: impl FnOnce(&mut SessionTrack)) {
        let Some(mut lane) = usize::try_from(track)
            .ok()
            .and_then(|t| self.lanes.row_data(t))
        else {
            return;
        };
        change(&mut lane);
        self.dirty = true;
        lane.pan_text = pan_text(lane.pan).into();
        let sends = [lane.send_a, lane.send_b];
        self.lanes.set_row_data(track as usize, lane);
        for (bus, level) in sends.into_iter().enumerate() {
            self.send(Command::Send {
                track: track as usize,
                bus,
                level,
            });
        }
        let soloing = self.lanes.iter().any(|l| l.solo);
        for t in 0..self.tracks {
            let Some(l) = self.lanes.row_data(t) else {
                continue;
            };
            let heard = !l.mute && (l.solo || !soloing);
            self.send(Command::Volume {
                track: t,
                gain: if heard { fader_gain(l.volume) } else { 0.0 },
            });
        }
    }
}

thread_local! {
    static RUNNING: RefCell<Option<Running>> = const { RefCell::new(None) };
    /// The Live set open now; none for a new Session.
    static CURRENT: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static ENGINE: RefCell<Option<(Rc<AudioEngine>, Arc<ControlRegistry>)>> = const { RefCell::new(None) };
}

/// Hooks the grid's buttons up.
pub fn install(app: &AppWindow, engine: Rc<AudioEngine>, registry: Arc<ControlRegistry>) {
    ENGINE.with(|e| *e.borrow_mut() = Some((engine, registry)));
    let ui = app.global::<SessionUi>();
    let weak = app.as_weak();
    ui.on_open_set(move || {
        if let Some(app) = weak.upgrade() {
            open_dialog(&app);
        }
    });
    let weak = app.as_weak();
    ui.on_open_recent(move |index| {
        let path = usize::try_from(index)
            .ok()
            .and_then(|i| recent_sets().into_iter().nth(i));
        if let (Some(app), Some(path)) = (weak.upgrade(), path) {
            open(&app, path);
        }
    });
    show_recent(app);
    ui.set_mac(cfg!(target_os = "macos"));
    let weak = app.as_weak();
    ui.on_save(move || {
        if let Some(app) = weak.upgrade() {
            save(&app);
        }
    });
    let weak = app.as_weak();
    ui.on_save_as(move || {
        if let Some(app) = weak.upgrade() {
            ask_name(&app);
        }
    });
    let weak = app.as_weak();
    ui.on_save_named(move |name| {
        if let Some(app) = weak.upgrade() {
            save_named(&app, &name);
        }
    });
    let weak = app.as_weak();
    ui.on_new_session(move || {
        if let Some(app) = weak.upgrade() {
            new_session(&app);
        }
    });
    let weak = app.as_weak();
    ui.on_start_default(move || {
        if let Some(app) = weak.upgrade() {
            start_default(&app);
        }
    });
    // The app may come up on the Jam view, before the hooks above were set.
    let weak = app.as_weak();
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(app) = weak.upgrade() {
            let ui = app.global::<SessionUi>();
            if ui.get_shown() && !ui.get_open() && !ui.get_loading() {
                start_default(&app);
            }
        }
    });
    let weak = app.as_weak();
    ui.on_close_set(move || {
        close();
        if let Some(app) = weak.upgrade() {
            closed(&app);
        }
    });
    ui.on_launch(|track, scene| {
        with_running(|r| {
            r.send(Command::Launch {
                track: track as usize,
                scene: scene as usize,
            })
        })
    });
    ui.on_stop(|track| with_running(|r| r.send(Command::Stop(track as usize))));
    ui.on_scene(|scene| with_running(|r| r.send(Command::Scene(scene as usize))));
    ui.on_stop_all(|| with_running(|r| r.send(Command::StopAll)));
    ui.on_set_volume(|track, position| {
        with_running(|r| r.strip(track, |l| l.volume = position.clamp(0.0, 1.0)))
    });
    let weak = app.as_weak();
    ui.on_set_main_volume(move |position| {
        let position = position.clamp(0.0, 1.0);
        with_running(|r| {
            r.dirty = true;
            r.send(Command::MainVolume(fader_gain(position)));
        });
        if let Some(app) = weak.upgrade() {
            app.global::<SessionUi>().set_main_volume(position);
        }
    });
    ui.on_set_pan(|track, pan| {
        with_running(|r| {
            let pan = pan.clamp(0.0, 1.0);
            // Snaps to the centre near it.
            let pan = if (pan - 0.5).abs() < 0.03 { 0.5 } else { pan };
            r.strip(track, |l| l.pan = pan);
            r.send(Command::Pan {
                track: track as usize,
                pan,
            });
        })
    });
    ui.on_set_send(|track, bus, level| {
        with_running(|r| {
            r.strip(track, |l| {
                let level = level.clamp(0.0, 1.0);
                if bus == 0 {
                    l.send_a = level;
                } else {
                    l.send_b = level;
                }
            })
        })
    });
    ui.on_set_return_volume(|bus, position| {
        with_running(|r| r.return_strip(bus, |l| l.volume = position.clamp(0.0, 1.0)))
    });
    ui.on_toggle_return_mute(|bus| with_running(|r| r.return_strip(bus, |l| l.mute = !l.mute)));
    ui.on_toggle_mute(|track| with_running(|r| r.strip(track, |l| l.mute = !l.mute)));
    ui.on_toggle_solo(|track| with_running(|r| r.strip(track, |l| l.solo = !l.solo)));
}

fn with_running(f: impl FnOnce(&mut Running)) {
    RUNNING.with(|r| {
        if let Some(r) = r.borrow_mut().as_mut() {
            f(r);
        }
    });
}

/// Asks for a Live set and opens it.
pub fn open_dialog(app: &AppWindow) {
    let weak = app.as_weak();
    crate::prefs::choose_file(
        "Open a Session (.odset) or a Live Set (.als)",
        move |path| {
            let _ = weak.upgrade_in_event_loop(move |app| {
                let is_set = path.extension().is_some_and(|e| {
                    e.eq_ignore_ascii_case("als") || e.eq_ignore_ascii_case(set_file::EXTENSION)
                });
                if is_set {
                    open(&app, path);
                } else {
                    app.global::<SessionUi>()
                        .set_error("That isn't a Session (.odset) or a Live set (.als).".into());
                    show(&app);
                }
            });
        },
    );
}

/// Reads the set at `path` off the UI thread, then plays it in place of
/// the one open.
pub fn open(app: &AppWindow, path: PathBuf) {
    let Some(rate) = ENGINE.with(|e| e.borrow().as_ref().map(|(a, _)| a.sample_rate())) else {
        return;
    };
    let ui = app.global::<SessionUi>();
    ui.set_loading(true);
    ui.set_error(SharedString::new());
    show(app);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let opened = read(&path, rate);
        let _ = weak.upgrade_in_event_loop(move |app| {
            app.global::<SessionUi>().set_loading(false);
            match opened {
                Ok(o) => {
                    start(&app, o, rate);
                    CURRENT.with(|c| *c.borrow_mut() = Some(path.clone()));
                    if path != autosave_path() {
                        remember_set(&app, &path);
                    }
                    crate::settings::set(LAST_SET, serde_json::json!(path.to_string_lossy()));
                }
                Err(e) => {
                    eprintln!("can't open {}: {e}", path.display());
                    app.global::<SessionUi>().set_error(e.into());
                }
            }
        });
    });
}

/// Settings key: the set open when the app last ran, or "" for a new one.
const LAST_SET: &str = "session_last";

/// Opens the set open last time, or a new Session when there was none (or
/// it was a new one, or its file is gone).
pub fn start_default(app: &AppWindow) {
    // openDJ Lite has no Live sets, so no Session starts on its own.
    if crate::edition::LITE {
        return;
    }
    let last = PathBuf::from(crate::settings::string(LAST_SET));
    if last.as_os_str().is_empty() || !last.is_file() {
        new_session(app);
    } else {
        open(app, last);
    }
}

/// The tracks a new Session starts with: two MIDI tracks and two audio
/// tracks, their clip slots empty.
fn blank_tracks() -> Vec<Track> {
    [
        ("MIDI", Sound::Lead),
        ("MIDI", Sound::Lead),
        ("Audio", Sound::Audio),
        ("Audio", Sound::Audio),
    ]
    .into_iter()
    .map(|(name, sound)| Track::new(name, sound, vec![None; SCENES]))
    .collect()
}

/// Plays a new, empty Session in place of the one open.
pub fn new_session(app: &AppWindow) {
    let Some(rate) = ENGINE.with(|e| e.borrow().as_ref().map(|(a, _)| a.sample_rate())) else {
        return;
    };
    let ui = app.global::<SessionUi>();
    ui.set_error(SharedString::new());
    start(
        app,
        Opened {
            tracks: blank_tracks(),
            tempo: 120.0,
            scenes: SCENES,
            name: UNSAVED.into(),
            note: String::new(),
            returns: true,
            main_volume: UNITY,
        },
        rate,
    );
    crate::settings::set(LAST_SET, serde_json::json!(""));
    CURRENT.with(|c| *c.borrow_mut() = None);
    show_recent(app);
    show(app);
}

/// Settings key: the Live sets opened lately, newest first.
const RECENT_SETS: &str = "session_recent";
/// How many are kept (the Session menu shows the first few).
const RECENT_SETS_KEPT: usize = 30;

/// The Live sets opened lately that are still there, newest first.
pub fn recent_sets() -> Vec<PathBuf> {
    crate::settings::paths(RECENT_SETS)
        .into_iter()
        .filter(|p| p.is_file())
        .collect()
}

/// Puts `path` first among the sets opened lately.
fn remember_set(app: &AppWindow, path: &Path) {
    let mut sets = crate::settings::paths(RECENT_SETS);
    sets.retain(|p| p != path);
    sets.insert(0, path.to_path_buf());
    sets.truncate(RECENT_SETS_KEPT);
    let list: Vec<String> = sets
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    crate::settings::set(RECENT_SETS, serde_json::json!(list));
    show_recent(app);
}

/// How many sets the Session menu lists.
const RECENT_SHOWN: usize = 8;

/// Fills the Session menu's Recent list, the set open now marked.
fn show_recent(app: &AppWindow) {
    let current = CURRENT.with(|c| c.borrow().clone());
    let rows: Vec<SessionRecent> = recent_sets()
        .into_iter()
        .take(RECENT_SHOWN)
        .map(|p| SessionRecent {
            name: p
                .file_stem()
                .map_or(String::new(), |n| n.to_string_lossy().into())
                .into(),
            detail: p
                .parent()
                .and_then(|d| d.file_name())
                .map_or(String::new(), |n| n.to_string_lossy().into())
                .into(),
            current: current.as_ref() == Some(&p),
        })
        .collect();
    app.global::<SessionUi>()
        .set_recent(ModelRc::new(VecModel::from(rows)));
}

/// Brings the Jam source up, where the clips are.
fn show(app: &AppWindow) {
    let ui = app.global::<SessionUi>();
    ui.set_show_request(ui.get_show_request() + 1);
}

/// The set, its recordings decoded and its drum and reverb samples at
/// `rate`, with a line on what didn't come in.
fn read(path: &Path, rate: f64) -> Result<Opened, String> {
    if is_session_file(path) {
        return read_session(path, rate);
    }
    let mut set = als::read(path)?;
    let mut files: Vec<_> = set
        .tracks
        .iter()
        .flat_map(|t| t.slots.iter().flatten())
        .filter_map(|c| c.audio.as_ref().map(|a| a.path.clone()))
        .collect();
    files.sort();
    files.dedup();
    let missing = als::decode_audio(&mut set.tracks);
    let samples = als::load_kits(&mut set.tracks, rate);
    let mut rooms = als::load_irs(&mut set.tracks, rate);
    rooms.extend(als::load_simplers(&mut set.tracks, rate));
    for m in missing.iter().chain(&samples).chain(&rooms) {
        eprintln!("not found: {m}");
    }
    let mut notes = Vec::new();
    if !missing.is_empty() {
        notes.push(format!(
            "{} of {} recordings not found",
            missing.len(),
            files.len()
        ));
    }
    if !samples.is_empty() {
        notes.push(format!("{} drum samples not found", samples.len()));
    }
    let plugins = set
        .tracks
        .iter()
        .filter(|t| t.devices.iter().any(|d| d.plugin.is_some()))
        .count();
    if plugins > 0 {
        notes.push(format!("{plugins} plug-in tracks silent for now"));
    }
    if !set.left_out.is_empty() {
        notes.push("Arrangement and some parts left out".into());
    }
    Ok(Opened {
        scenes: set.scenes.clamp(1, SCENES),
        tempo: set.tempo,
        tracks: set.tracks,
        name: path
            .file_stem()
            .map_or(String::new(), |n| n.to_string_lossy().into()),
        note: notes.join(" · "),
        returns: false,
        main_volume: UNITY,
    })
}

fn is_session_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(set_file::EXTENSION))
}

/// A saved Session (openDJ Studio's own set file), its recordings, kits
/// and samples loaded at `rate`.
fn read_session(path: &Path, rate: f64) -> Result<Opened, String> {
    let file = set_file::read(path)?;
    let mut tracks = file.tracks;
    let missing = als::decode_audio(&mut tracks);
    let mut lost = als::load_kits(&mut tracks, rate);
    lost.extend(als::load_irs(&mut tracks, rate));
    lost.extend(als::load_simplers(&mut tracks, rate));
    for m in missing.iter().chain(&lost) {
        eprintln!("not found: {m}");
    }
    let mut notes = Vec::new();
    if !missing.is_empty() {
        notes.push(format!("{} recordings not found", missing.len()));
    }
    if !lost.is_empty() {
        notes.push(format!("{} samples not found", lost.len()));
    }
    let name = if path == autosave_path() {
        UNSAVED.to_string()
    } else {
        path.file_stem()
            .map_or(String::new(), |n| n.to_string_lossy().into())
    };
    Ok(Opened {
        tracks,
        tempo: file.tempo,
        scenes: SCENES,
        name,
        note: notes.join(" · "),
        returns: !file.returns.is_empty(),
        main_volume: file.main_volume,
    })
}

/// The name an unsaved Session shows.
const UNSAVED: &str = "New Session";

/// The returns' colour in a saved Session.
const RETURN_COLOR: u32 = 0x8e8e93;

/// How long after a change the Session saves itself.
const AUTOSAVE: Duration = Duration::from_secs(30);

/// Where Sessions are saved: Music/openDJ/Sessions.
fn sessions_folder() -> PathBuf {
    opendj_engine::scan::default_music_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("openDJ")
        .join("Sessions")
}

/// Where a Session not saved under a name yet saves itself.
fn autosave_path() -> PathBuf {
    crate::settings::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("Unsaved Session.{}", set_file::EXTENSION))
}

/// The file the Session saves to: a Session saved under a name, not a Live
/// set or a new one.
fn save_path() -> Option<PathBuf> {
    CURRENT
        .with(|c| c.borrow().clone())
        .filter(|p| is_session_file(p) && *p != autosave_path())
}

/// ⌘S: saves to the Session's file, or asks for a name the first time.
pub fn save(app: &AppWindow) {
    if !app.global::<SessionUi>().get_open() {
        return;
    }
    match save_path() {
        Some(path) => {
            if let Err(e) = write_to(app, &path) {
                app.global::<SessionUi>().set_error(e.into());
            }
        }
        None => ask_name(app),
    }
}

/// Save As: asks for a name, the Session's own to start with.
pub fn ask_name(app: &AppWindow) {
    let ui = app.global::<SessionUi>();
    if !ui.get_open() {
        return;
    }
    ui.set_name_error(SharedString::new());
    ui.set_naming(true);
    show(app);
}

/// A name as a file name: no path separators or characters some systems
/// refuse, trimmed.
fn file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if "/\\:*?\"<>|".contains(c) || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .to_string()
}

/// Saves the Session as `name` in the Sessions folder, which it then saves
/// to.
fn save_named(app: &AppWindow, name: &str) {
    let ui = app.global::<SessionUi>();
    let stem = file_name(name);
    if stem.is_empty() {
        ui.set_name_error("Give the Session a name.".into());
        return;
    }
    let folder = sessions_folder();
    if let Err(e) = std::fs::create_dir_all(&folder) {
        ui.set_name_error(format!("Can't make {}: {e}", folder.display()).into());
        return;
    }
    let path = folder.join(format!("{stem}.{}", set_file::EXTENSION));
    if path.exists() && save_path().as_ref() != Some(&path) {
        ui.set_name_error(format!("There's already a Session called {stem}.").into());
        return;
    }
    match write_to(app, &path) {
        Ok(()) => {
            ui.set_naming(false);
            ui.set_name(stem.into());
            CURRENT.with(|c| *c.borrow_mut() = Some(path.clone()));
            crate::settings::set(LAST_SET, serde_json::json!(path.to_string_lossy()));
            remember_set(app, &path);
            let _ = std::fs::remove_file(autosave_path());
        }
        Err(e) => ui.set_name_error(e.into()),
    }
}

/// Writes the Session to `path`.
fn write_to(app: &AppWindow, path: &Path) -> Result<(), String> {
    let main = app.global::<SessionUi>().get_main_volume();
    let file = RUNNING.with(|r| r.borrow().as_ref().map(|r| r.snapshot(main)));
    let Some(file) = file else {
        return Err("No Session is open.".into());
    };
    set_file::write(path, &file)?;
    with_running(|r| r.dirty = false);
    Ok(())
}

/// Saves the Session after a change: to its file, or (not named yet) to
/// the unsaved Session's file, which opens on the next start.
fn autosave(app: &AppWindow) {
    if !RUNNING.with(|r| r.borrow().as_ref().is_some_and(|r| r.dirty)) {
        return;
    }
    let path = save_path().unwrap_or_else(|| {
        let path = autosave_path();
        CURRENT.with(|c| *c.borrow_mut() = Some(path.clone()));
        crate::settings::set(LAST_SET, serde_json::json!(path.to_string_lossy()));
        path
    });
    if let Err(e) = write_to(app, &path) {
        eprintln!("can't save the Session: {e}");
    }
}

fn color(rgb: u32) -> Color {
    Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// A meter's next height (0..1 over -60..+6 dB) from its last height and
/// the peak since: jumps up, falls back about 20 dB a second (as Studio's).
fn meter(last: f32, peak: f32) -> f32 {
    let now = if peak > 0.0 {
        ((20.0 * peak.log10() + 60.0) / 66.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    now.max(last - 0.01)
}

/// Starts `opened` on the Session channel, in place of what played there.
fn start(app: &AppWindow, opened: Opened, rate: f64) {
    let Some((engine, registry)) = ENGINE.with(|e| e.borrow().clone()) else {
        return;
    };
    close();
    let Opened {
        tracks,
        tempo,
        scenes,
        name,
        note,
        returns,
        main_volume,
    } = opened;
    let lanes: Vec<SessionTrack> = tracks
        .iter()
        .enumerate()
        .map(|(i, t)| SessionTrack {
            name: t.name.clone().into(),
            color: color(t.color.unwrap_or_else(|| als::color(i))),
            progress: -1.0,
            kind: if t.sound == Sound::Audio {
                "AUDIO"
            } else {
                "MIDI"
            }
            .into(),
            stopping: false,
            level: 0.0,
            volume: t.volume.unwrap_or(UNITY),
            pan: t.pan,
            pan_text: pan_text(t.pan).into(),
            mute: t.muted,
            solo: t.solo,
            send_a: t.sends[0],
            send_b: t.sends[1],
        })
        .collect();
    let return_lanes: Vec<SessionTrack> = if returns {
        ["A Reverb", "B Delay"]
            .into_iter()
            .map(|name| SessionTrack {
                name: name.into(),
                color: color(RETURN_COLOR),
                volume: UNITY,
                pan: 0.5,
                ..SessionTrack::default()
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut slots = Vec::with_capacity(scenes * tracks.len());
    for s in 0..scenes {
        for t in &tracks {
            let clip = t.slots.get(s).and_then(Option::as_ref);
            slots.push(SessionSlot {
                name: clip.map_or(SharedString::new(), |c| c.name.clone().into()),
                state: if clip.is_some() { 1 } else { 0 },
            });
        }
    }
    let count = tracks.len();
    let (mut studio, mut remote) = Studio::new(&tracks, rate, tempo);
    let saved = tracks.clone();
    if returns {
        studio.engine.add_returns();
    }
    // The set's main fader, from the first block.
    let _ = remote
        .commands
        .push(Command::MainVolume(fader_gain(main_volume)));
    drop(tracks);
    let (feed, thread) = match session::start(studio, engine.beat_clock()) {
        Ok(started) => started,
        Err(e) => {
            app.global::<SessionUi>()
                .set_error(format!("The Session couldn't start: {e}").into());
            return;
        }
    };
    // The old feed (none, after close) is dropped here, not on the audio
    // thread.
    drop(engine.set_session(Some(Box::new(feed))));
    if let Some(on) = registry.get("[Session1]", "main_mix") {
        on.set_bool(true);
    }
    let ui = app.global::<SessionUi>();
    let slots = Rc::new(VecModel::from(slots));
    let lanes = Rc::new(VecModel::from(lanes));
    let return_lanes = Rc::new(VecModel::from(return_lanes));
    ui.set_name(name.into());
    ui.set_note(note.into());
    ui.set_scenes(scenes as i32);
    ui.set_main_volume(main_volume);
    ui.set_main_level(0.0);
    ui.set_tracks(ModelRc::from(lanes.clone()));
    ui.set_slots(ModelRc::from(slots.clone()));
    ui.set_returns(ModelRc::from(return_lanes.clone()));
    ui.set_open(true);
    let timer = slint::Timer::default();
    let weak = app.as_weak();
    timer.start(slint::TimerMode::Repeated, TICK, move || {
        if let Some(app) = weak.upgrade() {
            tick(&app);
        }
    });
    let autosave_timer = slint::Timer::default();
    let weak = app.as_weak();
    autosave_timer.start(slint::TimerMode::Repeated, AUTOSAVE, move || {
        if let Some(app) = weak.upgrade() {
            autosave(&app);
        }
    });
    RUNNING.with(|r| {
        *r.borrow_mut() = Some(Running {
            saved,
            tempo,
            dirty: false,
            remote,
            _thread: thread,
            tracks: count,
            scenes,
            slots,
            lanes,
            returns: return_lanes,
            _timer: timer,
            _autosave: autosave_timer,
        })
    });
}

/// Reads the studio's slot states, progress and meters into the grid.
fn tick(app: &AppWindow) {
    with_running(|r| {
        // Edits the audio thread let go of are freed here.
        while r.remote.trash.pop().is_ok() {}
        while r.remote.midi_out.pop().is_ok() {}
        let m = &r.remote.monitor;
        for s in 0..r.scenes {
            for t in 0..r.tracks {
                let i = s * r.tracks + t;
                let Some(mut slot) = r.slots.row_data(i) else {
                    continue;
                };
                let state = match m.slot(t, s) {
                    SlotState::Empty => 0,
                    SlotState::Stopped => 1,
                    SlotState::Queued => 2,
                    SlotState::Playing => 3,
                };
                if slot.state != state {
                    slot.state = state;
                    r.slots.set_row_data(i, slot);
                }
            }
        }
        for t in 0..r.tracks {
            let Some(mut lane) = r.lanes.row_data(t) else {
                continue;
            };
            let progress = m.progress(t);
            let level = meter(lane.level, m.take_peak(t));
            let stopping = m.stopping(t);
            if (lane.progress - progress).abs() > 0.002
                || (lane.level - level).abs() > 0.002
                || lane.stopping != stopping
            {
                lane.progress = progress;
                lane.level = level;
                lane.stopping = stopping;
                r.lanes.set_row_data(t, lane);
            }
        }
        for b in 0..r.returns.row_count() {
            let Some(mut lane) = r.returns.row_data(b) else {
                continue;
            };
            let level = meter(lane.level, m.take_return_peak(b));
            if (lane.level - level).abs() > 0.002 {
                lane.level = level;
                r.returns.set_row_data(b, lane);
            }
        }
        let ui = app.global::<SessionUi>();
        ui.set_playing(m.playing());
        ui.set_blink(m.beat().rem_euclid(1.0) < 0.5);
        ui.set_main_level(meter(ui.get_main_level(), m.take_main_peak()));
    });
}

/// Stops the set and takes it off the channel.
fn close() {
    let engine = ENGINE.with(|e| e.borrow().as_ref().map(|(a, _)| a.clone()));
    if let Some(engine) = engine {
        drop(engine.set_session(None));
    }
    // After the channel let go of the feed, so its last block isn't waited
    // on; dropping the thread joins it.
    RUNNING.with(|r| r.borrow_mut().take());
}

/// Clears the grid after [`close`].
fn closed(app: &AppWindow) {
    let ui = app.global::<SessionUi>();
    ui.set_open(false);
    ui.set_playing(false);
    ui.set_tracks(ModelRc::default());
    ui.set_slots(ModelRc::default());
    ui.set_returns(ModelRc::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_session_has_two_midi_and_two_audio_tracks() {
        let tracks = blank_tracks();
        let kinds: Vec<_> = tracks.iter().map(|t| t.sound == Sound::Audio).collect();
        assert_eq!(kinds, [false, false, true, true]);
        assert!(tracks
            .iter()
            .all(|t| t.slots.len() == SCENES && t.slots.iter().all(Option::is_none)));
        assert_eq!(tracks[2].name, "Audio");
    }

    #[test]
    fn a_name_becomes_a_safe_file_name() {
        assert_eq!(file_name(" Club Jam "), "Club Jam");
        assert_eq!(file_name("A/B: live?"), "A-B- live-");
        assert_eq!(file_name("..."), "");
    }

    #[test]
    fn a_session_saves_and_opens_again() {
        let mut tracks = blank_tracks();
        tracks[1].sends = [0.4, 0.0];
        tracks[2].muted = true;
        let mut file = SetFile::new(tracks, 124.0);
        file.returns = vec![("A Reverb".into(), RETURN_COLOR)];
        let dir = std::env::temp_dir().join(format!("opendj-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Jam.odset");
        set_file::write(&path, &file).unwrap();
        let opened = read(&path, 48_000.0).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(opened.name, "Jam");
        assert_eq!(opened.tempo, 124.0);
        assert!(opened.returns);
        assert_eq!(opened.tracks.len(), 4);
        assert_eq!(opened.tracks[1].sends, [0.4, 0.0]);
        assert!(opened.tracks[2].muted);
    }
}
