//! The window's bands: the rows main.slint stacks top to bottom (top bar,
//! waveforms, decks, FX bar, tools, library) and their order, in the
//! `Layout` global. Every built-in layout uses the starting order; skin
//! layouts (the skin-layouts spec) will set their own.
//!
//! Until layout files land, `OPENDJ_BANDS` (a comma-separated band list,
//! such as `top-bar,fx-bar,waveforms,decks,tools,library`) sets the order
//! for testing. Bands it leaves out keep their places after the ones named.

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{AppWindow, Layout};

/// The band names, in the starting order: index = the kind main.slint
/// knows the band by.
pub const BANDS: [&str; 6] = [
    "top-bar",
    "waveforms",
    "decks",
    "fx-bar",
    "tools",
    "library",
];

/// Each kind's position, top first, for `names` in order: unknown and
/// repeated names are skipped, and kinds not named follow in their
/// starting order.
pub fn order(names: &[&str]) -> Vec<i32> {
    let mut placed: Vec<usize> = Vec::new();
    for n in names {
        if let Some(k) = BANDS.iter().position(|b| b == n) {
            if !placed.contains(&k) {
                placed.push(k);
            }
        }
    }
    for k in 0..BANDS.len() {
        if !placed.contains(&k) {
            placed.push(k);
        }
    }
    let mut pos = vec![0; BANDS.len()];
    for (i, k) in placed.into_iter().enumerate() {
        pos[k] = i as i32;
    }
    pos
}

/// Puts the bands in `names`' order.
pub fn set(app: &AppWindow, names: &[&str]) {
    app.global::<Layout>()
        .set_order(ModelRc::new(VecModel::from(order(names))));
}

/// At start: the order from `OPENDJ_BANDS`, if set.
pub fn install(app: &AppWindow) {
    if let Ok(list) = std::env::var("OPENDJ_BANDS") {
        let names: Vec<&str> = list.split(',').map(str::trim).collect();
        set(app, &names);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_order() {
        assert_eq!(order(&[]), vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(order(&BANDS), vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn fx_bar_on_top_and_unknowns_skipped() {
        // FX bar first, then the waveforms; the rest follow in order.
        let o = order(&["fx-bar", "sampler", "waveforms", "fx-bar"]);
        assert_eq!(o, vec![2, 1, 3, 0, 4, 5]);
    }
}
