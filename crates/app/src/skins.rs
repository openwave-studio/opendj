//! Skins (openspec/changes/add-skin-format): the skins in `<config>/Skins`,
//! folders and `.opendjskin` zips, and the one chosen for Dark and for
//! Light, saved as `skin_dark` / `skin_light` = `{"id": …, "scheme": …}`.
//!
//! The folder is read at start and again whenever the window regains focus,
//! so an edited scheme shows without a restart. A chosen skin that's gone,
//! or a scheme whose base doesn't match the appearance, leaves the built-in
//! Dark or Light.

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::SystemTime;

use opendj_skin::{Overrides, Skin};

use crate::{settings, AppWindow};

pub const DARK_KEY: &str = "skin_dark";
pub const LIGHT_KEY: &str = "skin_light";

#[derive(Default)]
struct State {
    skins: Vec<Skin>,
    problems: Vec<String>,
    /// What the folder looked like when last read: each entry's path and
    /// change time, so focus changes with nothing new cost one listing.
    stamp: Vec<(PathBuf, Option<SystemTime>)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Where skins live: `<config>/Skins`.
pub fn dir() -> Option<PathBuf> {
    settings::config_dir().map(|d| d.join("Skins"))
}

/// The newest change time under `p` (a zip, or a folder and its files one
/// and two levels down).
fn changed(p: &std::path::Path) -> Option<SystemTime> {
    let m = std::fs::metadata(p).ok()?;
    let mut t = m.modified().ok();
    if m.is_dir() {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            let mut sub = e.metadata().ok().and_then(|m| m.modified().ok());
            if e.path().is_dir() {
                for f in std::fs::read_dir(e.path()).into_iter().flatten().flatten() {
                    sub = sub.max(f.metadata().ok().and_then(|m| m.modified().ok()));
                }
            }
            t = t.max(sub);
        }
    }
    t
}

fn stamp(dir: &std::path::Path) -> Vec<(PathBuf, Option<SystemTime>)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| {
            let p = e.path();
            let t = changed(&p);
            (p, t)
        })
        .collect();
    v.sort();
    v
}

/// Reads the folder again if anything in it changed; true when it did.
fn rescan() -> bool {
    let Some(dir) = dir() else { return false };
    let now = stamp(&dir);
    STATE.with_borrow_mut(|s| {
        if now == s.stamp && !s.stamp.is_empty() {
            return false;
        }
        let (skins, problems) = opendj_skin::scan(&dir, "opendj");
        for p in problems
            .iter()
            .chain(skins.iter().flat_map(|k| k.warnings.iter()))
        {
            eprintln!("skins: {p}");
        }
        let was = !s.stamp.is_empty() || !s.skins.is_empty();
        s.skins = skins;
        s.problems = problems;
        s.stamp = now;
        was || !s.skins.is_empty()
    })
}

/// At start: reads the folder.
pub fn install() {
    rescan();
}

/// The window regained focus: reads the folder again and, if something
/// changed, sets the colours again.
pub fn focus_gained(app: &AppWindow) {
    if rescan() {
        crate::appearance::refresh_tokens(app);
    }
}

/// The chosen skin's scheme for Dark or Light, as changes over the
/// built-in table.
pub fn active(light: bool) -> Option<Overrides> {
    let v = settings::load();
    let choice = v.get(if light { LIGHT_KEY } else { DARK_KEY })?;
    let id = choice.get("id")?.as_str()?;
    let scheme = choice.get("scheme").and_then(|s| s.as_str()).unwrap_or("");
    STATE.with_borrow(|s| {
        let skin = s.skins.iter().find(|k| k.id == id)?;
        let sc = skin.scheme(scheme)?;
        (sc.light == light).then(|| sc.over.clone())
    })
}
