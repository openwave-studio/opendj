//! Timecode vinyl (DVS): a turntable or CDJ playing a timecode record drives
//! a deck, as Mixxx's vinyl control does.
//!
//! Each deck can have a stereo timecode input ([`crate::InputRole::Vinyl1`]
//! to `Vinyl4`). Its audio is decoded in the audio callback, before the
//! decks play, by [`opendj_timecode`] (a port of xwax's decoder), so the
//! record steers the buffer it was heard in, with no thread in between.
//! The deck then plays as a record does (no key lock, speed ramped across
//! the buffer), at the record's speed, and in absolute mode is pulled onto
//! the record's position: gently while it plays, with a jump for a needle
//! drop.
//!
//! The controls are Mixxx's: `[ChannelN],vinylcontrol_enabled`,
//! `vinylcontrol_mode` (0 absolute, 1 relative, 2 constant) and
//! `vinylcontrol_status` (0 off, 1 timecode read, 2 speed only, 3 no
//! signal), with `[VinylControl],gain` boosting quiet inputs.
//!
//! The decoder is GPL-3.0-only, which the app store permission doesn't
//! cover, so openDJ Lite builds the engine with `no-dvs`: there a deck
//! can't be given a decoder ([`build_decoder`] says why) and the controls
//! stay off.

use std::sync::atomic::Ordering;

use opendj_control::{Behavior, ControlHandle, ControlRegistry};

use crate::controls::deck_group;
use crate::inputs::InputFeed;

#[cfg(all(feature = "dvs", not(feature = "no-dvs")))]
pub(crate) use opendj_timecode::Decoder;

#[cfg(any(feature = "no-dvs", not(feature = "dvs")))]
pub(crate) use stand_in::Decoder;

/// `vinylcontrol_mode`: the deck plays where the record is.
pub const MODE_ABSOLUTE: u8 = 0;
/// The deck follows the record's speed and its moves, but not where it is:
/// a needle drop doesn't seek.
pub const MODE_RELATIVE: u8 = 1;
/// The deck keeps the speed the record had when this mode was picked.
pub const MODE_CONSTANT: u8 = 2;

/// `vinylcontrol_status`: off, or no timecode input or decoder.
pub const STATUS_OFF: f64 = 0.0;
/// Position and speed read off the record.
pub const STATUS_OK: f64 = 1.0;
/// Speed only: the position bits don't check out (yet).
pub const STATUS_SPEED: f64 = 2.0;
/// Nothing on the input: the needle is up, or the input is too quiet.
pub const STATUS_NO_SIGNAL: f64 = 3.0;

/// The level under which the decoder stops reading speed (xwax's), and the
/// needle counts as lifted.
const LIFT_DB: f64 = -45.0;
/// A position this far from the deck's, in seconds, is a needle drop (or a
/// seek on the deck): jump there.
const JUMP_SECONDS: f64 = 0.5;
/// Seconds over which a playing deck is pulled onto the record's position.
const PULL_SECONDS: f64 = 0.25;
/// The most the pull adds to or takes from the speed.
const MAX_PULL: f64 = 0.1;
/// Speeds at which the record counts as turning, and as stopped again:
/// `play` follows the record.
const MOVING: f64 = 0.05;
const STOPPED: f64 = 0.02;

/// What a deck's timecode is: the record (a name from
/// [`opendj_timecode::Format::from_name`], such as `serato_2a` or
/// `traktor_a`), its speed and the input's level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VinylSetup {
    pub timecode: String,
    /// The record turns at 45 rpm rather than 33⅓.
    pub rpm45: bool,
    /// The input is straight from a turntable, at phono level, rather than
    /// a line (a CDJ, or a mixer's phono preamp).
    pub phono: bool,
}

/// The timecode names this build can read, for settings to offer; none in
/// openDJ Lite.
pub fn timecodes() -> Vec<(&'static str, &'static str)> {
    #[cfg(all(feature = "dvs", not(feature = "no-dvs")))]
    {
        opendj_timecode::Format::ALL
            .iter()
            .map(|f| (f.name(), f.description()))
            .collect()
    }
    #[cfg(any(feature = "no-dvs", not(feature = "dvs")))]
    {
        Vec::new()
    }
}

/// Makes a decoder for `setup` at `sample_rate`, off the audio thread: its
/// lookup table is built once per timecode (10 to 100 ms) and shared.
#[cfg(all(feature = "dvs", not(feature = "no-dvs")))]
pub(crate) fn build_decoder(setup: &VinylSetup, sample_rate: f64) -> Result<Box<Decoder>, String> {
    use std::sync::{Arc, Mutex, OnceLock};

    use opendj_timecode::{Format, Lookup, RecordSpeed, Settings};

    static LOOKUPS: OnceLock<Mutex<Vec<Arc<Lookup>>>> = OnceLock::new();
    let format = Format::from_name(&setup.timecode)
        .ok_or_else(|| format!("Unknown timecode {}", setup.timecode))?;
    let lookup = {
        let mut cache = LOOKUPS
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| "Timecode tables unavailable".to_string())?;
        match cache.iter().find(|l| l.format() == format) {
            Some(l) => l.clone(),
            None => {
                let l = Arc::new(Lookup::build(format));
                cache.push(l.clone());
                l
            }
        }
    };
    let mut settings = Settings::new(sample_rate.round() as u32);
    settings.speed = if setup.rpm45 {
        RecordSpeed::Rpm45
    } else {
        RecordSpeed::Rpm33
    };
    settings.phono = setup.phono;
    Ok(Box::new(Decoder::new(lookup, settings)))
}

#[cfg(any(feature = "no-dvs", not(feature = "dvs")))]
pub(crate) fn build_decoder(_: &VinylSetup, _: f64) -> Result<Box<Decoder>, String> {
    Err("Timecode vinyl isn't part of this edition of openDJ".to_string())
}

/// What the record asks of its deck this buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Follow {
    /// Not under the record's control: the deck plays as it would.
    Off,
    /// Play at this speed, in multiples of normal speed.
    Speed(f64),
    /// Jump to this many seconds into the track, then play at this speed.
    Jump(f64, f64),
}

/// One deck's timecode: its controls, decoder and input.
pub(crate) struct Vinyl {
    enabled: ControlHandle,
    mode: ControlHandle,
    status: ControlHandle,
    gain: ControlHandle,
    decoder: Option<Box<Decoder>>,
    feed: Option<InputFeed>,
    /// Relative mode: the track's position less the record's.
    offset: Option<f64>,
    /// The mode last buffer, to see it change.
    last_mode: u8,
    /// Constant mode: the speed the deck keeps.
    constant: f64,
    /// The record is turning: `play` is on.
    moving: bool,
}

impl Vinyl {
    pub(crate) fn new(reg: &ControlRegistry, deck: usize) -> Self {
        let g = deck_group(deck);
        let g = g.as_str();
        Self {
            enabled: reg.create(g, "vinylcontrol_enabled", 0.0, 0.0, 1.0, Behavior::Toggle),
            mode: reg.create(g, "vinylcontrol_mode", 0.0, 0.0, 2.0, Behavior::Free),
            status: reg.indicator(g, "vinylcontrol_status", 3.0),
            gain: reg.create("[VinylControl]", "gain", 1.0, 1.0, 32.0, Behavior::Linear),
            decoder: None,
            feed: None,
            offset: None,
            last_mode: MODE_ABSOLUTE,
            constant: 0.0,
            moving: false,
        }
    }

    /// Reads from `feed` from now on, or from nothing. Returns the old one,
    /// to be dropped off the audio thread.
    pub(crate) fn set_feed(&mut self, feed: Option<InputFeed>) -> Option<InputFeed> {
        std::mem::replace(&mut self.feed, feed)
    }

    /// Decodes with `decoder` from now on, or with nothing. Returns the old
    /// one, to be dropped off the audio thread.
    pub(crate) fn set_decoder(&mut self, decoder: Option<Box<Decoder>>) -> Option<Box<Decoder>> {
        self.offset = None;
        std::mem::replace(&mut self.decoder, decoder)
    }

    /// Whether the record drives the deck: switched on, with a decoder and
    /// an input.
    pub(crate) fn active(&self) -> bool {
        self.enabled.get_bool() && self.decoder.is_some() && self.feed.is_some()
    }

    /// Hands the decoder everything the input sent since the last buffer.
    /// Reading it all keeps the delay to the input's own callback: the
    /// decoder needs every sample, not a buffer's worth.
    pub(crate) fn decode(&mut self) {
        let (Some(feed), Some(decoder)) = (&mut self.feed, &mut self.decoder) else {
            // Without a decoder the queue is still emptied, so turning one
            // on doesn't start half a second behind.
            if let Some(feed) = &mut self.feed {
                let n = feed.rx.slots();
                if let Ok(chunk) = feed.rx.read_chunk(n) {
                    chunk.commit_all();
                }
            }
            return;
        };
        let gain = self.gain.get() as f32;
        let n = feed.rx.slots() & !1;
        if let Ok(chunk) = feed.rx.read_chunk(n) {
            let (a, b) = chunk.as_slices();
            for half in [a, b] {
                for f in half.as_chunks::<2>().0 {
                    decoder.submit_frame(f[0] * gain, f[1] * gain);
                }
            }
            chunk.commit_all();
        }
        feed.queued.store(0, Ordering::Relaxed);
    }

    /// Where the record wants the deck, now at `seconds` into a track of
    /// `duration` seconds, for a buffer of `dt` seconds; sets
    /// `vinylcontrol_status`.
    pub(crate) fn follow(&mut self, seconds: f64, duration: f64, dt: f64) -> Follow {
        if !self.active() {
            self.status.set(STATUS_OFF);
            self.offset = None;
            self.moving = false;
            return Follow::Off;
        }
        let Some(decoder) = &self.decoder else {
            return Follow::Off;
        };
        let mode = self.mode.get().round().clamp(0.0, 2.0) as u8;
        let pitch = decoder.pitch();
        let lifted = decoder.level_db() < LIFT_DB;
        let position = decoder.position();
        self.status.set(if lifted {
            STATUS_NO_SIGNAL
        } else if position.is_some() {
            STATUS_OK
        } else {
            STATUS_SPEED
        });
        if mode != self.last_mode {
            self.last_mode = mode;
            self.offset = None;
            self.constant = pitch;
        }
        if mode == MODE_CONSTANT {
            return Follow::Speed(self.constant);
        }
        if lifted {
            return Follow::Speed(0.0);
        }
        let Some(p) = position else {
            return Follow::Speed(pitch);
        };
        // Where the record is at the start of this buffer: the position was
        // read `age` ago, and it has moved on at `pitch` since.
        let record = p.ms as f64 / 1000.0 + pitch * p.age;
        let target = match mode {
            MODE_RELATIVE => record + *self.offset.get_or_insert(seconds - record),
            _ => record,
        };
        let err = target - seconds;
        if err.abs() > JUMP_SECONDS {
            if mode == MODE_RELATIVE {
                // A needle drop moves nothing: the track carries on from here.
                self.offset = Some(seconds - record);
                return Follow::Speed(pitch);
            }
            return Follow::Jump(target.clamp(0.0, duration.max(0.0)), pitch);
        }
        // Scratching, the record's position lags its speed: follow the
        // speed alone and pull back once it settles.
        if decoder.scratching() || dt <= 0.0 {
            return Follow::Speed(pitch);
        }
        Follow::Speed(pitch + (err / PULL_SECONDS).clamp(-MAX_PULL, MAX_PULL))
    }

    /// Whether the deck should be playing at `speed`: on once the record
    /// turns, off once it stops, in between as it was.
    pub(crate) fn moving(&mut self, speed: f64) -> bool {
        let s = speed.abs();
        if s > MOVING {
            self.moving = true;
        } else if s < STOPPED {
            self.moving = false;
        }
        self.moving
    }
}

#[cfg(any(feature = "no-dvs", not(feature = "dvs")))]
mod stand_in {
    /// No decoder in this build: never made (see [`super::build_decoder`]).
    pub(crate) enum Decoder {}

    pub(crate) struct Position {
        pub(crate) ms: i32,
        pub(crate) age: f64,
    }

    impl Decoder {
        pub(crate) fn submit_frame(&mut self, _: f32, _: f32) {
            match *self {}
        }
        pub(crate) fn pitch(&self) -> f64 {
            match *self {}
        }
        pub(crate) fn level_db(&self) -> f64 {
            match *self {}
        }
        pub(crate) fn scratching(&self) -> bool {
            match *self {}
        }
        pub(crate) fn position(&self) -> Option<Position> {
            match *self {}
        }
    }
}
