//! Pure app logic kept out of the Slint UI crate, so its tests and checks do
//! not build the generated UI.
//!
//! Dependency rule: this crate may depend on `opendj-engine` (without
//! default features), `opendj-control` and `opendj-waveform` (until #1914),
//! and std, nothing else. Modules that need settings, plugins, network or
//! `opendj-library` belong in a separate crate, decided when that work starts.

pub mod automix_phrases;
pub mod beat_counter;
