//! Timecode vinyl (DVS): a turntable or CDJ playing a timecode record drives
//! a deck, as Mixxx's vinyl control does.
//!
//! Each deck can have a stereo timecode input ([`crate::InputRole::Vinyl1`]
//! to `Vinyl4`). Its audio is decoded in the audio callback, before the
//! decks play, by [`opendj_timecode`] (a port of xwax's decoder), so the
//! record steers the buffer it was heard in, with no thread in between.
//! The deck then plays as a record does (no key lock, speed ramped across
//! the buffer), at the record's speed. The modes are Mixxx's:
//!
//! - **Absolute:** the deck plays where the needle is, pulled gently onto
//!   the record's position while it plays, with a jump for a needle drop.
//!   A loop, or a jump made on the deck (a hot cue, a seek) while it plays,
//!   switches to relative, as the record can't follow them.
//! - **Relative:** the deck follows the record's speed, from wherever it
//!   is in the track. A needle drop goes to the cue point or the nearest
//!   hot cue, with `vinylcontrol_cueing` 1 or 2, else nowhere. The speed
//!   read through a scratch loses a little of the record's motion each
//!   stroke, so the record's position is used to make that up
//!   ([`Sticker`]): a sound stays under the sticker that marks it.
//! - **Constant:** the deck keeps the speed the record had, with `play`
//!   starting and stopping it. Absolute mode turns to constant near the end
//!   of the record, so the needle can go back to the start, and relative
//!   once it reads a position there again.
//!
//! In either of the first two, the needle in the lead-in (the record's
//! first seconds, [`VinylSetup::lead_in`]) holds the deck at the track's
//! start, ready to play. Lifting the needle stops the deck where it is;
//! `play` follows the record.
//!
//! `[ChannelN],passthrough` plays the input instead, as a normal record
//! on a mixer channel would sound, and the record drives nothing.
//!
//! The controls are Mixxx's: `[ChannelN],vinylcontrol_enabled`,
//! `vinylcontrol_mode` (0 absolute, 1 relative, 2 constant),
//! `vinylcontrol_cueing` (0 off, 1 cue point, 2 hot cue),
//! `vinylcontrol_status` (0 off, 1 timecode read, 2 speed only or record
//! end, 3 no signal) and `passthrough`, with `[VinylControl],gain` boosting
//! quiet inputs.
//!
//! The decoder is GPL-3.0-only, which the app store permission doesn't
//! cover, so openDJ Lite builds the engine with `no-dvs`: there a deck
//! can't be given a decoder ([`build_decoder`] says why) and the controls
//! stay off.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use opendj_control::{Behavior, ControlHandle, ControlRegistry};

use crate::controls::deck_group;
use crate::inputs::{pull, InputFeed, Queue};
use crate::NUM_DECKS;

#[cfg(all(feature = "dvs", not(feature = "no-dvs")))]
pub(crate) use opendj_timecode::Decoder;

#[cfg(any(feature = "no-dvs", not(feature = "dvs")))]
pub(crate) use stand_in::Decoder;

/// `vinylcontrol_mode`: the deck plays where the record is.
pub const MODE_ABSOLUTE: u8 = 0;
/// The deck follows the record's speed, but not where it is.
pub const MODE_RELATIVE: u8 = 1;
/// The deck keeps the speed the record had when this mode was picked.
pub const MODE_CONSTANT: u8 = 2;

/// `vinylcontrol_status`: off, or no timecode input or decoder.
pub const STATUS_OFF: f64 = 0.0;
/// Position and speed read off the record.
pub const STATUS_OK: f64 = 1.0;
/// Speed only: the position bits don't check out (yet), or the needle is
/// near the record's end (constant mode until it goes back).
pub const STATUS_SPEED: f64 = 2.0;
/// Nothing on the input: the needle is up, or the input is too quiet.
pub const STATUS_NO_SIGNAL: f64 = 3.0;

/// The level under which the decoder stops reading speed (xwax's), and the
/// needle counts as lifted.
const LIFT_DB: f64 = -45.0;
/// A position this far from where the record was heading, or in absolute
/// mode from the deck's, in seconds, is a needle drop.
const JUMP_SECONDS: f64 = 0.5;
/// Seconds over which a playing deck is pulled onto the record's position.
const PULL_SECONDS: f64 = 0.25;
/// The most the pull adds to or takes from the speed.
const MAX_PULL: f64 = 0.1;
/// Relative mode: the most of the record's own speed that making up lost
/// motion adds or takes. While the record plays that is 1 %, a sixth of a
/// semitone, reached only from 20 ms off ([`HEAL_SECONDS`]), so a tune is
/// not heard to change pitch. Under a hand no pitch is steady, and a
/// stroke's loss is made up within the next one; above [`HEAL_FASTEST`]
/// times normal speed (a spin) the position read trails the record, and
/// nothing is made up.
const HEAL: f64 = 0.01;
const HEAL_SECONDS: f64 = 2.0;
const HEAL_SCRATCHING: f64 = 0.1;
const HEAL_FASTEST: f64 = 2.5;
/// A hand is on the record while its speed is further from normal than a
/// pitch fader takes it, or changes by more than this a second, and for
/// [`HAND_SECONDS`] after.
const HAND_SPEEDS: std::ops::Range<f64> = 0.5..1.5;
const HAND_CHANGE: f64 = 2.0;
const HAND_SECONDS: f64 = 0.3;
/// After that silence, a position this far from where the deck expects it,
/// in seconds, is a needle put down elsewhere. A held record comes back
/// within what picking its speed up again loses: up to 110 ms in the
/// scratch tests.
const LIFT_MOVED: f64 = 0.2;
/// Seconds without a signal after which the needle may have been lifted
/// rather than the record held still.
const LIFT_SECONDS: f64 = 0.3;
/// How close to a whole number of turns a jump of the needle is to count
/// as a skip, in seconds, and the most turns a skip jumps.
const SKIP_SECONDS: f64 = 0.05;
const SKIP_TURNS: f64 = 2.0;
/// Speeds at which the record counts as turning, and as stopped again:
/// `play` follows the record.
const MOVING: f64 = 0.05;
const STOPPED: f64 = 0.02;

/// `vinylcontrol_cueing`: a needle drop in relative mode goes nowhere,
pub const CUEING_OFF: u8 = 0;
/// to the cue point,
pub const CUEING_CUE: u8 = 1;
/// or to the hot cue nearest to where the needle landed.
pub const CUEING_HOTCUE: u8 = 2;

/// Frames of each deck's timecode input the scope keeps: about five
/// cycles of the carrier at 48 kHz.
pub const SCOPE_FRAMES: usize = 256;

/// A deck's timecode as last heard, for Settings' signal scope: the newest
/// frames (left against right, which draw a circle when the signal is
/// right), the speed read and the level. Written on the audio thread
/// without waiting, read by the screen.
pub struct VinylScope {
    samples: [AtomicU32; 2 * SCOPE_FRAMES],
    /// Where the next frame goes.
    next: AtomicUsize,
    pitch: AtomicU64,
    level: AtomicU64,
}

impl VinylScope {
    const fn new() -> Self {
        Self {
            samples: [const { AtomicU32::new(0) }; 2 * SCOPE_FRAMES],
            next: AtomicUsize::new(0),
            pitch: AtomicU64::new(0),
            level: AtomicU64::new(0),
        }
    }

    fn push(&self, frames: impl Iterator<Item = [f32; 2]>) {
        let mut at = self.next.load(Ordering::Relaxed);
        for [l, r] in frames {
            self.samples[2 * at].store(l.to_bits(), Ordering::Relaxed);
            self.samples[2 * at + 1].store(r.to_bits(), Ordering::Relaxed);
            at = (at + 1) % SCOPE_FRAMES;
        }
        self.next.store(at, Ordering::Relaxed);
    }

    /// The newest [`SCOPE_FRAMES`] frames, oldest first.
    pub fn frames(&self) -> Vec<[f32; 2]> {
        let at = self.next.load(Ordering::Relaxed);
        (0..SCOPE_FRAMES)
            .map(|k| {
                let i = (at + k) % SCOPE_FRAMES;
                [
                    f32::from_bits(self.samples[2 * i].load(Ordering::Relaxed)),
                    f32::from_bits(self.samples[2 * i + 1].load(Ordering::Relaxed)),
                ]
            })
            .collect()
    }

    /// The record's speed as read, in multiples of normal speed.
    pub fn pitch(&self) -> f64 {
        f64::from_bits(self.pitch.load(Ordering::Relaxed))
    }

    /// The timecode's level in dB full scale, after the input boost.
    pub fn level_db(&self) -> f64 {
        f64::from_bits(self.level.load(Ordering::Relaxed))
    }
}

static SCOPES: [VinylScope; NUM_DECKS] = [const { VinylScope::new() }; NUM_DECKS];

/// Deck `deck`'s (0 to 3) scope.
pub fn scope(deck: usize) -> &'static VinylScope {
    &SCOPES[deck.min(NUM_DECKS - 1)]
}

/// What a deck's timecode is: the record (a name from
/// [`opendj_timecode::Format::from_name`], such as `serato_2a` or
/// `traktor_a`), its speed and the input's level.
#[derive(Clone, Debug, PartialEq)]
pub struct VinylSetup {
    pub timecode: String,
    /// The record turns at 45 rpm rather than 33⅓.
    pub rpm45: bool,
    /// The input is straight from a turntable, at phono level, rather than
    /// a line (a CDJ, or a mixer's phono preamp).
    pub phono: bool,
    /// Seconds of the record before the track starts (Mixxx's lead-in
    /// time): the needle there holds the deck at the track's start.
    pub lead_in: f64,
    /// The input's left and right are swapped, and put right before the
    /// timecode is read (see [`detect`]).
    pub swapped: bool,
    /// One side of the input has its two wires the wrong way round, and
    /// is put right.
    pub reversed: bool,
}

/// What [`detect`] found on a timecode input: the fields of
/// [`VinylSetup`] that read it.
#[derive(Clone, Debug, PartialEq)]
pub struct VinylFound {
    pub timecode: String,
    pub rpm45: bool,
    pub phono: bool,
    pub swapped: bool,
    pub reversed: bool,
    /// The record's speed while it was heard, 1.0 being normal.
    pub pitch: f64,
}

/// Why [`detect`] found no timecode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VinylFault {
    /// Nothing on the input: the needle is up, the record is still, or
    /// nothing is plugged in.
    NoSignal,
    /// The signal's tops are cut off: a line-level source on a phono
    /// input, or too much gain.
    TooLoud,
    /// The left side is much quieter than the right: a loose wire or plug.
    WeakLeft,
    /// The same for the right side.
    WeakRight,
    /// A signal, but no timecode this build reads, or the record isn't
    /// playing forwards near normal speed.
    Unknown,
}

/// The longest a deck's input is kept for [`detect`], in samples: 1.5 s of
/// stereo at 192 kHz.
const HEARD_MOST: usize = 576_000;

/// A stretch of a deck's timecode input, kept for [`detect`]. Filled on the
/// audio thread without waiting, once [`listen`] asks.
struct Heard {
    samples: std::sync::OnceLock<Box<[AtomicU32]>>,
    /// Samples wanted; 0 when nothing is.
    wanted: AtomicUsize,
    /// Counts [`listen`]'s requests, from 1.
    request: AtomicUsize,
    /// The audio thread's own: the request it is filling, how far, and the
    /// last one it filled.
    filling: AtomicUsize,
    filled: AtomicUsize,
    done: AtomicUsize,
}

impl Heard {
    const fn new() -> Self {
        Self {
            samples: std::sync::OnceLock::new(),
            wanted: AtomicUsize::new(0),
            request: AtomicUsize::new(0),
            filling: AtomicUsize::new(0),
            filled: AtomicUsize::new(0),
            done: AtomicUsize::new(0),
        }
    }

    /// Audio thread: keeps `frames` while more are wanted. Only this side
    /// counts what is filled, so a [`listen`] in the middle of it starts
    /// the next buffer from nothing.
    fn push(&self, frames: impl Iterator<Item = [f32; 2]>) {
        let wanted = self.wanted.load(Ordering::Acquire);
        if wanted == 0 {
            return;
        }
        let request = self.request.load(Ordering::Acquire);
        if self.done.load(Ordering::Relaxed) == request {
            return;
        }
        let mut at = if self.filling.load(Ordering::Relaxed) == request {
            self.filled.load(Ordering::Relaxed)
        } else {
            self.filling.store(request, Ordering::Relaxed);
            0
        };
        let Some(samples) = self.samples.get() else {
            return;
        };
        for [l, r] in frames {
            if at + 2 > wanted {
                break;
            }
            samples[at].store(l.to_bits(), Ordering::Relaxed);
            samples[at + 1].store(r.to_bits(), Ordering::Relaxed);
            at += 2;
        }
        self.filled.store(at, Ordering::Relaxed);
        if at + 2 > wanted {
            self.done.store(request, Ordering::Release);
        }
    }
}

static HEARD: [Heard; NUM_DECKS] = [const { Heard::new() }; NUM_DECKS];

/// Starts keeping the next `frames` frames of deck `deck`'s timecode input
/// (with `[VinylControl],gain` applied, cable faults not put right), for
/// [`heard`] to hand over. Not for the audio thread.
pub fn listen(deck: usize, frames: usize) {
    let h = &HEARD[deck.min(NUM_DECKS - 1)];
    h.wanted.store(0, Ordering::Release);
    h.samples
        .get_or_init(|| (0..HEARD_MOST).map(|_| AtomicU32::new(0)).collect());
    h.wanted
        .store((frames * 2).clamp(2, HEARD_MOST), Ordering::Release);
    h.request.fetch_add(1, Ordering::AcqRel);
}

/// Stops keeping deck `deck`'s input: nobody waits for it any more.
pub fn forget(deck: usize) {
    HEARD[deck.min(NUM_DECKS - 1)]
        .wanted
        .store(0, Ordering::Release);
}

/// What [`listen`] asked for, interleaved, once all of it has come in; it
/// is handed over once.
pub fn heard(deck: usize) -> Option<Vec<f32>> {
    let h = &HEARD[deck.min(NUM_DECKS - 1)];
    let wanted = h.wanted.load(Ordering::Acquire);
    if wanted == 0 || h.done.load(Ordering::Acquire) != h.request.load(Ordering::Acquire) {
        return None;
    }
    let samples = h.samples.get()?;
    let out = samples[..wanted]
        .iter()
        .map(|s| f32::from_bits(s.load(Ordering::Relaxed)))
        .collect();
    h.wanted.store(0, Ordering::Release);
    Some(out)
}

/// The lookup tables built so far.
#[cfg(all(feature = "dvs", not(feature = "no-dvs")))]
fn lookups() -> std::sync::MutexGuard<'static, Vec<std::sync::Arc<opendj_timecode::Lookup>>> {
    use std::sync::{Arc, Mutex, OnceLock, PoisonError};

    static LOOKUPS: OnceLock<Mutex<Vec<Arc<opendj_timecode::Lookup>>>> = OnceLock::new();
    LOOKUPS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// The lookup table of `format`, built once and shared. It is built
/// without holding the others up.
#[cfg(all(feature = "dvs", not(feature = "no-dvs")))]
fn lookup(
    format: opendj_timecode::Format,
) -> Result<std::sync::Arc<opendj_timecode::Lookup>, String> {
    if let Some(l) = lookups().iter().find(|l| l.format() == format) {
        return Ok(l.clone());
    }
    let built = std::sync::Arc::new(opendj_timecode::Lookup::build(format));
    let mut cache = lookups();
    Ok(match cache.iter().find(|l| l.format() == format) {
        Some(l) => l.clone(),
        None => {
            cache.push(built.clone());
            built
        }
    })
}

/// Works out what timecode `frames` carry (interleaved stereo at
/// `sample_rate`, from [`heard`]: a second or more of a record playing
/// forwards near normal speed): the record, 33 or 45, phono or line level,
/// and swapped or reversed cables. A record is found in tens of
/// milliseconds; finding none tries every code and can take seconds, with
/// tables built on the way (they are dropped after, but for the ones
/// decks already use). For a low-priority thread, never the audio or the
/// UI thread.
#[cfg(all(feature = "dvs", not(feature = "no-dvs")))]
pub fn detect(frames: &[f32], sample_rate: u32) -> Result<VinylFound, VinylFault> {
    use std::sync::Arc;

    use opendj_timecode::{Fault, Lookup, RecordSpeed, Side};

    let mut own: Vec<Arc<Lookup>> = Vec::new();
    let found = opendj_timecode::detect(frames, sample_rate, |format| {
        if let Some(l) = own.iter().find(|l| l.format() == format) {
            return l.clone();
        }
        let shared = lookups().iter().find(|l| l.format() == format).cloned();
        let l = shared.unwrap_or_else(|| Arc::new(Lookup::build(format)));
        own.push(l.clone());
        l
    });
    match found {
        Ok(d) => Ok(VinylFound {
            timecode: d.format.name().to_string(),
            rpm45: d.speed == RecordSpeed::Rpm45,
            phono: d.phono,
            swapped: d.wiring.swapped,
            reversed: d.wiring.reversed,
            pitch: d.pitch,
        }),
        Err(Fault::NoSignal) => Err(VinylFault::NoSignal),
        Err(Fault::TooLoud) => Err(VinylFault::TooLoud),
        Err(Fault::Weak(Side::Left)) => Err(VinylFault::WeakLeft),
        Err(Fault::Weak(Side::Right)) => Err(VinylFault::WeakRight),
        Err(Fault::Unknown) => Err(VinylFault::Unknown),
    }
}

/// openDJ Lite reads no timecode.
#[cfg(any(feature = "no-dvs", not(feature = "dvs")))]
pub fn detect(_: &[f32], _: u32) -> Result<VinylFound, VinylFault> {
    Err(VinylFault::Unknown)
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
    use opendj_timecode::{Format, RecordSpeed, Settings, Wiring};

    let format = Format::from_name(&setup.timecode)
        .ok_or_else(|| format!("Unknown timecode {}", setup.timecode))?;
    let lookup = lookup(format)?;
    let mut settings = Settings::new(sample_rate.round() as u32);
    settings.speed = if setup.rpm45 {
        RecordSpeed::Rpm45
    } else {
        RecordSpeed::Rpm33
    };
    settings.phono = setup.phono;
    settings.wiring = Wiring {
        swapped: setup.swapped,
        reversed: setup.reversed,
    };
    Ok(Box::new(Decoder::new(lookup, settings)))
}

#[cfg(any(feature = "no-dvs", not(feature = "dvs")))]
pub(crate) fn build_decoder(_: &VinylSetup, _: f64) -> Result<Box<Decoder>, String> {
    Err("Timecode vinyl isn't part of this edition of openDJ".to_string())
}

/// What the deck is doing, for the record to steer it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DeckState {
    /// Seconds into the track.
    pub(crate) seconds: f64,
    /// The track's length in seconds.
    pub(crate) duration: f64,
    pub(crate) playing: bool,
    pub(crate) looping: bool,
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
    /// Relative mode, cueing on: the needle dropped at `record` seconds;
    /// the deck goes to its cue point or nearest hot cue, then plays at
    /// `speed`.
    Cue { record: f64, speed: f64, cueing: u8 },
}

/// Relative mode's hold on where the track is against the record, so that
/// a sound stays under its sticker.
///
/// While the record's position reads, the deck should stay as far from it
/// as when the needle came down. What it is off by since is motion the
/// speed reading lost (a stroke's turnaround, a drag too slow to hear),
/// and is made up. A needle that lands somewhere else starts over from
/// there, and one that skips whole turns moves nothing: the track plays
/// on from where the hand put it.
#[derive(Clone, Copy, Debug, Default)]
struct Sticker {
    /// The record's position less the deck's, in seconds, as it should
    /// stay; none until a position reads.
    offset: Option<f64>,
    /// What the deck was behind by when the position last read.
    behind: f64,
    /// The record's speed last buffer, and the seconds a hand still counts
    /// as on it.
    pitch: f64,
    hand: f64,
    /// Seconds without a signal since then.
    quiet: f64,
    /// The next position read counts as a needle drop: vinyl control was
    /// off or in constant mode.
    fresh: bool,
}

/// What [`Sticker::read`] found.
struct Read {
    /// Seconds the deck is behind where it should be (negative: ahead).
    behind: f64,
    /// The needle came down somewhere else.
    landed: bool,
}

impl Sticker {
    /// Starts over at the next position read, as a needle drop if `fresh`.
    fn forget(&mut self, fresh: bool) {
        self.offset = None;
        self.fresh = fresh;
    }

    /// Takes the record at `at` seconds with the deck at `deck`, a `turn`
    /// of the record being that many seconds.
    fn read(&mut self, at: f64, deck: f64, turn: f64) -> Read {
        let offset = at - deck;
        let lifted = self.quiet >= LIFT_SECONDS;
        self.quiet = 0.0;
        let Some(kept) = self.offset else {
            self.offset = Some(offset);
            self.behind = 0.0;
            return Read {
                behind: 0.0,
                landed: std::mem::take(&mut self.fresh),
            };
        };
        let behind = offset - kept;
        // What came at once, since the position last read. The deck goes
        // at the speed read in between, so this is what that speed missed.
        let step = behind - self.behind;
        // Silence, then the record somewhere else: the needle was lifted.
        // A record held still is as silent, and comes back where it was.
        // Without the silence, too far at once to be lost motion: the
        // needle slid, or was put elsewhere quickly.
        let landed = step.abs() > if lifted { LIFT_MOVED } else { JUMP_SECONDS };
        // A skip: whole turns and nothing else, with the needle down.
        let turns = (step / turn).round();
        if !lifted && turns != 0.0 && turns.abs() <= SKIP_TURNS {
            let rest = step - turns * turn;
            if rest.abs() < SKIP_SECONDS {
                self.offset = Some(kept + turns * turn);
                self.behind = behind - turns * turn;
                return Read {
                    behind: self.behind,
                    landed: false,
                };
            }
        }
        // Landed elsewhere, or so far off by now that making it up would
        // take the track off its speed for too long: hold from here.
        if landed || behind.abs() > JUMP_SECONDS {
            self.offset = Some(offset);
            self.behind = 0.0;
            return Read {
                behind: 0.0,
                landed,
            };
        }
        self.behind = behind;
        Read {
            behind,
            landed: false,
        }
    }
}

/// One deck's timecode: its controls, decoder and input.
pub(crate) struct Vinyl {
    scope: &'static VinylScope,
    heard: &'static Heard,
    enabled: ControlHandle,
    mode: ControlHandle,
    cueing: ControlHandle,
    status: ControlHandle,
    passthrough: ControlHandle,
    gain: ControlHandle,
    decoder: Option<Box<Decoder>>,
    feed: Option<InputFeed>,
    lead_in: f64,
    /// Passthrough's queue and this buffer's audio from the input.
    queue: Queue,
    pass: Vec<[f32; 2]>,
    /// Seconds of record in one turn.
    turn: f64,
    sticker: Sticker,
    /// The mode last buffer, to see it change.
    last_mode: u8,
    /// Constant mode: the speed the deck keeps.
    constant: f64,
    /// Constant mode because the needle neared the record's end.
    at_end: bool,
    /// The record is turning: `play` is on.
    moving: bool,
}

impl Vinyl {
    pub(crate) fn new(reg: &ControlRegistry, deck: usize, max_frames: usize) -> Self {
        let g = deck_group(deck);
        let g = g.as_str();
        Self {
            scope: scope(deck),
            heard: &HEARD[deck.min(NUM_DECKS - 1)],
            enabled: reg.create(g, "vinylcontrol_enabled", 0.0, 0.0, 1.0, Behavior::Toggle),
            mode: reg.create(g, "vinylcontrol_mode", 0.0, 0.0, 2.0, Behavior::Free),
            cueing: reg.create(g, "vinylcontrol_cueing", 0.0, 0.0, 2.0, Behavior::Free),
            status: reg.indicator(g, "vinylcontrol_status", 3.0),
            passthrough: reg.create(g, "passthrough", 0.0, 0.0, 1.0, Behavior::Toggle),
            gain: reg.create("[VinylControl]", "gain", 1.0, 1.0, 32.0, Behavior::Linear),
            decoder: None,
            feed: None,
            lead_in: 0.0,
            queue: Queue::default(),
            pass: vec![[0.0; 2]; max_frames],
            turn: 1.8,
            sticker: Sticker {
                fresh: true,
                ..Sticker::default()
            },
            last_mode: MODE_ABSOLUTE,
            constant: 0.0,
            at_end: false,
            moving: false,
        }
    }

    /// Reads from `feed` from now on, or from nothing. Returns the old one,
    /// to be dropped off the audio thread.
    pub(crate) fn set_feed(&mut self, feed: Option<InputFeed>) -> Option<InputFeed> {
        self.queue = Queue::default();
        std::mem::replace(&mut self.feed, feed)
    }

    /// Decodes with `decoder` from now on, with `lead_in` seconds of record
    /// before the track, or with nothing. Returns the old one, to be dropped
    /// off the audio thread.
    pub(crate) fn set_decoder(
        &mut self,
        decoder: Option<Box<Decoder>>,
        lead_in: f64,
    ) -> Option<Box<Decoder>> {
        self.sticker.forget(true);
        self.turn = decoder.as_ref().map_or(1.8, |d| d.turn_seconds());
        self.lead_in = lead_in.max(0.0);
        std::mem::replace(&mut self.decoder, decoder)
    }

    /// Whether the record drives the deck: switched on, with a decoder and
    /// an input, and not passing the input through.
    pub(crate) fn active(&self) -> bool {
        self.enabled.get_bool()
            && self.decoder.is_some()
            && self.feed.is_some()
            && !self.passthrough.get_bool()
    }

    /// The input's audio for this buffer, while the deck plays it through
    /// (`passthrough`): what [`Vinyl::decode`] read.
    pub(crate) fn passing(&self) -> Option<&[[f32; 2]]> {
        (self.passthrough.get_bool() && self.feed.is_some()).then_some(&self.pass[..])
    }

    /// Hands the decoder everything the input sent since the last buffer of
    /// `frames`. Reading it all keeps the delay to the input's own callback:
    /// the decoder needs every sample, not a buffer's worth. Passing the
    /// input through, a buffer's worth is read instead, kept as short as
    /// the other inputs keep theirs, and heard.
    pub(crate) fn decode(&mut self, frames: usize) {
        let Some(feed) = &mut self.feed else {
            return;
        };
        let gain = self.gain.get() as f32;
        if self.passthrough.get_bool() {
            let len = frames.min(self.pass.len());
            let out = &mut self.pass[..len];
            let n = pull(feed, &mut self.queue, out);
            out[n..].fill([0.0; 2]);
            let heard = out[..n].iter().map(|f| [f[0] * gain, f[1] * gain]);
            self.scope.push(heard.clone());
            self.heard.push(heard.clone());
            if let Some(decoder) = &mut self.decoder {
                for [l, r] in heard {
                    decoder.submit_frame(l, r);
                }
            }
            self.publish();
            return;
        }
        self.queue = Queue::default();
        let n = feed.rx.slots() & !1;
        if let Ok(chunk) = feed.rx.read_chunk(n) {
            let (a, b) = chunk.as_slices();
            let heard = a.as_chunks::<2>().0.iter().chain(b.as_chunks::<2>().0);
            let heard = heard.map(|f| [f[0] * gain, f[1] * gain]);
            // The scope only shows the newest frames.
            self.scope
                .push(heard.clone().skip((n / 2).saturating_sub(SCOPE_FRAMES)));
            self.heard.push(heard.clone());
            if let Some(decoder) = &mut self.decoder {
                for [l, r] in heard {
                    decoder.submit_frame(l, r);
                }
            }
            chunk.commit_all();
        }
        feed.queued.store(0, Ordering::Relaxed);
        self.publish();
    }

    /// The speed and level read, for the scope.
    fn publish(&self) {
        if let Some(d) = &self.decoder {
            self.scope
                .pitch
                .store(d.pitch().to_bits(), Ordering::Relaxed);
            self.scope
                .level
                .store(d.level_db().to_bits(), Ordering::Relaxed);
        }
    }

    /// The deck did something the record can't follow (a jump on the
    /// deck while it plays, a loop): absolute mode turns relative, as in
    /// Mixxx. A jump also isn't a needle drop, and relative mode holds the
    /// track to the record from where the jump went.
    pub(crate) fn deck_moved(&mut self, playing: bool) {
        self.deck_jumped();
        if self.active() && self.mode() == MODE_ABSOLUTE && playing {
            self.mode.set(MODE_RELATIVE as f64);
        }
    }

    /// The deck was put somewhere else in the track (a beat jump, a slip
    /// release, a sync snap, a load): relative mode holds the track to the
    /// record from there.
    pub(crate) fn deck_jumped(&mut self) {
        self.sticker.offset = None;
    }

    fn mode(&self) -> u8 {
        self.mode.get().round().clamp(0.0, 2.0) as u8
    }

    /// Where the record wants the deck this buffer of `dt` seconds; sets
    /// `vinylcontrol_status`.
    pub(crate) fn follow(&mut self, deck: DeckState, dt: f64) -> Follow {
        if !self.active() {
            self.status.set(STATUS_OFF);
            self.sticker.forget(true);
            self.moving = false;
            self.at_end = false;
            return Follow::Off;
        }
        let Some(decoder) = &self.decoder else {
            return Follow::Off;
        };
        if deck.looping && self.mode() == MODE_ABSOLUTE {
            self.mode.set(MODE_RELATIVE as f64);
        }
        let mut mode = self.mode();
        let pitch = decoder.pitch();
        let lifted = decoder.level_db() < LIFT_DB;
        let safe = decoder.safe_ms() as f64 / 1000.0;
        // Where the record is at the start of this buffer, in track
        // seconds: the position was read `age` ago, and it has moved on
        // at `pitch` since.
        let record = decoder
            .position()
            .filter(|_| !lifted)
            .map(|p| (p.ms as f64 / 1000.0 + pitch * p.age, p.ms as f64 / 1000.0));
        if mode != self.last_mode {
            self.last_mode = mode;
            self.constant = pitch;
            self.at_end = false;
        }
        // Near the record's end, keep playing at a steady speed so the
        // needle can go back to the start; relative once it reads there.
        if mode == MODE_ABSOLUTE && deck.playing && record.is_some_and(|(_, raw)| raw > safe) {
            mode = MODE_CONSTANT;
            self.mode.set(mode as f64);
            self.last_mode = mode;
            self.constant = pitch;
            self.at_end = true;
        } else if self.at_end && record.is_some_and(|(_, raw)| raw <= safe) {
            mode = MODE_RELATIVE;
            self.mode.set(mode as f64);
            self.last_mode = mode;
            self.at_end = false;
        }
        self.status.set(if lifted {
            STATUS_NO_SIGNAL
        } else if record.is_some() && !self.at_end {
            STATUS_OK
        } else {
            STATUS_SPEED
        });
        if mode == MODE_CONSTANT {
            self.sticker.forget(true);
            return Follow::Speed(if deck.playing { self.constant } else { 0.0 });
        }
        if lifted {
            self.sticker.quiet += dt;
            return Follow::Speed(0.0);
        }
        let Some((at, _)) = record else {
            return Follow::Speed(pitch);
        };
        let at = at - self.lead_in;
        // In the lead-in: wait at the track's start.
        if at < 0.0 {
            self.sticker.forget(false);
            return if deck.seconds > 1e-3 {
                Follow::Jump(0.0, 0.0)
            } else {
                Follow::Speed(0.0)
            };
        }
        if mode == MODE_RELATIVE {
            // A loop, or the deck against either end of the track, can't
            // go where the record does: hold to it again afterwards.
            let stuck = deck.looping || deck.seconds <= 0.0 || deck.seconds >= deck.duration;
            if stuck {
                self.sticker.forget(false);
            }
            let read = self.sticker.read(at, deck.seconds, self.turn);
            let cueing = self.cueing.get().round() as u8;
            if read.landed && cueing != CUEING_OFF {
                // The deck goes to a cue: hold to the record from there.
                self.sticker.forget(false);
                return Follow::Cue {
                    record: at,
                    speed: pitch,
                    cueing,
                };
            }
            if stuck || dt <= 0.0 {
                return Follow::Speed(pitch);
            }
            let change = (pitch - self.sticker.pitch).abs() / dt;
            self.sticker.pitch = pitch;
            if decoder.scratching() || !HAND_SPEEDS.contains(&pitch) || change > HAND_CHANGE {
                self.sticker.hand = HAND_SECONDS;
            } else {
                self.sticker.hand = (self.sticker.hand - dt).max(0.0);
            }
            let heal = if pitch.abs() > HEAL_FASTEST {
                0.0
            } else if self.sticker.hand > 0.0 {
                let most = pitch.abs() * HEAL_SCRATCHING;
                (read.behind / PULL_SECONDS).clamp(-most, most)
            } else {
                let most = pitch.abs() * HEAL;
                (read.behind / HEAL_SECONDS).clamp(-most, most)
            };
            return Follow::Speed(pitch + heal);
        }
        self.sticker.forget(false);
        // Past the track's end the deck waits there.
        if at >= deck.duration {
            return Follow::Speed(0.0);
        }
        let err = at - deck.seconds;
        if err.abs() > JUMP_SECONDS {
            return Follow::Jump(at, pitch);
        }
        // Scratching, the record's position lags its speed: follow the
        // speed alone and pull back once it settles.
        if decoder.scratching() || dt <= 0.0 {
            return Follow::Speed(pitch);
        }
        Follow::Speed(pitch + (err / PULL_SECONDS).clamp(-MAX_PULL, MAX_PULL))
    }

    /// Whether the record sets `play` this buffer: not in constant mode,
    /// where `play` starts and stops the deck.
    pub(crate) fn drives_play(&self) -> bool {
        self.active() && self.mode() != MODE_CONSTANT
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
        pub(crate) fn turn_seconds(&self) -> f64 {
            match *self {}
        }
        pub(crate) fn scratching(&self) -> bool {
            match *self {}
        }
        pub(crate) fn safe_ms(&self) -> i32 {
            match *self {}
        }
        pub(crate) fn position(&self) -> Option<Position> {
            match *self {}
        }
    }
}
