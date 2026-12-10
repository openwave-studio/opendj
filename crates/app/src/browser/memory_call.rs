//! Memory cues on the decks: CALL (`memory_prev` / `memory_next`) jumps to
//! the memory cue or saved loop before or after the playhead, as a CDJ's
//! CALL buttons do, and the waveforms are told which to draw.
//!
//! On a paused deck CALL also moves the main cue point there, so CUE comes
//! back to it; a playing deck jumps and plays on. A saved loop is set up,
//! not turned on: RELOOP (or the loop button) plays it, unless a loop is
//! playing already.

use opendj_engine::{Hotcue, NUM_DECKS};

use super::cues::shown_color;
use super::Browser;

/// How near the playhead, in seconds, a point counts as the one it is on:
/// CALL back from just past a point goes to the one before.
const ON_POINT: f64 = 0.25;

/// Where CALL in `direction` (-1 back, 1 on) goes from `now` among the
/// memory cues and saved loops in `cues`: the point and a saved loop's end.
pub(super) fn call_target(cues: &[Hotcue], now: f64, direction: i32) -> Option<(f64, Option<f64>)> {
    let mut points: Vec<(f64, Option<f64>)> = cues
        .iter()
        .filter(|c| c.is_memory())
        .map(|c| (c.seconds, c.end.filter(|&e| e > c.seconds)))
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    if direction > 0 {
        points.into_iter().find(|p| p.0 > now + 0.01)
    } else {
        points.into_iter().rev().find(|p| p.0 < now - ON_POINT)
    }
}

impl Browser {
    /// Called every frame: answers CALL presses and tells the waveforms the
    /// decks' memory cues.
    pub fn tick_memory(&mut self) {
        for deck in 0..NUM_DECKS {
            let id = self.loaded[deck];
            let cues = if id.is_some() {
                self.deck_cues(deck)
            } else {
                Vec::new()
            };
            crate::deck_memory::set(
                deck,
                id.map(|id| (id, crate::deck_memory::marks(&cues, shown_color))),
            );
            let Some(d) = self.cues.decks.get_mut(deck) else {
                continue;
            };
            let presses = [d.memory_call[0].pressed(), d.memory_call[1].pressed()];
            for (pressed, direction) in presses.into_iter().zip([-1, 1]) {
                if !pressed || id.is_none() {
                    continue;
                }
                let duration = d.duration.get();
                if duration <= 0.0 {
                    continue;
                }
                let now = d.playposition.get() * duration;
                let Some((to, end)) = call_target(&cues, now, direction) else {
                    continue;
                };
                d.playposition.set((to / duration).clamp(0.0, 1.0));
                if !d.play.get_bool() {
                    d.cue_point.set(to);
                }
                if let Some(end) = end {
                    if !d.loop_enabled.get_bool() {
                        d.loop_start.set(to);
                        d.loop_end.set(end);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendj_engine::MEMORY_CUE;

    fn cue(number: usize, seconds: f64, end: Option<f64>) -> Hotcue {
        Hotcue {
            number,
            seconds,
            name: String::new(),
            end,
            color: None,
        }
    }

    fn cues() -> Vec<Hotcue> {
        vec![
            cue(MEMORY_CUE + 1, 60.0, Some(68.0)),
            cue(MEMORY_CUE, 30.0, None),
            // A hot cue is no memory cue.
            cue(0, 45.0, None),
        ]
    }

    #[test]
    fn call_on_goes_to_the_next_point() {
        assert_eq!(call_target(&cues(), 0.0, 1), Some((30.0, None)));
        assert_eq!(call_target(&cues(), 30.0, 1), Some((60.0, Some(68.0))));
        assert_eq!(call_target(&cues(), 61.0, 1), None);
    }

    #[test]
    fn call_back_skips_the_point_just_passed() {
        assert_eq!(call_target(&cues(), 70.0, -1), Some((60.0, Some(68.0))));
        assert_eq!(call_target(&cues(), 60.1, -1), Some((30.0, None)));
        assert_eq!(call_target(&cues(), 20.0, -1), None);
    }
}
