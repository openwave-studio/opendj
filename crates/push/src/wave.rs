//! Clip mode's large waveform on Push 2's screen (a prototype): the
//! selected track's clip scrolling past a fixed playhead, as on openDJ's
//! decks, or an oscilloscope of the track's sound.
//!
//! An audio clip shows its recording, read from the file and laid out on
//! the set's beats through its warp map, so the next bars are visible
//! before they play. A note clip (an instrument, a drum rack) has no file:
//! its sound is drawn as it plays, from the engine's scope ring, with the
//! clip's coming notes to the right of the playhead.
//!
//! Drawn on the CPU into a plain RGB buffer each frame (no Slint shapes),
//! which the screen shows as an image: about a tenth of a millisecond for
//! the whole strip.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use crate::clip::AudioClip;
use crate::control::Controls;
use crate::engine::SlotState;

/// The strip's size: the screen's width, between the heading and the
/// track tabs.
pub const W: usize = 960;
pub const H: usize = 114;
/// Its height under larger text.
pub const H_LARGE: usize = 102;
/// openDJ's DJ decks Clip mode can show over the Session.
pub const DECKS: usize = 4;

/// The clip overview strip's height, along the bottom.
const OVERVIEW: usize = 12;
/// The playhead's column.
pub const PLAYHEAD: usize = W / 2;

/// Beats across the screen, by zoom step.
pub const ZOOMS: [f64; 7] = [2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0];
/// The zoom a new surface starts on: 4 bars.
pub const ZOOM_DEFAULT: usize = 3;
/// Frames across the screen in the scope, by zoom step.
pub const SCOPE_ZOOMS: [usize; 5] = [256, 512, 1024, 2048, 4096];
pub const SCOPE_ZOOM_DEFAULT: usize = 2;

/// What the strip shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// The scrolling waveform.
    Wave,
    /// The waveform up to the playhead and the scope after it, as the
    /// app's large instrument waveform.
    Split,
    /// The track's sound as an oscilloscope.
    Scope,
}

impl Style {
    pub fn label(self) -> &'static str {
        match self {
            Style::Wave => "Wave",
            Style::Split => "Split",
            Style::Scope => "Scope",
        }
    }

    /// The next style round: Wave, Split, Scope.
    pub fn next(self) -> Style {
        match self {
            Style::Wave => Style::Split,
            Style::Split => Style::Scope,
            Style::Scope => Style::Wave,
        }
    }

    /// The previous style round.
    pub fn prev(self) -> Style {
        self.next().next()
    }
}

/// Clip mode's settings, which the encoders turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipView {
    pub style: Style,
    /// Index into [`ZOOMS`].
    pub zoom: usize,
    /// Index into [`SCOPE_ZOOMS`].
    pub scope_zoom: usize,
    /// Beats the view is scrolled from the playhead (negative: back).
    pub offset: f64,
    /// The DJ deck shown over the Session, if any.
    pub deck: Option<usize>,
}

impl Default for ClipView {
    fn default() -> Self {
        ClipView {
            style: Style::Wave,
            zoom: ZOOM_DEFAULT,
            scope_zoom: SCOPE_ZOOM_DEFAULT,
            offset: 0.0,
            deck: None,
        }
    }
}

impl ClipView {
    /// Beats per column.
    pub fn beats_per_px(&self) -> f64 {
        ZOOMS[self.zoom] / W as f64
    }

    /// A short description for the heading: "4 bars", "2 beats".
    pub fn zoom_text(&self) -> String {
        match self.style {
            Style::Scope => format!("{} samples", SCOPE_ZOOMS[self.scope_zoom]),
            Style::Wave | Style::Split => {
                let beats = ZOOMS[self.zoom];
                if beats < 4.0 {
                    format!("{beats:.0} beats")
                } else {
                    format!("{:.0} bars", beats / 4.0)
                }
            }
        }
    }
}

/// A recording's loudness in short bins: each bin's peak and RMS, 0..1.
struct Peaks {
    /// The recording it was made from (its address) and how much of it
    /// was decoded then.
    key: usize,
    decoded: usize,
    built: Instant,
    bins_per_second: f64,
    bins: Vec<[f32; 2]>,
}

/// Bins per second of a recording: finer than a column at the closest
/// zoom for any usual tempo.
const BINS_PER_SECOND: f64 = 400.0;

impl Peaks {
    fn of(clip: &AudioClip) -> Option<Peaks> {
        let audio = clip.data.as_ref()?;
        let per_bin = (audio.sample_rate as f64 / BINS_PER_SECOND).max(1.0) as usize;
        let mut bins = Vec::with_capacity(audio.decoded() / per_bin + 1);
        let (mut n, mut peak, mut sum) = (0usize, 0f32, 0f32);
        for chunk in audio.decoded_chunks() {
            for f in chunk {
                let x = (f[0] + f[1]) * 0.5;
                peak = peak.max(x.abs());
                sum += x * x;
                n += 1;
                if n == per_bin {
                    bins.push([peak.min(1.0), (sum / n as f32).sqrt().min(1.0)]);
                    (n, peak, sum) = (0, 0.0, 0.0);
                }
            }
        }
        Some(Peaks {
            key: Arc::as_ptr(audio) as *const u8 as usize,
            decoded: audio.decoded(),
            built: Instant::now(),
            bins_per_second: audio.sample_rate as f64 / per_bin as f64,
            bins,
        })
    }

    /// The loudest bin between two seconds of the file.
    fn between(&self, from: f64, to: f64) -> [f32; 2] {
        let (a, b) = (from.min(to), from.max(to));
        let i0 = (a * self.bins_per_second).floor();
        let i1 = (b * self.bins_per_second).ceil().max(i0 + 1.0);
        if i1 <= 0.0 || i0 >= self.bins.len() as f64 {
            return [0.0; 2];
        }
        let (i0, i1) = (i0.max(0.0) as usize, (i1 as usize).min(self.bins.len()));
        self.bins[i0..i1]
            .iter()
            .fold([0f32; 2], |m, b| [m[0].max(b[0]), m[1].max(b[1])])
    }
}

/// The strip's colours.
const BG: [u8; 3] = [0x0c, 0x0d, 0x0e];
const GRID_BEAT: [u8; 3] = [0x1f, 0x21, 0x24];
const GRID_BAR: [u8; 3] = [0x3a, 0x3d, 0x42];
const LOOP_MARK: [u8; 3] = [0xb6, 0x9c, 0xff];
const PLAYHEAD_RGB: [u8; 3] = [0xff, 0xff, 0xff];

/// Draws Clip mode's strip; lives on the Push thread with the renderer.
pub struct Waves {
    pixels: Vec<u8>,
    peaks: Option<Peaks>,
    /// The live waveform: one (peak, RMS) per column, newest last.
    live: VecDeque<[f32; 2]>,
    live_track: Option<usize>,
    /// Frames read from the scope ring so far.
    seen: u64,
    /// Frames read but not yet made into a column.
    pending: Vec<f32>,
    /// The latest frames, for the scope.
    recent: VecDeque<f32>,
    /// The engine's frames per second, as measured.
    rate: f64,
    last: Instant,
    /// Time spent drawing the last frame, for the frame-rate check.
    pub draw_time: std::time::Duration,
    /// What the strip says when it has nothing to draw.
    pub hint: String,
    /// The deck lane's track ("Deck 1 · Artist - Title"), when shown.
    pub deck_title: String,
    /// The height the waveform uses (less the overview strip under an
    /// audio clip).
    area: usize,
    /// The strip's height: [`H`], or less under larger text.
    h: usize,
    /// The set's tempo at the last draw.
    tempo: f64,
    /// A deck instrument's lane: its waveform columns, newest last; the
    /// view they come from; its samples read so far; and those not yet
    /// made into a column.
    inst_cols: VecDeque<[f32; 2]>,
    inst_key: usize,
    inst_seen: u64,
    inst_pending: Vec<f32>,
}

impl Default for Waves {
    fn default() -> Self {
        Waves::new()
    }
}

impl Waves {
    pub fn new() -> Waves {
        Waves {
            pixels: vec![0; W * H * 3],
            h: H,
            peaks: None,
            live: VecDeque::with_capacity(W),
            live_track: None,
            seen: 0,
            pending: Vec::new(),
            recent: VecDeque::with_capacity(8192),
            rate: 48_000.0,
            last: Instant::now(),
            draw_time: Default::default(),
            hint: String::new(),
            deck_title: String::new(),
            area: H,
            tempo: 120.0,
            inst_cols: VecDeque::new(),
            inst_key: 0,
            inst_seen: 0,
            inst_pending: Vec::new(),
        }
    }

    /// The strip's height.
    pub fn height(&self) -> usize {
        self.h
    }

    /// Changes the strip's height (larger text leaves it less room).
    pub fn set_height(&mut self, h: usize) {
        if h != self.h {
            self.h = h;
            self.pixels = vec![0; W * h * 3];
            self.area = h;
        }
    }

    /// The deck lane's height: the top half.
    fn lane(&self) -> usize {
        self.h / 2
    }

    /// The strip as 8-bit RGB, `W` x [`Waves::height`].
    pub fn rgb(&self) -> &[u8] {
        &self.pixels
    }

    /// Draws the strip for the selected track.
    pub fn draw(&mut self, c: &Controls, view: &ClipView) {
        let started = Instant::now();
        let m = &c.monitor;
        self.tempo = m.tempo().max(1.0);
        let track = c.selected_track();
        let info = c.tracks();
        let Some(t) = info.get(track) else {
            self.clear();
            self.hint = "No tracks".into();
            return;
        };
        let rgb = split(t.color);
        // Keep the engine's scope ring on this track.
        if m.scope_track() != Some(track) {
            m.set_scope_track(Some(track));
        }
        if self.live_track != Some(track) {
            self.live_track = Some(track);
            self.live.clear();
            self.recent.clear();
            self.pending.clear();
            self.seen = m.scope_written();
        }
        self.take_scope(c, view);

        let playing = (0..crate::clip::SCENES).find(|&s| m.slot(track, s) == SlotState::Playing);
        let scene = playing.or(c.selected_scene());
        self.clear();
        self.hint.clear();
        self.deck_title.clear();
        self.area = self.h;
        match view.style {
            Style::Scope => self.draw_scope(view, rgb, 0, W),
            Style::Wave | Style::Split => {
                let audio = scene.and_then(|s| c.clip_audio(track, s));
                match audio {
                    Some((clip, beats)) => {
                        let pos = match playing {
                            Some(_) => m.progress(track).max(0.0) as f64 * beats,
                            None => 0.0,
                        };
                        self.draw_clip(c, view, &clip, beats, pos, rgb);
                    }
                    None => {
                        self.draw_live(c, view, track, playing, rgb);
                        if playing.is_none() && self.live.iter().all(|b| b[0] < 0.002) {
                            self.hint = format!("{}: play a clip or a note", t.name);
                        }
                    }
                }
                if view.style == Style::Split {
                    // The scope takes over right of the playhead.
                    let x0 = PLAYHEAD + 2;
                    let area = self.area;
                    self.rect(x0, W, 0, area, BG);
                    self.draw_scope(view, rgb, x0, W);
                }
            }
        }
        self.draw_time = started.elapsed();
    }

    /// A DJ deck's waveform in a lane over the Session's (which is
    /// squeezed into the lower half): its track scrolls past the same
    /// playhead at the same zoom, on its own beat grid, so a Session that
    /// follows the deck's tempo lines up under it.
    pub fn deck_lane(&mut self, view: &ClipView, deck: usize, decks: &crate::Decks) {
        let started = Instant::now();
        self.squeeze_down();
        self.rect(0, W, 0, self.lane(), BG);
        self.rect(0, W, self.lane() - 1, 1, GRID_BEAT);
        let instrument = decks
            .instruments
            .read()
            .ok()
            .and_then(|i| i.get(deck).cloned().flatten());
        if let Some(inst) = instrument {
            self.instrument_lane(view, deck, &inst);
            self.draw_time += started.elapsed();
            return;
        }
        let track = decks
            .loaded
            .read()
            .ok()
            .and_then(|t| t.get(deck).cloned().flatten());
        let Some(t) = track else {
            self.deck_title = format!("Deck {}: no track", deck + 1);
            return;
        };
        self.deck_title = if t.artist.is_empty() {
            format!("Deck {} · {}", deck + 1, t.title)
        } else {
            format!("Deck {} · {} - {}", deck + 1, t.artist, t.title)
        };
        let (now, _) = decks.visual.position(deck, Instant::now());
        // Without a grid yet, half-second beats.
        let gridded = t.bpm > 0.0;
        let beat_at = |s: f64| if gridded { t.beat_at(s) } else { s * 2.0 };
        let seconds_at = |b: f64| if gridded { t.seconds_at(b) } else { b / 2.0 };
        let bpp = view.beats_per_px();
        let beat_now = beat_at(now);
        let rel = |x: f64| (x - PLAYHEAD as f64) * bpp + view.offset;
        // Its beats and bars.
        for x in 1..W {
            let (a, b) = (beat_now + rel(x as f64 - 1.0), beat_now + rel(x as f64));
            if a.floor() == b.floor() {
                continue;
            }
            let beat = b.floor() as i64;
            if beat.rem_euclid(4) == 0 {
                self.vline(x, 0, self.lane() - 1, GRID_BAR);
            } else if bpp * (W as f64) <= 32.0 {
                self.vline(x, 0, self.lane() - 1, GRID_BEAT);
            }
        }
        // One slice of the track per column, on a fixed grid of beats
        // (whole multiples of a column's width): each column reads the
        // same part of the track frame after frame, so heights hold
        // still and the picture moves in whole pixels.
        let first = ((beat_now + rel(0.0)) / bpp).floor();
        let len = t.duration.max(0.0);
        if !t.waveform.is_empty() {
            let half = (self.lane() / 2) as f32 - 2.0;
            let mid = self.lane() / 2;
            for x in 0..W {
                let beat = (first + x as f64) * bpp;
                let (sa, sb) = (seconds_at(beat), seconds_at(beat + bpp));
                if sb <= 0.0 || sa >= len {
                    continue;
                }
                let Some(sl) = t.waveform.overview_of(sa.max(0.0), sb.min(len), 1).pop() else {
                    continue;
                };
                let [peak, rms, mids, highs] = sl.map(|v| v as f32 / 255.0);
                let lows = (1.0 - mids - highs).max(0.0);
                let rgb = band_color(lows, mids, highs);
                // The bins keep the square root of the level: back towards
                // the level, for the same contrast as the Session's lane.
                let p = (peak.powf(1.6) * half) as usize;
                let r = (rms.powf(1.6) * half) as usize;
                self.vline(x, mid - p.min(mid), mid + p + 1, scale(rgb, 0.5));
                self.vline(x, mid - r.min(mid), mid + r + 1, rgb);
            }
        }
        self.vline(PLAYHEAD - 1, 0, self.lane() - 1, PLAYHEAD_RGB);
        self.vline(PLAYHEAD, 0, self.lane() - 1, PLAYHEAD_RGB);
        self.draw_time += started.elapsed();
    }

    /// A deck's instrument (a plug-in, a hardware synth) in the lane, as
    /// the app's large instrument waveform: its sound scrolling up to the
    /// playhead, the notes it holds beside it, and its scope after it.
    fn instrument_lane(&mut self, view: &ClipView, deck: usize, inst: &crate::DeckInstrument) {
        self.deck_title = format!("Deck {} · {}", deck + 1, inst.name);
        let key = Arc::as_ptr(&inst.view) as usize;
        let wave = inst.view.wave();
        let written = inst.view.written();
        if key != self.inst_key || written < self.inst_seen {
            self.inst_key = key;
            self.inst_cols.clear();
            self.inst_pending.clear();
            self.inst_seen = written;
        }
        // The samples new since the last frame, from the end of its ring.
        let fresh = (written - self.inst_seen).min(wave.len() as u64) as usize;
        self.inst_seen = written;
        self.inst_pending
            .extend_from_slice(&wave[wave.len() - fresh..]);
        // Columns of the same beats as the Session's lane, at its tempo.
        let per = (inst.view.rate() as f64 * 60.0 / self.tempo * view.beats_per_px())
            .round()
            .max(1.0) as usize;
        let columns = self.inst_pending.len() / per;
        for chunk in self.inst_pending.chunks_exact(per).take(columns) {
            let peak = chunk.iter().fold(0f32, |m, x| m.max(x.abs()));
            let rms = (chunk.iter().map(|x| x * x).sum::<f32>() / chunk.len() as f32).sqrt();
            if self.inst_cols.len() == PLAYHEAD {
                self.inst_cols.pop_front();
            }
            self.inst_cols.push_back([peak.min(1.0), rms.min(1.0)]);
        }
        self.inst_pending.drain(..columns * per);
        if self.inst_pending.len() > 48_000 {
            self.inst_pending.clear();
        }
        let rgb = LOOP_MARK;
        let half = (self.lane() / 2) as f32 - 2.0;
        let mid = self.lane() / 2;
        let n = self.inst_cols.len();
        let cols: Vec<[f32; 2]> = self.inst_cols.iter().copied().collect();
        for (i, [peak, rms]) in cols.into_iter().enumerate() {
            let x = PLAYHEAD - (n - i);
            let p = (peak.powf(0.8) * half) as usize;
            let r = ((rms * 1.4).min(1.0).powf(0.8) * half) as usize;
            self.vline(x, mid - p.min(mid), mid + p + 1, scale(rgb, 0.5));
            self.vline(x, mid - r.min(mid), mid + r + 1, rgb);
        }
        // The notes it holds, high notes higher, by the playhead.
        let held = inst.view.held();
        for note in (0..128u32).filter(|n| held >> n & 1 == 1) {
            let k = (note.clamp(24, 108) - 24) as usize;
            let y = (self.lane() - 6) - k * (self.lane() - 10) / 84;
            self.rect(PLAYHEAD - 16, PLAYHEAD - 2, y, 3, PLAYHEAD_RGB);
        }
        // Its scope after the playhead.
        let span = SCOPE_ZOOMS[view.scope_zoom];
        self.rect(PLAYHEAD + 1, W, 0, self.lane() - 1, BG);
        self.scope_lines(&wave, span, (PLAYHEAD + 2, W), (0, self.lane() - 1), rgb);
        self.vline(PLAYHEAD - 1, 0, self.lane() - 1, PLAYHEAD_RGB);
        self.vline(PLAYHEAD, 0, self.lane() - 1, PLAYHEAD_RGB);
    }

    /// The Session's strip, halved in height, into the lower half (rows
    /// averaged in pairs).
    fn squeeze_down(&mut self) {
        let row = W * 3;
        let lane = self.lane();
        let rows = self.h - lane;
        // Bottom up, so no row is written before it is read.
        for y in (0..rows).rev() {
            let (a, b) = (2 * y, (2 * y + 1).min(self.h - 1));
            for i in 0..row {
                let v = (self.pixels[a * row + i] as u16 + self.pixels[b * row + i] as u16) / 2;
                self.pixels[(lane + y) * row + i] = v as u8;
            }
        }
    }

    fn clear(&mut self) {
        for (i, b) in self.pixels.iter_mut().enumerate() {
            *b = BG[i % 3];
        }
    }

    /// Reads the engine's newest frames into the live waveform's columns,
    /// scrolling at the set's tempo whether or not it plays.
    fn take_scope(&mut self, c: &Controls, view: &ClipView) {
        let m = &c.monitor;
        let mut fresh = Vec::new();
        self.seen = m.read_scope(self.seen, &mut fresh);
        for &x in &fresh {
            if self.recent.len() == 8192 {
                self.recent.pop_front();
            }
            self.recent.push_back(x);
        }
        self.pending.extend_from_slice(&fresh);
        // The engine's sample rate, learnt from how fast frames arrive
        // (the ring has no clock of its own).
        let dt = self.last.elapsed().as_secs_f64();
        self.last = Instant::now();
        if dt > 0.005 && dt < 0.25 && !fresh.is_empty() {
            let seen = fresh.len() as f64 / dt;
            self.rate += (seen - self.rate) * 0.05;
        }
        // Every column holds the same number of frames (one column's
        // beats at the set's tempo), so a steady sound draws steady
        // heights and the picture moves with the audio.
        let per = (self.rate * 60.0 / m.tempo().max(1.0) * view.beats_per_px())
            .round()
            .max(1.0) as usize;
        let columns = self.pending.len() / per;
        for chunk in self.pending.chunks_exact(per).take(columns) {
            let peak = chunk.iter().fold(0f32, |m, x| m.max(x.abs()));
            let rms = (chunk.iter().map(|x| x * x).sum::<f32>() / chunk.len() as f32).sqrt();
            if self.live.len() == W {
                self.live.pop_front();
            }
            self.live.push_back([peak.min(1.0), rms.min(1.0)]);
        }
        self.pending.drain(..columns * per);
        // Never more than a few columns' worth waiting.
        if self.pending.len() > 48_000 {
            self.pending.clear();
        }
    }

    /// An audio clip around the playhead at clip beat `pos`, looping.
    fn draw_clip(
        &mut self,
        c: &Controls,
        view: &ClipView,
        clip: &AudioClip,
        beats: f64,
        pos: f64,
        rgb: [u8; 3],
    ) {
        let key = clip
            .data
            .as_ref()
            .map(|a| (Arc::as_ptr(a) as *const u8 as usize, a.decoded()));
        let stale = match (&self.peaks, key) {
            // Still decoding: read again at most once a second.
            (Some(p), Some((k, d))) => {
                p.key != k || (p.decoded != d && p.built.elapsed().as_secs_f32() > 1.0)
            }
            _ => true,
        };
        if stale {
            self.peaks = Peaks::of(clip);
        }
        let Some(peaks) = self.peaks.take() else {
            return;
        };
        let tempo = c.monitor.tempo().max(1.0);
        let bpp = view.beats_per_px();
        let beats = beats.max(1e-6);
        self.area = self.h - OVERVIEW - 2;
        // The set's beat at the playhead, for the grid.
        let now = c.monitor.beat();
        let rel = |x: usize| (x as f64 - PLAYHEAD as f64) * bpp + view.offset;
        self.grid(|x| now + rel(x), bpp);
        let mut columns = [[0f32; 2]; W];
        let mut loop_marks = Vec::new();
        // Columns sit on a fixed grid of clip beats (whole multiples of
        // a column's width), so each one reads the same bins frame after
        // frame and the picture moves in whole pixels; columns read at
        // shifting spots would change height every frame.
        let first = ((pos + rel(0)) / bpp).floor();
        for (x, col) in columns.iter_mut().enumerate() {
            let a = ((first + x as f64) * bpp).rem_euclid(beats);
            let b = a + bpp;
            if b >= beats {
                loop_marks.push(x);
            }
            let (s0, _) = clip.seconds(clip.start + a, tempo);
            let (s1, _) = clip.seconds(clip.start + b.min(beats), tempo);
            *col = peaks.between(s0, s1);
        }
        let gain = clip.gain.max(0.05);
        for (x, col) in columns.iter().enumerate() {
            self.column(x, col[0] * gain, col[1] * gain, rgb);
        }
        for x in loop_marks {
            self.dashed(x, LOOP_MARK);
        }
        self.playhead();
        // The whole clip along the bottom, with the part on screen boxed,
        // as Live's clip overview.
        let mut overview = [[0f32; 2]; W];
        for (x, col) in overview.iter_mut().enumerate() {
            let a = x as f64 / W as f64 * beats;
            let b = (x + 1) as f64 / W as f64 * beats;
            let (s0, _) = clip.seconds(clip.start + a, tempo);
            let (s1, _) = clip.seconds(clip.start + b, tempo);
            *col = peaks.between(s0, s1);
        }
        let from = (pos + rel(0)).rem_euclid(beats) / beats;
        let span = (ZOOMS[view.zoom] / beats).min(1.0);
        let at = pos / beats;
        self.overview(&overview, gain, rgb, from, span, at);
        self.peaks = Some(peaks);
    }

    /// The track's sound as it plays, up to the playhead; after it, the
    /// clip's coming notes.
    fn draw_live(
        &mut self,
        c: &Controls,
        view: &ClipView,
        track: usize,
        playing: Option<usize>,
        rgb: [u8; 3],
    ) {
        let bpp = view.beats_per_px();
        let now = c.monitor.beat();
        self.grid(|x| now + (x as f64 - PLAYHEAD as f64) * bpp, bpp);
        let n = self.live.len();
        let live: Vec<[f32; 2]> = self.live.iter().copied().collect();
        for (i, col) in live.into_iter().enumerate() {
            let x = PLAYHEAD as isize - (n - i) as isize;
            if x >= 0 {
                self.column(x as usize, col[0], col[1], rgb);
            }
        }
        // Coming notes: a bar per note, high notes higher.
        if let Some(s) = playing {
            if let Some((beats, notes)) = c.notes(track, s) {
                let lo = c.loop_start(track, s);
                let beats = beats.max(1e-6);
                let pos = c.monitor.progress(track).max(0.0) as f64 * beats;
                let (min, max) = notes
                    .iter()
                    .fold((127u8, 0u8), |(a, b), n| (a.min(n.pitch), b.max(n.pitch)));
                let span = (max.saturating_sub(min)).max(12) as f64;
                let dim = scale(rgb, 0.8);
                for loop_n in 0..((ZOOMS[view.zoom] / beats).ceil() as usize + 1) {
                    for note in &notes {
                        if note.muted || note.start < lo || note.start >= lo + beats {
                            continue;
                        }
                        let start = note.start - lo + loop_n as f64 * beats - pos;
                        if start + note.length < 0.0 {
                            continue;
                        }
                        let x0 = PLAYHEAD as f64 + start.max(0.0) / bpp;
                        let x1 = PLAYHEAD as f64 + (start + note.length) / bpp;
                        if x0 >= W as f64 {
                            continue;
                        }
                        let y =
                            8.0 + (1.0 - (note.pitch - min) as f64 / span) * (self.h as f64 - 20.0);
                        self.rect(x0 as usize, x1.min(W as f64) as usize, y as usize, 4, dim);
                    }
                }
            }
        }
        self.playhead();
    }

    /// The last frames as an oscilloscope, steadied on a rising zero
    /// crossing.
    fn draw_scope(&mut self, view: &ClipView, rgb: [u8; 3], x0: usize, x1: usize) {
        let recent: Vec<f32> = self.recent.iter().copied().collect();
        let h = self.area;
        self.scope_lines(&recent, SCOPE_ZOOMS[view.scope_zoom], (x0, x1), (0, h), rgb);
    }

    /// `samples` (oldest first) as an oscilloscope in columns `xs` and
    /// rows `ys`: the last `span` before the newest `span`, steadied on a
    /// rising zero crossing and scaled to fit.
    fn scope_lines(
        &mut self,
        samples: &[f32],
        span: usize,
        (x0, x1): (usize, usize),
        (y0, h): (usize, usize),
        rgb: [u8; 3],
    ) {
        let n = samples.len();
        let mid = (h / 2) as f32;
        let width = x1 - x0;
        for x in (x0..x1).step_by(120) {
            self.vline(x, y0, y0 + h, GRID_BEAT);
        }
        self.rect(x0, x1, y0 + h / 2, 1, GRID_BAR);
        if n < span + 2 {
            return;
        }
        // Look for the trigger in the frames before the last `span`.
        let search_end = n - span;
        let search_start = search_end.saturating_sub(span);
        let start = (search_start + 1..search_end)
            .rev()
            .find(|&i| samples[i - 1] <= 0.0 && samples[i] > 0.0)
            .unwrap_or(search_end);
        // Scaled to fit, as a scope's auto gain: a quiet synth fills the
        // strip too.
        let loudest = samples[start..(start + span).min(n)]
            .iter()
            .fold(0.1f32, |m, v| m.max(v.abs()));
        let half = (mid - 3.0) / loudest.min(1.0);
        let mut last_y: Option<usize> = None;
        for x in x0..x1 {
            let i = start + (x - x0) * span / width;
            let v = samples.get(i).copied().unwrap_or(0.0);
            let y = y0 + (mid - v * half).round().clamp(0.0, h as f32 - 1.0) as usize;
            let (a, b) = match last_y {
                Some(l) => (l.min(y), l.max(y)),
                None => (y, y),
            };
            self.vline(x, a, b + 1, rgb);
            if x + 1 < x1 {
                self.vline(x + 1, a, b + 1, scale(rgb, 0.45));
            }
            last_y = Some(y);
        }
    }

    /// Beat and bar lines; `beat_at` gives the set's beat at a column.
    fn grid(&mut self, beat_at: impl Fn(usize) -> f64, bpp: f64) {
        // At the widest zooms, bars only.
        let beats_shown = bpp * W as f64;
        for x in 1..W {
            let (a, b) = (beat_at(x - 1), beat_at(x));
            if a.floor() == b.floor() {
                continue;
            }
            let beat = b.floor() as i64;
            if beat.rem_euclid(4) == 0 {
                let color = if beat.rem_euclid(16) == 0 {
                    scale(GRID_BAR, 1.5)
                } else {
                    GRID_BAR
                };
                self.vline(x, 0, self.h, color);
            } else if beats_shown <= 32.0 {
                self.vline(x, 0, self.h, GRID_BEAT);
            }
        }
    }

    /// One column of the waveform: the peak as a darker outline, the RMS
    /// brighter inside, mirrored around the middle.
    fn column(&mut self, x: usize, peak: f32, rms: f32, rgb: [u8; 3]) {
        let half = (self.area / 2) as f32 - 2.0;
        let mid = self.area / 2;
        let p = (peak.min(1.0).powf(0.8) * half) as usize;
        let r = ((rms * 1.4).min(1.0).powf(0.8) * half) as usize;
        self.vline(x, mid - p.min(mid), mid + p + 1, scale(rgb, 0.5));
        self.vline(x, mid - r.min(mid), mid + r + 1, rgb);
    }

    /// The overview strip: `from` and `span` (fractions of the clip) box
    /// the part on screen, wrapping round the loop; `at` marks the
    /// playhead.
    fn overview(
        &mut self,
        cols: &[[f32; 2]],
        gain: f32,
        rgb: [u8; 3],
        from: f64,
        span: f64,
        at: f64,
    ) {
        let y0 = self.h - OVERVIEW;
        self.rect(0, W, y0, OVERVIEW, [0x08, 0x09, 0x0a]);
        let mid = y0 + OVERVIEW / 2;
        let half = (OVERVIEW / 2 - 1) as f32;
        let ink = scale(rgb, 0.7);
        for (x, c) in cols.iter().enumerate() {
            let p = ((c[0] * gain).min(1.0) * half) as usize;
            self.vline(x, mid - p, mid + p + 1, ink);
        }
        let x0 = (from * W as f64) as usize;
        let w = ((span * W as f64) as usize).max(2);
        let white = [0xff; 3];
        for (a, b) in [(x0, (x0 + w).min(W)), (0, (x0 + w).saturating_sub(W))] {
            if b > a {
                self.rect(a, b, y0, 1, white);
                self.rect(a, b, self.h - 1, 1, white);
                self.vline(a, y0, self.h, white);
                self.vline(b - 1, y0, self.h, white);
            }
        }
        let px = ((at * W as f64) as usize).min(W - 1);
        self.vline(px, y0, self.h, white);
    }

    fn playhead(&mut self) {
        self.vline(PLAYHEAD - 1, 0, self.h, PLAYHEAD_RGB);
        self.vline(PLAYHEAD, 0, self.h, PLAYHEAD_RGB);
    }

    fn dashed(&mut self, x: usize, rgb: [u8; 3]) {
        for y in (0..self.h).step_by(6) {
            self.vline(x, y, (y + 3).min(self.h), rgb);
        }
    }

    fn vline(&mut self, x: usize, y0: usize, y1: usize, rgb: [u8; 3]) {
        if x >= W {
            return;
        }
        for y in y0..y1.min(self.h) {
            let i = (y * W + x) * 3;
            self.pixels[i..i + 3].copy_from_slice(&rgb);
        }
    }

    fn rect(&mut self, x0: usize, x1: usize, y: usize, h: usize, rgb: [u8; 3]) {
        for x in x0..x1.max(x0 + 1).min(W) {
            self.vline(x, y, y + h, rgb);
        }
    }
}

/// openDJ's RGB waveform colours (the waveform crate's first RGB
/// palette): bass deep red, mids amber, highs ice blue.
const BAND_LOW: [f32; 3] = [0xc8 as f32, 0x37 as f32, 0x2d as f32];
const BAND_MID: [f32; 3] = [0xf0 as f32, 0xa8 as f32, 0x30 as f32];
const BAND_HIGH: [f32; 3] = [0xb4 as f32, 0xe4 as f32, 0xff as f32];

/// A column's colour from its bands' shares, as the app's shader mixes
/// it: the palette colours weighted by share, kept vivid, at the
/// brightness of the colours they come from.
fn band_color(low: f32, mid: f32, high: f32) -> [u8; 3] {
    let w = [low * low + 1e-5, mid * mid + 1e-5, high * high + 1e-5];
    let sum = w[0] + w[1] + w[2];
    let vmax = |c: [f32; 3]| c[0].max(c[1]).max(c[2]);
    let c: [f32; 3] = std::array::from_fn(|i| {
        (w[0] * BAND_LOW[i] + w[1] * BAND_MID[i] + w[2] * BAND_HIGH[i]) / sum
    });
    let v = (w[0] * vmax(BAND_LOW) + w[1] * vmax(BAND_MID) + w[2] * vmax(BAND_HIGH)) / sum;
    let k = v / vmax(c).max(0.35 * 255.0);
    c.map(|x| (x * k).min(255.0) as u8)
}

fn split(rgb: u32) -> [u8; 3] {
    [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]
}

fn scale(rgb: [u8; 3], k: f32) -> [u8; 3] {
    rgb.map(|v| (v as f32 * k).min(255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::{demo_set, Clip, Sound, Track, SCENES};
    use crate::surface::{Mode, Surface, CLIP, ENCODER_FIRST};

    /// The demo set with an audio track playing a loud-then-quiet loop.
    fn with_loop() -> (crate::engine::Studio, Controls, usize) {
        let rate = 48_000u32;
        // 4 beats at 120 BPM: two loud beats, two quiet ones.
        let frames: Vec<[f32; 2]> = (0..rate as usize * 2)
            .map(|i| {
                let x = (i as f32 * 0.05).sin() * if i < rate as usize { 0.9 } else { 0.05 };
                [x, x]
            })
            .collect();
        let mut clip = Clip::new("Loop", 4.0, vec![]);
        clip.audio = Some(AudioClip {
            path: "loop.wav".into(),
            data: Some(Arc::new(opendj_engine::track::Audio::from_frames(
                rate, frames,
            ))),
            stream: None,
            warp: Vec::new(),
            start: 0.0,
            gain: 1.0,
            vinyl: false,
            pitch: 0.0,
            begin: None,
            once: false,
        });
        let mut set = demo_set();
        let mut slots = vec![None; SCENES];
        slots[0] = Some(clip);
        set.push(Track::new("Loop", Sound::Audio, slots));
        let (s, r) = crate::engine::Studio::new(&set, rate as f64, 120.0);
        let c = Controls::new(&set, &[0x2080ff; 8], r.commands, r.monitor);
        (s, c, set.len() - 1)
    }

    fn lit(w: &Waves, x0: usize, x1: usize) -> usize {
        (0..H)
            .flat_map(|y| (x0..x1).map(move |x| (y, x)))
            .filter(|&(y, x)| {
                let i = (y * W + x) * 3;
                // The track's blue, not the grey grid.
                w.rgb()[i + 2] > 0x50 && w.rgb()[i] < 0x30
            })
            .count()
    }

    #[test]
    fn an_audio_clip_shows_what_comes_next() {
        let (mut s, c, t) = with_loop();
        c.select_track(t);
        c.launch(t, 0);
        let mut out = vec![[0.0; 2]; 512];
        s.process(&mut out);
        let mut w = Waves::new();
        // 2 beats across: the loud first beat right of the playhead, the
        // quiet end of the loop left of it.
        let view = ClipView {
            zoom: 0,
            ..ClipView::default()
        };
        w.draw(&c, &view);
        let (before, after) = (lit(&w, 0, PLAYHEAD - 2), lit(&w, PLAYHEAD + 1, W));
        assert!(after > before * 3, "ahead {after}, behind {before}");
        assert!(w.hint.is_empty());
    }

    #[test]
    fn a_note_clip_draws_its_sound_as_it_plays() {
        let (mut s, c, _) = with_loop();
        // The drums' first clip.
        c.select_track(0);
        c.launch(0, 0);
        let mut w = Waves::new();
        let view = ClipView::default();
        let mut out = vec![[0.0; 2]; 960];
        for _ in 0..60 {
            s.process(&mut out);
            w.draw(&c, &view);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(c.monitor.scope_track(), Some(0));
        assert!(w.live.iter().any(|b| b[0] > 0.01), "the kicks were heard");
        // The scope finds it too.
        let scope = ClipView {
            style: Style::Scope,
            ..view
        };
        w.draw(&c, &scope);
        assert!(lit(&w, 0, W) > 0 || w.rgb().iter().any(|&b| b > 0x80));
        // Split: the sound so far left of the playhead, the scope right.
        let split = ClipView {
            style: Style::Split,
            ..view
        };
        w.draw(&c, &split);
        // Coloured (not the grey grid or the white playhead) pixels.
        let coloured = |x0: usize, x1: usize| {
            (0..H)
                .flat_map(|y| (x0..x1).map(move |x| (y * W + x) * 3))
                .filter(|&i| {
                    let p = &w.rgb()[i..i + 3];
                    p.iter().max().unwrap() - p.iter().min().unwrap() > 0x20
                })
                .count()
        };
        assert!(coloured(0, PLAYHEAD - 2) > 0, "the waveform on the left");
        assert!(coloured(PLAYHEAD + 2, W) > 0, "the scope on the right");
    }

    #[test]
    fn clip_button_and_encoders() {
        let (_s, c, _) = with_loop();
        let mut s = Surface::new();
        s.input(&[0xB0, CLIP, 127], &c);
        assert_eq!(s.mode, Mode::Clip);
        assert_eq!(s.clip.style, Style::Wave);
        // Zoom in a detent's worth.
        s.input(&[0xB0, ENCODER_FIRST, 127 - 5], &c);
        assert_eq!(s.clip.zoom, ZOOM_DEFAULT - 1);
        // Scroll, then let go while stopped: it stays.
        s.input(&[0x90, 1, 127], &c);
        s.input(&[0xB0, ENCODER_FIRST + 1, 10], &c);
        assert!(s.clip.offset > 0.0);
        s.input(&[0x80, 1, 0], &c);
        assert!(s.clip.offset > 0.0);
        // Clip again: split; again, the scope; and again, the waveform.
        s.input(&[0xB0, CLIP, 127], &c);
        assert_eq!(s.clip.style, Style::Split);
        s.input(&[0xB0, CLIP, 127], &c);
        assert_eq!(s.clip.style, Style::Scope);
        s.input(&[0xB0, CLIP, 127], &c);
        assert_eq!(s.clip.style, Style::Wave);
    }

    #[test]
    fn setup_switches_to_larger_text_and_back() {
        let (_s, c, _) = with_loop();
        let mut s = Surface::new();
        assert!(!s.larger_text, "dense by default");
        s.input(&[0xB0, crate::surface::SETUP, 127], &c);
        assert!(s.larger_text);
        s.input(&[0xB0, crate::surface::SETUP, 127], &c);
        assert!(!s.larger_text);
        // The strip follows: less height under larger text.
        let mut w = Waves::new();
        assert_eq!(w.height(), H);
        w.set_height(H_LARGE);
        w.draw(&c, &ClipView::default());
        assert_eq!(w.rgb().len(), W * H_LARGE * 3);
    }

    #[test]
    fn drawing_the_strip_is_quick() {
        let (mut s, c, t) = with_loop();
        c.select_track(t);
        c.launch(t, 0);
        let mut out = vec![[0.0; 2]; 512];
        s.process(&mut out);
        let mut w = Waves::new();
        let view = ClipView::default();
        w.draw(&c, &view);
        let start = Instant::now();
        for _ in 0..30 {
            w.draw(&c, &view);
        }
        // Generous for a debug build on a busy runner; well under 1 ms in
        // release.
        assert!(start.elapsed() / 30 < std::time::Duration::from_millis(15));
    }
}

#[cfg(test)]
mod deck_tests {
    /// A deck lane's height at the default height.
    const LANE: usize = H / 2;
    use super::*;
    use crate::surface::{Mode, Surface, CLIP, UPPER_FIRST};

    fn decks() -> crate::Decks {
        use opendj_engine::track::{Waveform, WAVEFORM_RATE};
        // Ten seconds, loud everywhere.
        let bins = vec![[200u8; 8]; (10.0 * WAVEFORM_RATE) as usize];
        let mut t = opendj_engine::Track::streamed("test", "1", "A", "B");
        t.bpm = 120.0;
        t.duration = 10.0;
        t.waveform = Arc::new(Waveform::from_finest(WAVEFORM_RATE, bins));
        let loaded: opendj_engine::LoadedTracks = Default::default();
        loaded.write().unwrap()[1] = Some(Arc::new(t));
        let visual = Arc::new(opendj_engine::VisualPositions::default());
        visual.publish(1, 5.0, 0.0, Instant::now());
        crate::Decks {
            loaded,
            visual,
            instruments: Default::default(),
        }
    }

    #[test]
    fn a_deck_lane_goes_over_the_session() {
        let set = crate::clip::demo_set();
        let (_s, r) = crate::engine::Studio::new(&set, 48_000.0, 120.0);
        let c = Controls::new(&set, &[0; 4], r.commands, r.monitor);
        let mut w = Waves::new();
        let view = ClipView {
            deck: Some(1),
            ..ClipView::default()
        };
        w.draw(&c, &view);
        w.deck_lane(&view, 1, &decks());
        assert_eq!(w.deck_title, "Deck 2 · A - B");
        // The deck's sound fills the top lane on both sides of the
        // playhead (5 s into a 10 s track at 4 bars across).
        let lit = |x: usize| {
            let i = ((LANE / 2) * W + x) * 3;
            w.rgb()[i..i + 3].iter().any(|&v| v > 60)
        };
        assert!(lit(100) && lit(800));
        // An empty deck says so.
        w.deck_lane(&view, 0, &decks());
        assert_eq!(w.deck_title, "Deck 1: no track");
    }

    /// A column of the deck lane, top to bottom.
    fn lane_column(w: &Waves, x: usize) -> Vec<u8> {
        (0..LANE - 1)
            .flat_map(|y| w.rgb()[(y * W + x) * 3..(y * W + x) * 3 + 3].to_vec())
            .collect()
    }

    #[test]
    fn the_deck_lane_moves_without_changing_height() {
        use opendj_engine::track::{Waveform, WAVEFORM_RATE};
        // Uneven levels, so a column read at another spot would differ.
        let bins: Vec<[u8; 8]> = (0..(10.0 * WAVEFORM_RATE) as usize)
            .map(|i| {
                let v = ((i * 7919) % 251) as u8;
                [v, v, v, v, v / 2, v / 3, v / 4, v]
            })
            .collect();
        let decks = decks();
        let mut t = opendj_engine::Track::streamed("test", "1", "A", "B");
        t.bpm = 120.0;
        t.duration = 10.0;
        t.waveform = Arc::new(Waveform::from_finest(WAVEFORM_RATE, bins));
        decks.loaded.write().unwrap()[1] = Some(Arc::new(t));
        let view = ClipView::default();
        let frame = |seconds: f64| {
            decks.visual.publish(1, seconds, 0.0, Instant::now());
            let mut w = Waves::new();
            w.deck_lane(&view, 1, &decks);
            (0..W).map(|x| lane_column(&w, x)).collect::<Vec<_>>()
        };
        // A third of a column later (16 beats over 960 px at 120 BPM).
        let column = 16.0 / W as f64 * 0.5;
        let (a, b) = (frame(5.0), frame(5.0 + column / 3.0));
        // The picture moved by a whole number of pixels (0 or 1) and the
        // columns are unchanged.
        let moved = (0..2).find(|&d| {
            (10..W - 10)
                .filter(|x| x.abs_diff(PLAYHEAD) > 2)
                .all(|x| b[x] == a[x + d])
        });
        assert!(moved.is_some(), "columns changed height between frames");
    }

    #[test]
    fn an_instrument_deck_shows_its_sound_notes_and_scope() {
        let decks = decks();
        let view = Arc::new(opendj_engine::InstrumentView::default());
        decks.instruments.write().unwrap()[2] = Some(crate::DeckInstrument {
            view: view.clone(),
            name: "MicroFreak".into(),
        });
        let mut w = Waves::new();
        let lane = ClipView::default();
        // A 110 Hz saw with A2 held, fed a frame's worth at a time.
        let mut t = 0usize;
        for _ in 0..80 {
            let buf: Vec<f32> = (0..800)
                .map(|_| {
                    t += 1;
                    ((t % 436) as f32 / 436.0 - 0.5) * 0.8
                })
                .collect();
            view.feed(&buf, 1 << 45, 48_000.0);
            w.deck_lane(&lane, 2, &decks);
        }
        assert_eq!(w.deck_title, "Deck 3 · MicroFreak");
        let lilac = |x0: usize, x1: usize| {
            (0..LANE - 1)
                .flat_map(|y| (x0..x1).map(move |x| (y * W + x) * 3))
                .filter(|&i| w.rgb()[i..i + 3] == LOOP_MARK)
                .count()
        };
        // Its sound left of the playhead, the scope right of it.
        assert!(lilac(PLAYHEAD - 200, PLAYHEAD - 20) > 100, "the waveform");
        assert!(lilac(PLAYHEAD + 2, W) > 200, "the scope");
        // The held note by the playhead.
        let white = (0..LANE - 1)
            .filter(|y| w.rgb()[(y * W + PLAYHEAD - 8) * 3..][..3] == PLAYHEAD_RGB)
            .count();
        assert!(white >= 3, "the held note");
    }

    #[test]
    fn the_buttons_over_the_screen_pick_the_deck() {
        let set = crate::clip::demo_set();
        let (_s, r) = crate::engine::Studio::new(&set, 48_000.0, 120.0);
        let c = Controls::new(&set, &[0; 4], r.commands, r.monitor);
        let mut s = Surface::new();
        s.has_decks = true;
        s.input(&[0xB0, CLIP, 127], &c);
        assert_eq!(s.mode, Mode::Clip);
        s.input(&[0xB0, UPPER_FIRST + 2, 127], &c);
        assert_eq!(s.clip.deck, Some(2));
        let (upper, _) = s.menus(&c).expect("deck labels");
        assert!(upper[2].on && upper[2].label == "Deck 3");
        // Again: hidden.
        s.input(&[0xB0, UPPER_FIRST + 2, 127], &c);
        assert_eq!(s.clip.deck, None);
    }
}
