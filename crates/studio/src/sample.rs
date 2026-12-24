//! The sample editor: an audio clip's Clip View, as Live lays it out. The
//! open clip, the view (zoom and scroll), dragging the loop brace and the
//! start marker, and building what `ui/sample_editor.slint` draws.

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::clip::{AudioClip, AudioSet, Clip, MIN_AUDIO_LOOP};
use crate::control::Controls;
use crate::engine::SlotState;
use crate::{color, peaks, AppWindow, Sample, SampleLabel, SampleTime};

/// The rows over the waveform, as `ui/sample_editor.slint` has them: bar
/// numbers, the loop brace, the start marker's flag.
const RULER: f64 = 16.0;
const BRACE: f64 = 10.0;
const FLAG: f64 = 10.0;
/// Pixels per beat, at most zoomed out and in.
const MIN_PPB: f64 = 0.5;
const MAX_PPB: f64 = 2000.0;
/// How near the pointer has to be to an edge to take it, in pixels.
const GRAB: f64 = 5.0;
/// The grids a drag snaps to, coarsest first; the finest at least
/// [`SNAP_PX`] wide is used.
const GRIDS: [f64; 9] = [16.0, 8.0, 4.0, 2.0, 1.0, 0.5, 0.25, 0.125, 0.0625];
const SNAP_PX: f64 = 10.0;
/// A step of the gain box, in dB, and its range (as Live's clip gain).
const GAIN_STEP_DB: f32 = 0.5;
const MIN_GAIN_DB: f32 = -70.0;
const MAX_GAIN_DB: f32 = 24.0;

/// What a drag moves.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Begin,
    LoopStart,
    LoopEnd,
    /// The whole brace, held this many beats from its start.
    Loop(f64),
}

/// The open clip and how it is looked at.
#[derive(Default)]
pub struct Editor {
    pub open: Option<(usize, usize)>,
    w: f64,
    h: f64,
    /// Pixels per beat, and the clip beat at the view's left edge.
    ppb: f64,
    left: f64,
    /// The view still has to be fitted to the clip.
    fit: bool,
    drag: Option<Drag>,
    cursor: i32,
}

impl Editor {
    fn x(&self, beat: f64) -> f64 {
        (beat - self.left) * self.ppb
    }

    fn beat(&self, x: f64) -> f64 {
        self.left + x / self.ppb.max(1e-9)
    }

    /// The grid drags snap to at this zoom.
    fn grid(&self) -> f64 {
        GRIDS
            .iter()
            .rev()
            .copied()
            .find(|g| g * self.ppb >= SNAP_PX)
            .unwrap_or(GRIDS[0])
    }

    fn snapped(&self, beat: f64, free: bool) -> f64 {
        if free {
            beat
        } else {
            let g = self.grid();
            (beat / g).round() * g
        }
    }

    /// Shows the file whole when the loop is a fair part of it, else the
    /// loop and the start marker with some room either side.
    fn fit(&mut self, clip: &Clip, a: &AudioClip) {
        let lo = a.begin().min(a.start);
        let hi = a.start + clip.beats;
        let (lo, hi) = match a.file_beats() {
            Some((f0, f1)) if f1 - f0 <= 8.0 * (hi - lo) => (f0.min(lo), f1.max(hi)),
            _ => (lo - (hi - lo) * 0.25, hi + (hi - lo) * 0.25),
        };
        let span = (hi - lo).max(MIN_AUDIO_LOOP);
        self.ppb = (self.w / (span * 1.04)).clamp(MIN_PPB, MAX_PPB);
        self.left = lo - span * 0.02;
    }

    /// What is under the pointer.
    fn hit(&self, clip: &Clip, a: &AudioClip, x: f64, y: f64) -> Option<Drag> {
        let (l0, l1) = (self.x(a.start), self.x(a.start + clip.beats));
        let bx = self.x(a.begin());
        if y >= RULER + BRACE {
            let on_flag = y < RULER + BRACE + FLAG && x >= bx - 2.0 && x <= bx + FLAG;
            return (on_flag || (x - bx).abs() <= GRAB).then_some(Drag::Begin);
        }
        if (x - l1).abs() <= GRAB {
            Some(Drag::LoopEnd)
        } else if (x - l0).abs() <= GRAB {
            Some(Drag::LoopStart)
        } else if x > l0 && x < l1 {
            Some(Drag::Loop(self.beat(x) - a.start))
        } else {
            None
        }
    }
}

/// The editor, the studio and the window it shows in.
pub struct Ctx {
    editor: RefCell<Editor>,
    controls: Arc<Controls>,
    main: slint::Weak<AppWindow>,
    dirty: Cell<bool>,
    /// The waveform overviews' version when last drawn.
    peaks_seen: Cell<u64>,
}

impl Ctx {
    pub fn new(controls: Arc<Controls>, main: &AppWindow) -> Rc<Ctx> {
        let ctx = Rc::new(Ctx {
            editor: RefCell::new(Editor::default()),
            controls,
            main: main.as_weak(),
            dirty: Cell::new(true),
            peaks_seen: Cell::new(0),
        });
        wire(&main.global::<Sample>(), &ctx);
        ctx
    }

    /// The audio clip in a slot.
    fn audio(&self, track: usize, scene: usize) -> Option<(Clip, AudioClip)> {
        let clip = self.controls.clip(track, scene)?;
        let a = clip.audio.clone()?;
        Some((clip, a))
    }

    /// Opens a slot's audio clip in the panel; false when it holds none.
    pub fn open(&self, track: usize, scene: usize) -> bool {
        if self.audio(track, scene).is_none() {
            return false;
        }
        self.controls.select(track, Some(scene));
        let mut ed = self.editor.borrow_mut();
        if ed.open != Some((track, scene)) {
            ed.open = Some((track, scene));
            ed.fit = true;
            ed.drag = None;
        }
        self.dirty.set(true);
        if let Some(w) = self.main.upgrade() {
            w.set_notes_shown(false);
            w.set_sample_shown(true);
        }
        true
    }

    fn close(&self) {
        self.editor.borrow_mut().open = None;
        if let Some(w) = self.main.upgrade() {
            w.set_sample_shown(false);
        }
    }

    /// Called on the window's timer: follows the selected slot, redraws
    /// when anything changed and moves the playhead. Returns a slot whose
    /// notes should open in its place, when a note clip was selected.
    pub fn tick(&self, changed: bool) -> Option<(usize, usize)> {
        let main = self.main.upgrade()?;
        let c = &self.controls;
        let selected = c.selected_scene().map(|s| (c.selected_track(), s));
        if !main.get_sample_shown() {
            // The piano roll hands over when an audio clip is selected.
            if changed && main.get_notes_shown() {
                if let Some((t, s)) = selected.filter(|&(t, s)| self.audio(t, s).is_some()) {
                    self.open(t, s);
                }
            }
            return None;
        }
        if changed {
            self.dirty.set(true);
            let open = self.editor.borrow().open;
            if let Some((t, s)) = selected.filter(|&at| Some(at) != open) {
                if self.audio(t, s).is_some() {
                    self.open(t, s);
                } else if c.has_clip(t, s) {
                    self.close();
                    return Some((t, s));
                }
            }
        }
        let seen = peaks::version();
        if self.peaks_seen.replace(seen) != seen {
            self.dirty.set(true);
        }
        let mut ed = self.editor.borrow_mut();
        let Some((t, s)) = ed.open else {
            drop(ed);
            self.close();
            return None;
        };
        let Some((clip, a)) = self.audio(t, s) else {
            drop(ed);
            self.close();
            return None;
        };
        let p = main.global::<Sample>();
        if self.dirty.replace(false) && ed.w > 0.0 {
            if std::mem::take(&mut ed.fit) {
                ed.fit(&clip, &a);
            }
            let info = c.tracks().get(t).cloned();
            p.set_track_name(info.as_ref().map_or("", |i| i.name.as_str()).into());
            p.set_track_color(color(
                clip.color.or(info.as_ref().map(|i| i.color)).unwrap_or(0),
            ));
            show(&p, &ed, &clip, &a, c.monitor.tempo());
        }
        let playing = c.monitor.slot(t, s) == SlotState::Playing;
        let progress = c.monitor.progress(t) as f64;
        let x = ed.x(a.start + progress * clip.beats);
        let shown = playing && progress >= 0.0 && x >= 0.0 && x <= ed.w;
        p.set_playhead(if shown { x as f32 } else { -1.0 });
        p.set_cursor(ed.cursor);
        None
    }

    /// The pointer over the waveform: 0 moved, 1 pressed, 2 dragged, 3 let
    /// go.
    fn pointer(&self, kind: i32, x: f64, y: f64, free: bool) {
        let mut ed = self.editor.borrow_mut();
        let Some((t, s)) = ed.open else { return };
        let Some((clip, a)) = self.audio(t, s) else {
            return;
        };
        match kind {
            1 => ed.drag = ed.hit(&clip, &a, x, y),
            3 => ed.drag = None,
            2 => {
                let Some(drag) = ed.drag else { return };
                let end = a.start + clip.beats;
                let set = match drag {
                    Drag::Begin => AudioSet::Begin(ed.snapped(ed.beat(x), free)),
                    Drag::LoopStart => {
                        let start = ed.snapped(ed.beat(x), free).min(end - MIN_AUDIO_LOOP);
                        AudioSet::Loop {
                            start,
                            beats: end - start,
                        }
                    }
                    Drag::LoopEnd => AudioSet::Loop {
                        start: a.start,
                        beats: ed.snapped(ed.beat(x), free) - a.start,
                    },
                    Drag::Loop(held) => AudioSet::Loop {
                        start: ed.snapped(ed.beat(x) - held, free),
                        beats: clip.beats,
                    },
                };
                drop(ed);
                if self.controls.set_audio(t, s, set) {
                    self.dirty.set(true);
                }
                return;
            }
            _ => {}
        }
        ed.cursor = match ed.drag.or_else(|| ed.hit(&clip, &a, x, y)) {
            Some(Drag::LoopStart | Drag::LoopEnd) => 1,
            Some(Drag::Loop(_)) => 2,
            Some(Drag::Begin) => 3,
            None => 0,
        };
    }

    /// A time box dragged by `steps` of its part.
    fn step(&self, what: &str, part: i32, steps: i32) {
        let Some((t, s)) = self.editor.borrow().open else {
            return;
        };
        let Some((clip, a)) = self.audio(t, s) else {
            return;
        };
        let by = steps as f64
            * match part {
                0 => 4.0,
                1 => 1.0,
                _ => 0.25,
            };
        let set = match what {
            "start" => AudioSet::Begin(a.begin() + by),
            "position" => AudioSet::Loop {
                start: a.start + by,
                beats: clip.beats,
            },
            "end" | "length" => AudioSet::Loop {
                start: a.start,
                beats: clip.beats + by,
            },
            _ => return,
        };
        if self.controls.set_audio(t, s, set) {
            self.dirty.set(true);
        }
    }

    /// One of the sample's boxes or buttons.
    fn set(&self, what: &str, v: f32) {
        let Some((t, s)) = self.editor.borrow().open else {
            return;
        };
        let Some((_, a)) = self.audio(t, s) else {
            return;
        };
        let (semis, cents) = pitch_parts(a.pitch);
        let set = match what {
            "loop" => AudioSet::Looped(v > 0.5),
            "gain" => {
                let db = (gain_db(a.gain) + v * GAIN_STEP_DB).clamp(MIN_GAIN_DB, MAX_GAIN_DB);
                AudioSet::Gain(if db <= MIN_GAIN_DB {
                    0.0
                } else {
                    10f32.powf(db / 20.0)
                })
            }
            "gain-reset" => AudioSet::Gain(1.0),
            "pitch" => AudioSet::Pitch((semis + v as i32) as f32 + cents as f32 / 100.0),
            "pitch-reset" => AudioSet::Pitch(cents as f32 / 100.0),
            "cents" => {
                let cents = (cents + v as i32).clamp(-50, 50);
                AudioSet::Pitch(semis as f32 + cents as f32 / 100.0)
            }
            "cents-reset" => AudioSet::Pitch(semis as f32),
            "tempo" => AudioSet::Tempo(v > 0.0),
            _ => return,
        };
        if self.controls.set_audio(t, s, set) {
            self.dirty.set(true);
        }
    }

    /// Scrolls sideways, or zooms around `at`.
    fn scroll(&self, dx: f64, dy: f64, zoom: bool, at: f64) {
        let mut ed = self.editor.borrow_mut();
        if ed.ppb <= 0.0 {
            return;
        }
        if zoom {
            let under = ed.beat(at);
            ed.ppb = (ed.ppb * (dy / 240.0).exp()).clamp(MIN_PPB, MAX_PPB);
            ed.left = under - at / ed.ppb;
        } else {
            let d = if dx != 0.0 { dx } else { dy };
            ed.left -= d / ed.ppb;
        }
        self.dirty.set(true);
    }
}

/// A gain in dB, [`MIN_GAIN_DB`] for silence.
fn gain_db(gain: f32) -> f32 {
    if gain <= 0.0 {
        MIN_GAIN_DB
    } else {
        (20.0 * gain.log10()).max(MIN_GAIN_DB)
    }
}

/// A pitch as whole semitones and the cents left over (-50..=50).
fn pitch_parts(pitch: f32) -> (i32, i32) {
    let semis = pitch.round() as i32;
    (semis, ((pitch - semis as f32) * 100.0).round() as i32)
}

/// A place in the clip as Live writes it: bar 1 starts on beat 0.
fn place(beat: f64) -> SampleTime {
    let sixteenths = (beat * 4.0).round() as i64;
    let bar = sixteenths.div_euclid(16);
    let rest = sixteenths.rem_euclid(16);
    SampleTime {
        // No bar 0: the bar before bar 1 is -1.
        bars: (if bar >= 0 { bar + 1 } else { bar }).to_string().into(),
        beats: (rest / 4 + 1).to_string().into(),
        sixteenths: (rest % 4 + 1).to_string().into(),
    }
}

/// A length as Live writes it: bars, beats and sixteenths from 0.
fn span(beats: f64) -> SampleTime {
    let sixteenths = (beats * 4.0).round().max(0.0) as i64;
    SampleTime {
        bars: (sixteenths / 16).to_string().into(),
        beats: (sixteenths % 16 / 4).to_string().into(),
        sixteenths: (sixteenths % 4).to_string().into(),
    }
}

/// The waveform from pixel `x0` to `x1` as a closed outline, mirrored
/// about `mid`.
fn outline(out: &mut String, amps: &[f32], x0: usize, x1: usize, mid: f64, half: f64) {
    let x1 = x1.min(amps.len());
    if x0 >= x1 {
        return;
    }
    let y = |a: f32| (a as f64 * half).max(0.5);
    let _ = write!(out, "M {x0} {:.1} ", mid - y(amps[x0]));
    for (x, a) in amps.iter().enumerate().take(x1).skip(x0 + 1) {
        let _ = write!(out, "L {x} {:.1} ", mid - y(*a));
    }
    for x in (x0..x1).rev() {
        let _ = write!(out, "L {x} {:.1} ", mid + y(amps[x]));
    }
    out.push_str("Z ");
}

/// Puts the clip on the panel.
fn show(p: &Sample, ed: &Editor, clip: &Clip, a: &AudioClip, tempo: f64) {
    p.set_clip_name(clip.name.as_str().into());
    let name = a.path.file_name().map(|n| n.to_string_lossy());
    p.set_file(name.as_deref().unwrap_or("").into());
    let missing = a.data.is_none() && a.stream.is_none();
    p.set_missing(missing);
    let end = a.start + clip.beats;
    p.set_start(place(a.begin()));
    p.set_end(place(end));
    p.set_position(place(a.start));
    p.set_length(span(clip.beats));
    p.set_looped(!a.once);
    p.set_tempo(
        a.file_tempo()
            .map_or(String::new(), |t| format!("{t:.2}"))
            .into(),
    );
    let db = gain_db(a.gain);
    p.set_gain_text(
        if db <= MIN_GAIN_DB {
            "-inf dB".to_string()
        } else {
            format!("{db:+.1} dB")
        }
        .into(),
    );
    let (semis, cents) = pitch_parts(a.pitch);
    p.set_semitones(format!("{semis:+} st").replace("+0", "0").into());
    p.set_cents(format!("{cents:+} ct").replace("+0", "0").into());

    let w = ed.w.max(0.0) as usize;
    let top = RULER + BRACE + FLAG;
    let (mid, half) = ((top + ed.h) / 2.0, ((ed.h - top) / 2.0 - 2.0).max(1.0));
    // How loud the file is under each pixel.
    let overview = (!missing).then(|| peaks::get(&a.path)).flatten();
    let length = a.file_seconds().unwrap_or(f64::INFINITY);
    let amps: Vec<f32> = match &overview {
        Some(pk) => (0..w)
            .map(|x| {
                let (s0, _) = a.seconds(ed.beat(x as f64), tempo);
                let (s1, _) = a.seconds(ed.beat(x as f64 + 1.0), tempo);
                if s1 <= 0.0 || s0 >= length {
                    0.0
                } else {
                    pk.max(s0.max(0.0), s1)
                }
            })
            .collect(),
        None => Vec::new(),
    };
    let px = |beat: f64| ed.x(beat).clamp(0.0, w as f64) as usize;
    let (l0, l1) = (px(a.start), px(end));
    let (mut outside, mut inside) = (String::new(), String::new());
    outline(&mut outside, &amps, 0, l0, mid, half);
    outline(&mut inside, &amps, l0, l1, mid, half);
    outline(&mut outside, &amps, l1, w, mid, half);
    p.set_wave(outside.into());
    p.set_wave_loop(inside.into());

    // Bar lines and numbers, sparser when zoomed out; beats when there is
    // room for them.
    let mut every = 1.0;
    while every * 4.0 * ed.ppb < 44.0 {
        every *= 2.0;
    }
    let (first, last) = (ed.beat(0.0), ed.beat(ed.w));
    let (mut bars, mut beats, mut labels) = (String::new(), String::new(), Vec::new());
    let mut bar = (first / 4.0 / every).ceil() * every;
    while bar * 4.0 <= last {
        let x = ed.x(bar * 4.0);
        let _ = write!(bars, "M {x:.1} 0 V {:.1} ", ed.h);
        labels.push(SampleLabel {
            x: x as f32,
            text: place(bar * 4.0).bars,
        });
        bar += every;
    }
    if ed.ppb >= 8.0 {
        let mut beat = first.ceil();
        while beat <= last {
            if beat.rem_euclid(4.0) != 0.0 {
                let _ = write!(beats, "M {:.1} {top} V {:.1} ", ed.x(beat), ed.h);
            }
            beat += 1.0;
        }
    }
    p.set_bar_lines(bars.into());
    p.set_beat_lines(beats.into());
    p.set_labels(ModelRc::from(Rc::new(VecModel::from(labels))));

    let file = a.file_beats().unwrap_or((first, last));
    let (f0, f1) = (ed.x(file.0).max(0.0), ed.x(file.1).min(ed.w));
    p.set_file_x(f0 as f32);
    p.set_file_w((f1 - f0).max(0.0) as f32);
    p.set_loop_x(ed.x(a.start) as f32);
    p.set_loop_w((clip.beats * ed.ppb) as f32);
    p.set_begin_x(ed.x(a.begin()) as f32);
}

fn wire(p: &Sample, ctx: &Rc<Ctx>) {
    let weak = Rc::downgrade(ctx);
    p.on_resized(move |w, h| {
        if let Some(ctx) = weak.upgrade() {
            let mut ed = ctx.editor.borrow_mut();
            // The first size it gets is what the clip is fitted to.
            if ed.w <= 0.0 {
                ed.fit = true;
            }
            ed.w = w as f64;
            ed.h = h as f64;
            ctx.dirty.set(true);
        }
    });
    let weak = Rc::downgrade(ctx);
    p.on_scroll(move |dx, dy, zoom, at| {
        if let Some(ctx) = weak.upgrade() {
            ctx.scroll(dx as f64, dy as f64, zoom, at as f64);
        }
    });
    let weak = Rc::downgrade(ctx);
    p.on_pointer(move |kind, x, y, free| {
        if let Some(ctx) = weak.upgrade() {
            ctx.pointer(kind, x as f64, y as f64, free);
        }
    });
    let weak = Rc::downgrade(ctx);
    p.on_step(move |what: SharedString, part, steps| {
        if let Some(ctx) = weak.upgrade() {
            ctx.step(what.as_str(), part, steps);
        }
    });
    let weak = Rc::downgrade(ctx);
    p.on_set(move |what: SharedString, v| {
        if let Some(ctx) = weak.upgrade() {
            ctx.set(what.as_str(), v);
        }
    });
    let weak = Rc::downgrade(ctx);
    p.on_close(move || {
        if let Some(ctx) = weak.upgrade() {
            ctx.close();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &SampleTime) -> String {
        format!("{}.{}.{}", t.bars, t.beats, t.sixteenths)
    }

    #[test]
    fn places_and_lengths_read_as_lives() {
        assert_eq!(text(&place(0.0)), "1.1.1");
        assert_eq!(text(&place(5.25)), "2.2.2");
        assert_eq!(text(&place(-4.0)), "-1.1.1");
        assert_eq!(text(&place(-0.25)), "-1.4.4");
        assert_eq!(text(&span(16.0)), "4.0.0");
        assert_eq!(text(&span(6.5)), "1.2.2");
    }

    #[test]
    fn pitch_splits_into_semitones_and_cents() {
        assert_eq!(pitch_parts(0.0), (0, 0));
        assert_eq!(pitch_parts(-2.25), (-2, -25));
        assert_eq!(pitch_parts(6.5), (7, -50));
    }

    #[test]
    fn drags_snap_to_a_grid_that_fits_the_zoom() {
        let mut ed = Editor {
            ppb: 40.0,
            ..Editor::default()
        };
        assert_eq!(ed.grid(), 0.25);
        assert_eq!(ed.snapped(1.1, false), 1.0);
        assert_eq!(ed.snapped(1.1, true), 1.1);
        ed.ppb = 4.0;
        assert_eq!(ed.grid(), 4.0);
    }
}
