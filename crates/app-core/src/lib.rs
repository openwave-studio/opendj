//! Pure app logic kept out of the Slint UI crate, so its tests and checks do
//! not build the generated UI.
//!
//! Dependency rule: runtime dependencies are `opendj-engine` (without
//! default features), `opendj-control` and std, nothing else; tests may add
//! dev-dependencies (`hound`). Modules that need settings, plugins, network
//! or `opendj-library` belong in a separate crate, decided when that work
//! starts.

pub mod automix;
pub mod automix_phrases;
pub mod beat_counter;
pub mod vocal_pass;
