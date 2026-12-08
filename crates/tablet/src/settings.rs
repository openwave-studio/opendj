//! The few settings the shared Automix keeps (the desktop's are in its
//! settings file): its mix length, style and Repeat, in
//! `tablet-automix.json` in the app's config folder.

use std::path::PathBuf;

use serde_json::{json, Value};

fn file() -> Option<PathBuf> {
    opendj_engine::paths::config_base().map(|d| d.join("tablet-automix.json"))
}

fn load() -> Value {
    file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

fn save(change: impl FnOnce(&mut Value)) {
    let Some(file) = file() else {
        return;
    };
    let mut v = load();
    change(&mut v);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&file, v.to_string()) {
        eprintln!("can't save the Automix settings: {e}");
    }
}

/// The mix length, an index into Automix's lengths: Phrases at first.
pub fn automix_length() -> usize {
    load()["length"]
        .as_u64()
        .map_or(crate::automix::PHRASES, |i| i as usize)
}

pub fn set_automix_length(i: usize) {
    save(|v| v["length"] = json!(i));
}

/// The mix style, an index into Automix's styles: Smooth at first.
pub fn automix_style() -> usize {
    load()["style"].as_u64().unwrap_or(0) as usize
}

pub fn set_automix_style(i: usize) {
    save(|v| v["style"] = json!(i));
}

pub fn automix_repeat() -> bool {
    load()["repeat"].as_bool().unwrap_or(false)
}

pub fn set_automix_repeat(on: bool) {
    save(|v| v["repeat"] = json!(on));
}
