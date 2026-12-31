//! The time the window's pulses, spinners and blinks move with
//! (`Pulse` in ui/pulse.slint), set from the UI tick.

use std::time::Duration;

use crate::{AppWindow, Pulse};
use slint::ComponentHandle;

/// Pulses and spinners move in steps of this: 25 a second.
const STEP: Duration = Duration::from_millis(40);

/// What the pulse properties show `since` the app started: the time in
/// whole steps, and whether the Record and ON AIR blinks are off.
fn at(since: Duration) -> (Duration, bool, bool) {
    let ms = since.as_millis();
    let step = STEP.as_millis();
    let now = Duration::from_millis((ms / step * step) as u64);
    (now, ms % 1400 > 900, ms % 1000 > 600)
}

/// Sets the pulse properties; each changes only when its value does, so
/// a window with no pulse showing doesn't redraw for them.
pub fn set(app: &AppWindow, since: Duration) {
    let (now, record_off, air_off) = at(since);
    let p = app.global::<Pulse>();
    let now = now.as_millis() as i64;
    if p.get_now() != now {
        p.set_now(now);
    }
    if p.get_record_off() != record_off {
        p.set_record_off(record_off);
    }
    if p.get_air_off() != air_off {
        p.set_air_off(air_off);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_in_whole_steps_and_blinks_on_time() {
        let ms = Duration::from_millis;
        assert_eq!(at(ms(0)).0, ms(0));
        assert_eq!(at(ms(39)).0, ms(0));
        assert_eq!(at(ms(41)).0, ms(40));
        assert_eq!(at(ms(1000)), (ms(1000), true, false));
        assert_eq!(at(ms(950)), (ms(920), true, true));
        assert_eq!(at(ms(1450)), (ms(1440), false, false));
    }
}
