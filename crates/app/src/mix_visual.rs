//! Mix Visualizer: live mix-share stacked area, wired each frame from the
//! mixer, Automix schedule and beatgrids into `MixVisUi`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use opendj_app_core::mix_visual::{
    self, audible_count, beat_phase, meter_label, percents, smooth_shares, stacked_paths,
    timeline_columns, MixSchedule, MixTimeline, PLAYHEAD,
};
use opendj_control::{ControlHandle, ControlRegistry};
use opendj_engine::engine::xfader_gains;
use opendj_engine::{Track, VisualPositions, NUM_DECKS};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::automix::AutoMix;
use crate::deck_display::{kept, Decks};
use crate::{settings, shows_four_decks, AppWindow, MixVisTrack, MixVisUi};

pub struct State {
    timeline: MixTimeline,
    mixer: Mixer,
    tracks_ui: Rc<VecModel<MixVisTrack>>,
    phases: Rc<VecModel<f32>>,
    past: Rc<VecModel<SharedString>>,
    future: Rc<VecModel<SharedString>>,
    smoothed: [f32; mix_visual::MAX_DECKS],
    schedule: MixSchedule,
    view: (f32, f32),
    time: f32,
    last: Instant,
}

struct Mixer {
    crossfader: ControlHandle,
    shape: ControlHandle,
    cut_in: ControlHandle,
    reverse: ControlHandle,
    enabled: ControlHandle,
    autodj: ControlHandle,
    external: ControlHandle,
}

impl Mixer {
    fn new(reg: &ControlRegistry) -> Self {
        let get = |g: &str, k: &str| {
            reg.get(g, k)
                .unwrap_or_else(|| panic!("engine control {g},{k}"))
        };
        Self {
            crossfader: get("[Master]", "crossfader"),
            shape: get("[Mixer Profile]", "xFaderShape"),
            cut_in: get("[Mixer Profile]", "xFaderCutIn"),
            reverse: get("[Mixer Profile]", "xFaderReverse"),
            enabled: get("[Mixer]", "crossfader_enabled"),
            autodj: get("[AutoDJ]", "enabled"),
            external: get("[Master]", "external_mixer"),
        }
    }

    fn xfader(&self, orientation: f64) -> f32 {
        if (!self.enabled.get_bool() && !self.autodj.get_bool()) || self.external.get_bool() {
            return 1.0;
        }
        let mut x = self.crossfader.get() as f32;
        if self.reverse.get_bool() {
            x = -x;
        }
        let sides = xfader_gains(x, self.shape.get() as u8, self.cut_in.get() as f32);
        match orientation.round() as i32 {
            0 => sides[0],
            2 => sides[1],
            _ => 1.0,
        }
    }
}

pub fn install(app: &AppWindow, registry: &ControlRegistry) -> Rc<RefCell<State>> {
    let ui = app.global::<MixVisUi>();
    let shown = settings::flag("mix_visual_visible", false);
    ui.set_shown(shown);
    ui.set_playhead(PLAYHEAD);
    ui.set_decks(if shows_four_decks(app.get_layout()) {
        4
    } else {
        2
    });
    let blank = MixVisTrack {
        percent: 0,
        artist: SharedString::new(),
        title: SharedString::new(),
        beats: 0,
        meter: SharedString::new(),
    };
    let tracks_ui = Rc::new(VecModel::from(vec![blank; NUM_DECKS]));
    let phases = Rc::new(VecModel::from(vec![0.0f32; NUM_DECKS]));
    let past = Rc::new(VecModel::from(vec![SharedString::new(); NUM_DECKS]));
    let future = Rc::new(VecModel::from(vec![SharedString::new(); NUM_DECKS]));
    ui.set_tracks(ModelRc::from(tracks_ui.clone()));
    ui.set_phases(ModelRc::from(phases.clone()));
    ui.set_past(ModelRc::from(past.clone()));
    ui.set_future(ModelRc::from(future.clone()));
    ui.on_toggled(|on| settings::set("mix_visual_visible", serde_json::json!(on)));
    let state = Rc::new(RefCell::new(State {
        timeline: MixTimeline::new(),
        mixer: Mixer::new(registry),
        tracks_ui,
        phases,
        past,
        future,
        smoothed: [0.0; mix_visual::MAX_DECKS],
        schedule: MixSchedule::default(),
        view: (0.0, 0.0),
        time: 0.0,
        last: Instant::now(),
    }));
    {
        let state = state.clone();
        ui.on_resized(move |w, h| {
            // Frame already holds this RefCell; a chrome height change can
            // fire resized from set_beats_shown. Skip this tick.
            let Ok(mut s) = state.try_borrow_mut() else {
                return;
            };
            if w > 0.0 && h > 0.0 {
                s.view = (w, h);
            }
        });
    }
    state
}

/// Mix has taken the stacked waveform lanes (2-Deck, 4-Deck, Compact).
/// Grid still draws a waveform in each deck, so GPU scrolling stays on.
pub(crate) fn hides_lane_waveforms(app: &AppWindow) -> bool {
    let layout = app.get_layout();
    app.global::<MixVisUi>().get_shown()
        && layout != crate::PLAYER_LAYOUT
        && layout != crate::PREP_LAYOUT
        && layout != crate::GRID_LAYOUT
        && !app.get_library_expanded()
}

pub fn frame(
    app: &AppWindow,
    state: &mut State,
    decks: &Decks,
    tracks: &[Option<Arc<Track>>; NUM_DECKS],
    visual: &VisualPositions,
    automix: &RefCell<AutoMix>,
    now: Instant,
) {
    let dt = now.duration_since(state.last).as_secs_f32().clamp(0.0, 0.1);
    state.last = now;
    let layout = app.get_layout();
    let n = if shows_four_decks(layout) { 4 } else { 2 };
    let mut levels = [0.0f32; mix_visual::MAX_DECKS];
    let mut energy = 0.12f32;
    for (d, slot) in levels.iter_mut().enumerate().take(n) {
        let h = decks.get(d);
        let live = h.live_input.get() > 0.5 || h.groove.get_bool() || h.looper.get_bool();
        if !(h.play.get_bool() || live) {
            continue;
        }
        let level =
            (h.volume.get() as f32).clamp(0.0, 1.0) * state.mixer.xfader(h.orientation.get());
        *slot = level;
        if level > 0.0 {
            energy = energy.max(h.vu.get() as f32);
        }
    }
    let target = mix_visual::normalize_shares(&levels, n);
    state.smoothed = smooth_shares(state.smoothed, target, dt);
    let advancing = state
        .smoothed
        .iter()
        .take(n)
        .any(|&s| s > mix_visual::AUDIBLE);
    state.time += dt;
    state.timeline.tick(state.smoothed, dt, advancing);

    let ui = app.global::<MixVisUi>();
    // Player and Prep never show Mix; keep the history ticking above.
    if !ui.get_shown() || layout == crate::PLAYER_LAYOUT || layout == crate::PREP_LAYOUT {
        return;
    }
    ui.set_decks(n as i32);

    if let Ok(a) = automix.try_borrow() {
        state.schedule = a.schedule(tracks);
    }
    let schedule = state.schedule;
    let cols = timeline_columns(
        &state.timeline,
        state.smoothed,
        schedule,
        n,
        mix_visual::COLUMNS,
    );
    let mut beat_phases = [0.0f32; mix_visual::MAX_DECKS];
    let pct = percents(state.smoothed, n);
    let mut rows = Vec::with_capacity(NUM_DECKS);
    let model = app.get_decks();
    for d in 0..NUM_DECKS {
        let info = model.row_data(d).unwrap_or_default();
        let (beats, phase) = match tracks[d].as_deref() {
            Some(t) if d < n => {
                let bar = t.beats_per_bar();
                let beat = t.beat_at(visual.seconds(d, now));
                let ph = beat_phase(beat, bar);
                beat_phases[d] = ph;
                (bar.round() as i32, ph)
            }
            _ => (0, 0.0),
        };
        rows.push(MixVisTrack {
            percent: if d < n { pct[d] as i32 } else { 0 },
            artist: info.artist,
            title: info.title,
            beats: if d < n { beats } else { 0 },
            meter: if d < n && beats > 0 {
                meter_label(beats as u32).into()
            } else {
                SharedString::new()
            },
        });
        if state.phases.row_data(d) != Some(phase) {
            state.phases.set_row_data(d, phase);
        }
    }
    let audible = audible_count(state.smoothed, n);
    let beat_rows = rows
        .iter()
        .take(n)
        .filter(|t| t.percent > 0 && t.beats > 0)
        .count();
    ui.set_beats_shown(audible >= 2 && beat_rows > 0);
    ui.set_beat_rows(beat_rows as i32);
    kept(&state.tracks_ui, rows);

    let (w, h) = state.view;
    if w < 1.0 || h < 1.0 {
        return;
    }
    ui.set_view_w(w);
    ui.set_view_h(h);
    let (past, future, div) = stacked_paths(&cols, n, w, h, state.time, energy, beat_phases);
    for d in 0..NUM_DECKS {
        let p: SharedString = past[d].as_str().into();
        let f: SharedString = future[d].as_str().into();
        if state.past.row_data(d).as_deref() != Some(p.as_str()) {
            state.past.set_row_data(d, p);
        }
        if state.future.row_data(d).as_deref() != Some(f.as_str()) {
            state.future.set_row_data(d, f);
        }
    }
    ui.set_dividers(div.into());
}
