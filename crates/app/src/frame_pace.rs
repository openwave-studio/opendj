//! Even motion on fast displays: draw every other refresh when the window
//! can't keep up with every one.
//!
//! On a 120 Hz screen (ProMotion) a frame has 8.3 ms. When the window takes
//! longer than that to draw, about half the frames miss their refresh and
//! the waveforms move in uneven steps (8 ms, 17 ms, 8 ms…), which shows as
//! stutter even though most frames are on time. An even 60 frames a second
//! looks smoother, so the pacer drops to every other refresh while too many
//! frames run long, and tries every refresh again once they are well under.
//! While paced, the UI timer's work runs just before each paced frame, so
//! its changes don't draw frames of their own in between.
//! Separate from Settings › Waveforms › Quality: drawing the waveforms is a
//! small part of the window's frame.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

/// Displays at least this fast get paced; slower ones draw every refresh.
const FAST_DISPLAY_HZ: f64 = 90.0;
/// How long each check counts frames for.
const CHECK_FOR: Duration = Duration::from_secs(2);
/// Waiting before trying every refresh again, and after a change.
const RETRY_AFTER: Duration = Duration::from_secs(10);
/// A frame runs long when the window's drawing takes more than this share
/// of the refresh (the UI timer and the waveforms need the rest).
const LONG: f64 = 0.75;
/// Every other refresh when more than this share of frames run long.
const LONG_SHARE: f64 = 0.10;
/// Back to every refresh when fewer than this share of frames take more
/// than [`BACK`] of the refresh.
const BACK_SHARE: f64 = 0.02;
const BACK: f64 = 0.6;

#[derive(Default)]
struct Pacer {
    half: bool,
    since: Option<Instant>,
    frames: u32,
    /// Frames over [`LONG`] of the refresh, or over [`BACK`] at half rate.
    slow: u32,
    changed: Option<Instant>,
}

thread_local! {
    static PACER: RefCell<Pacer> = RefCell::new(Pacer::default());
    /// When a paced frame last ran the UI timer's work.
    static FRAME_TICK: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// The UI timer leaves its work to paced frames while they come: its own
/// changes (meters, clocks, the waveforms' moves) would otherwise draw a
/// frame of their own between two paced ones, back to uneven steps.
const FRAME_TICKS_FOR: Duration = Duration::from_millis(40);

/// A paced frame is about to run the UI timer's work.
pub fn tick_from_frame(now: Instant) {
    FRAME_TICK.with(|t| t.set(Some(now)));
}

/// Whether the UI timer should do its work itself at `now`.
pub fn tick_on_timer(now: Instant) -> bool {
    FRAME_TICK.with(|t| {
        t.get()
            .is_none_or(|at| now.saturating_duration_since(at) > FRAME_TICKS_FOR)
    })
}

impl Pacer {
    /// Returns the new state when it changed.
    fn frame_drawn(
        &mut self,
        took: Duration,
        moving: bool,
        refresh_hz: Option<f64>,
        now: Instant,
    ) -> Option<bool> {
        let Some(hz) = refresh_hz.filter(|&hz| moving && hz >= FAST_DISPLAY_HZ) else {
            // Nothing to pace: count afresh next time.
            (self.since, self.frames, self.slow) = (None, 0, 0);
            return None;
        };
        let refresh = 1.0 / hz;
        let since = *self.since.get_or_insert(now);
        self.frames += 1;
        let limit = if self.half { BACK } else { LONG };
        if took.as_secs_f64() > limit * refresh {
            self.slow += 1;
        }
        let elapsed = now.saturating_duration_since(since);
        let check = if self.half { RETRY_AFTER } else { CHECK_FOR };
        if elapsed < check {
            return None;
        }
        let share = self.slow as f64 / self.frames.max(1) as f64;
        (self.since, self.frames, self.slow) = (Some(now), 0, 0);
        let settled = self
            .changed
            .is_none_or(|c| now.saturating_duration_since(c) >= RETRY_AFTER);
        let half = if self.half {
            !(settled && share < BACK_SHARE)
        } else {
            share > LONG_SHARE
        };
        if half == self.half {
            return None;
        }
        self.half = half;
        self.changed = Some(now);
        Some(half)
    }

    /// Refreshes between moving frames.
    fn refreshes(&self, refresh_hz: Option<f64>, low: bool) -> u32 {
        let Some(hz) = refresh_hz.filter(|&hz| hz >= 65.0) else {
            return 1;
        };
        let mut n = if self.half && hz >= FAST_DISPLAY_HZ {
            2
        } else {
            1
        };
        if low {
            // Low: about 60 frames a second, in whole refreshes so each
            // frame moves the same distance.
            n = n.max((hz / 60.0).round() as u32);
        }
        n.max(1)
    }
}

/// The window drew a frame in `took`, while a deck moved or not.
pub fn frame_drawn(took: Duration, moving: bool, refresh_hz: Option<f64>, now: Instant) {
    let changed = PACER.with_borrow_mut(|p| p.frame_drawn(took, moving, refresh_hz, now));
    if let (Some(half), Some(hz)) = (changed, refresh_hz) {
        eprintln!(
            "frame pace: {} ({:.0} Hz display)",
            if half {
                "every other refresh, the window takes too long for every one"
            } else {
                "every refresh"
            },
            hz
        );
    }
}

/// For the frame log.
pub fn report(refresh_hz: Option<f64>, low: bool) -> String {
    let n = PACER.with_borrow(|p| p.refreshes(refresh_hz, low));
    match refresh_hz {
        Some(hz) => format!("pace {:.0} fps", hz / n as f64),
        None => "pace unknown".to_string(),
    }
}

/// How long to wait before drawing the next moving frame, the last drawn
/// at `last`: none when every refresh is drawn.
pub fn next_frame_in(
    last: Instant,
    now: Instant,
    refresh_hz: Option<f64>,
    low: bool,
) -> Option<Duration> {
    let n = PACER.with_borrow(|p| p.refreshes(refresh_hz, low));
    let hz = refresh_hz?;
    if n <= 1 {
        return None;
    }
    // A little early, so the frame still makes the refresh it is due for.
    let interval = Duration::from_secs_f64(n as f64 / hz);
    let due = last + interval.saturating_sub(Duration::from_millis(2));
    Some(due.saturating_duration_since(now)).filter(|d| !d.is_zero())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames `took_ms` each at `fps` on a 120 Hz display.
    fn run(p: &mut Pacer, start: Instant, secs: f64, took_ms: f64, fps: f64) -> Instant {
        run_on(p, start, secs, took_ms, fps, 120.0)
    }

    fn run_on(
        p: &mut Pacer,
        start: Instant,
        secs: f64,
        took_ms: f64,
        fps: f64,
        hz: f64,
    ) -> Instant {
        let mut t = start;
        let step = Duration::from_secs_f64(1.0 / fps);
        let end = start + Duration::from_secs_f64(secs);
        while t < end {
            p.frame_drawn(Duration::from_secs_f64(took_ms / 1e3), true, Some(hz), t);
            t += step;
        }
        t
    }

    #[test]
    fn slow_window_at_120_hz_draws_every_other_refresh() {
        let mut p = Pacer::default();
        let t = run(&mut p, Instant::now(), 2.5, 9.0, 120.0);
        assert!(p.half);
        assert_eq!(p.refreshes(Some(120.0), false), 2);
        // Still slow: stays at half rate.
        let t = run(&mut p, t, 25.0, 9.0, 60.0);
        assert!(p.half);
        // Quick again: back to every refresh after the retry wait.
        run(&mut p, t, 25.0, 2.0, 60.0);
        assert!(!p.half);
        assert_eq!(p.refreshes(Some(120.0), false), 1);
    }

    #[test]
    fn quick_window_draws_every_refresh() {
        let mut p = Pacer::default();
        run(&mut p, Instant::now(), 10.0, 4.0, 120.0);
        assert!(!p.half);
    }

    #[test]
    fn sixty_hz_displays_are_left_alone() {
        let mut p = Pacer::default();
        run_on(&mut p, Instant::now(), 10.0, 14.0, 60.0, 60.0);
        assert!(!p.half);
        assert_eq!(p.refreshes(Some(60.0), true), 1);
    }

    #[test]
    fn ui_timer_waits_while_paced_frames_tick() {
        let t = Instant::now();
        assert!(tick_on_timer(t));
        tick_from_frame(t);
        assert!(!tick_on_timer(t + Duration::from_millis(16)));
        assert!(tick_on_timer(t + Duration::from_millis(50)));
    }

    #[test]
    fn low_quality_keeps_whole_refreshes() {
        let p = Pacer::default();
        assert_eq!(p.refreshes(Some(120.0), true), 2);
        assert_eq!(p.refreshes(Some(144.0), true), 2);
        assert_eq!(p.refreshes(Some(165.0), true), 3);
        assert_eq!(p.refreshes(None, true), 1);
    }
}
