//! Desktop Automix: settings, translated status and Slint properties around
//! the UI-free state machine in `opendj_app_core::automix`.

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use opendj_app_core::automix::{self as core, AutomixSettings, Note, Status, WaitHow};
use opendj_control::ControlRegistry;
use opendj_engine::{Track, NUM_DECKS};
use opendj_i18n::tr;

// Re-exported for callers across the app.
pub use opendj_app_core::automix::{
    Host, Press, LENGTHS, LENGTH_NAMES, PHRASES, STYLES, STYLE_NAMES,
};

use crate::automix_phrases::Start;
use crate::AppWindow;

/// Whether the panel last showed a mix under way, for the tutorials.
static MIXING: AtomicBool = AtomicBool::new(false);

/// Whether Automix is mixing two tracks right now, as last shown.
pub fn mixing_shown() -> bool {
    MIXING.load(Ordering::Relaxed)
}

/// Desktop Automix wrapper: settings-backed setters (`set_length`, `set_style`,
/// `set_repeat`) save through the desktop settings store. Read methods pass
/// through via `Deref`; mutating methods are forwarded explicitly.
pub struct AutoMix(core::AutoMix);

impl Deref for AutoMix {
    type Target = core::AutoMix;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AutoMix {
    pub fn new(reg: &ControlRegistry) -> Self {
        let settings = AutomixSettings {
            length: crate::settings::automix_length(),
            style: crate::settings::automix_style(),
            repeat: crate::settings::automix_repeat(),
        };
        Self(core::AutoMix::new(reg, settings))
    }

    pub fn toggle(&mut self) {
        self.0.toggle();
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.0.set_enabled(on);
    }

    pub fn play_album(&mut self) {
        self.0.play_album();
    }

    pub fn set_overrides(&mut self, overrides: HashMap<usize, (Option<usize>, Option<usize>)>) {
        self.0.set_overrides(overrides);
    }

    pub fn mix_now(&mut self) {
        self.0.mix_now();
    }

    pub fn cut_now(&mut self) {
        self.0.cut_now();
    }

    pub fn skip(&mut self) {
        self.0.skip();
    }

    pub fn tick(&mut self, host: &mut dyn Host, tracks: &[Option<Arc<Track>>; NUM_DECKS], dt: f64) {
        self.0.tick(host, tracks, dt);
    }

    /// Picks the panel's mix length and saves it when accepted.
    pub fn set_length(&mut self, i: usize) {
        if self.0.set_length(i) {
            crate::settings::set_automix_length(i);
        }
    }

    /// Picks the panel's mix style and saves it when accepted.
    pub fn set_style(&mut self, i: usize) {
        if self.0.set_style(i) {
            crate::settings::set_automix_style(i);
        }
    }

    /// Saves Repeat after changing it.
    pub fn set_repeat(&mut self, on: bool) {
        self.0.set_repeat(on);
        crate::settings::set_automix_repeat(on);
    }

    /// What Automix is doing, in a line for the panel and the phone remote.
    pub fn status(&self, tracks: &[Option<Arc<Track>>; NUM_DECKS]) -> String {
        format_status(&self.0.status(tracks))
    }

    /// Shows Automix's state on the panel.
    pub fn show(&self, app: &AppWindow, tracks: &[Option<Arc<Track>>; NUM_DECKS]) {
        let status = self.status(tracks);
        MIXING.store(self.mixing_now(), Ordering::Relaxed);
        let on = self.is_on();
        if app.get_automix_on() != on {
            app.set_automix_on(on);
        }
        if app.get_automix_status() != status.as_str() {
            app.set_automix_status(status.into());
        }
        let length = self.shown_length() as i32;
        if app.get_automix_length() != length {
            app.set_automix_length(length);
        }
        let style = self.style() as i32;
        if app.get_automix_style() != style {
            app.set_automix_style(style);
        }
        let repeat = self.repeat();
        if app.get_automix_repeat() != repeat {
            app.set_automix_repeat(repeat);
        }
        // For the Player layout's bar.
        let queued = self.left() as i32;
        if app.get_automix_queued() != queued {
            app.set_automix_queued(queued);
        }
        let live = self.live_deck().map_or(-1, |d| d as i32);
        if app.get_automix_live() != live {
            app.set_automix_live(live);
        }
        let into = self.mixing_into().map_or(-1, |d| d as i32);
        if app.get_automix_into() != into {
            app.set_automix_into(into);
        }
        let (next, next_in) = self.next_up(tracks);
        if app.get_automix_next() != next.as_str() {
            app.set_automix_next(next.into());
        }
        if app.get_automix_next_in() != next_in.as_str() {
            app.set_automix_next_in(next_in.into());
        }
    }
}

/// Words for a core status. Keep in sync with `crates/tablet/src/automix.rs`.
fn format_status(status: &Status) -> String {
    match status {
        Status::Off(Note::None) | Status::None => String::new(),
        Status::Off(Note::NeedsMixer) => {
            tr!("Automix needs openDJ's mixer: set Mixer to openDJ in Settings › Mixer.")
        }
        Status::Off(Note::AddTracks) => tr!("Add tracks to the Automix list first."),
        Status::Off(Note::DeckPaused) => tr!("Stopped: the deck was paused."),
        Status::Off(Note::ListFinished) => tr!("The Automix list has finished."),
        Status::Starting => tr!("Starting…"),
        Status::LoadingNext => tr!("Loading the next track…"),
        Status::LastTrack => tr!("Last track. Add more to keep going."),
        Status::MixingInto(title) => tr!("Mixing into {}", title),
        Status::Waiting { title, left, how } => match how {
            WaitHow::Plain => tr!("Mixing into {} in {}", title, left),
            WaitHow::Start(Start::Outro) => {
                tr!("Mixing into {} at the outro in {}", title, left)
            }
            WaitHow::Start(Start::Phrase) => {
                tr!("Mixing into {} on a phrase in {}", title, left)
            }
            WaitHow::Start(Start::Imported) => {
                tr!("Mixing into {} at its mix point in {}", title, left)
            }
            WaitHow::Start(Start::Paired) => {
                tr!("Mixing into {} as you mixed it before in {}", title, left)
            }
            WaitHow::NoMatch => tr!(
                "Mixing into {} (15 s: tempos too far apart) in {}",
                title,
                left
            ),
            WaitHow::NoPhrases => tr!("Mixing into {} (16 bars: no phrases) in {}", title, left),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::format_status;
    use crate::automix_phrases::Start;
    use opendj_app_core::automix::{Note, Status, WaitHow};

    fn waiting(how: WaitHow) -> Status {
        Status::Waiting {
            title: "Next".into(),
            left: "0:10".into(),
            how,
        }
    }

    #[test]
    fn status_lines_keep_their_english() {
        assert_eq!(format_status(&Status::None), "");
        assert_eq!(format_status(&Status::Off(Note::None)), "");
        assert_eq!(
            format_status(&Status::Off(Note::NeedsMixer)),
            "Automix needs openDJ's mixer: set Mixer to openDJ in Settings › Mixer."
        );
        assert_eq!(
            format_status(&Status::Off(Note::AddTracks)),
            "Add tracks to the Automix list first."
        );
        assert_eq!(
            format_status(&Status::Off(Note::DeckPaused)),
            "Stopped: the deck was paused."
        );
        assert_eq!(
            format_status(&Status::Off(Note::ListFinished)),
            "The Automix list has finished."
        );
        assert_eq!(format_status(&Status::Starting), "Starting…");
        assert_eq!(
            format_status(&Status::LoadingNext),
            "Loading the next track…"
        );
        assert_eq!(
            format_status(&Status::LastTrack),
            "Last track. Add more to keep going."
        );
        assert_eq!(
            format_status(&Status::MixingInto("Next".into())),
            "Mixing into Next"
        );
        for (how, line) in [
            (WaitHow::Plain, "Mixing into Next in 0:10"),
            (
                WaitHow::Start(Start::Outro),
                "Mixing into Next at the outro in 0:10",
            ),
            (
                WaitHow::Start(Start::Phrase),
                "Mixing into Next on a phrase in 0:10",
            ),
            (
                WaitHow::Start(Start::Imported),
                "Mixing into Next at its mix point in 0:10",
            ),
            (
                WaitHow::Start(Start::Paired),
                "Mixing into Next as you mixed it before in 0:10",
            ),
            (
                WaitHow::NoMatch,
                "Mixing into Next (15 s: tempos too far apart) in 0:10",
            ),
            (
                WaitHow::NoPhrases,
                "Mixing into Next (16 bars: no phrases) in 0:10",
            ),
        ] {
            assert_eq!(format_status(&waiting(how)), line);
        }
    }
}
