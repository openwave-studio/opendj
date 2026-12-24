//! Settings › Appearance › Theme › Language: the language of the interface.
//!
//! The words in the `.slint` files are marked `@tr("…")` and Slint bundles
//! their translations (crates/ui/build.rs); the text made in Rust goes
//! through `opendj_i18n::tr!`, read from the same files in
//! crates/app/translations. Both are switched here.

use opendj_i18n as i18n;
use serde_json::json;

use crate::settings;

pub const KEY: &str = "language";

/// The saved choice: a language code, "en", or "" to follow the system.
fn saved() -> String {
    settings::string(KEY)
}

/// Settings' choices, in order: System, English, then each bundled
/// language under its own name.
fn codes() -> Vec<&'static str> {
    let mut codes = vec![i18n::SYSTEM, i18n::ENGLISH];
    codes.extend(
        i18n::languages()
            .iter()
            .map(|l| l.code)
            // The pseudo-language is for finding clipped labels: it is
            // offered only in a build that was given it.
            .filter(|code| *code != i18n::PSEUDO || std::env::var_os(i18n::ENV).is_some()),
    );
    codes
}

/// The choices' names, in the order of [`chosen`].
pub fn labels() -> Vec<String> {
    let languages = i18n::languages();
    codes()
        .into_iter()
        .map(|code| match code {
            i18n::SYSTEM => i18n::tr!("Match system"),
            i18n::ENGLISH => "English".to_string(),
            code => match languages.iter().find(|l| l.code == code) {
                Some(l) if l.partial() => i18n::tr!("{} (partial)", l.name),
                Some(l) if l.beta => i18n::tr!("{} (beta)", l.name),
                Some(l) => l.name.clone(),
                None => code.to_string(),
            },
        })
        .collect()
}

/// Which of [`labels`] is picked.
pub fn chosen() -> usize {
    let saved = saved();
    codes().iter().position(|c| *c == saved).unwrap_or(0)
}

/// Picks the saved language for text made in Rust. Call first thing, so
/// the start-up steps and anything said before the window exists are in
/// it too; [`install`] then tells Slint.
pub fn start() {
    i18n::select(i18n::pick(&saved()));
}

/// Shows the saved language. Call once the window exists and before it
/// shows: Slint needs a window to switch, and picks the system's language
/// on its own until told.
pub fn install() {
    apply(i18n::pick(&saved()));
}

/// Picked in Settings.
pub fn choose(index: usize) {
    let Some(&code) = codes().get(index) else {
        return;
    };
    settings::set(KEY, json!(if code == i18n::SYSTEM { "" } else { code }));
    apply(i18n::pick(&saved()));
}

fn apply(code: &str) {
    i18n::select(code);
    if let Err(e) = slint::select_bundled_translation(code) {
        eprintln!("language {code}: {e:?}");
    }
}
