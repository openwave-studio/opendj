//! The window's bands: the rows main.slint stacks top to bottom (top bar,
//! waveforms, decks, FX bar, tools, library) and their order, in the
//! `Layout` global. Every built-in layout uses the starting order.
//!
//! A skin layout (layouts.rs) sets its own order. Without one,
//! `OPENDJ_BANDS` (a comma-separated band list, such as
//! `top-bar,fx-bar,waveforms,decks,tools,library`) sets it for testing.
//! Bands left out keep their places after the ones named.

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{AppWindow, Layout, LayoutStyle};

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

/// Puts the bands in `names`' order; names openDJ doesn't draw as a band
/// yet (`sampler`, `mic`) are skipped.
pub fn set(app: &AppWindow, names: &[&str]) {
    app.global::<Layout>()
        .set_order(ModelRc::new(VecModel::from(order(names))));
}

/// The built-in order, or the one in `OPENDJ_BANDS` if set.
pub fn set_default(app: &AppWindow) {
    let list = std::env::var("OPENDJ_BANDS").unwrap_or_default();
    let names: Vec<&str> = list.split(',').map(str::trim).collect();
    set(app, &names);
}

/// The deck parts' styles from a skin layout's `[deck]`; `None` (a
/// built-in layout) and anything it leaves out keep the built-in styles.
pub fn set_style(
    app: &AppWindow,
    deck: Option<&opendj_skin::DeckStyle>,
    mixer_knobs: Option<&[String]>,
) {
    let ui = app.global::<LayoutStyle>();
    let d = deck.cloned().unwrap_or_default();
    ui.set_pads(i32::from(d.pads.as_deref() == Some("bars")));
    ui.set_pad_times(d.pad_times.unwrap_or(true));
    ui.set_transport(i32::from(d.transport.as_deref() == Some("rings")));
    ui.set_tempo(match d.tempo.as_deref() {
        Some("beside-jog") => 1,
        Some("hidden") => 2,
        _ => 0,
    });
    ui.set_jog_bpm(d.jog_bpm.unwrap_or(true));
    let header: Vec<i32> = d
        .header
        .iter()
        .flatten()
        .filter_map(|h| {
            ["key-sync", "beat-sync", "master"]
                .iter()
                .position(|n| n == h)
        })
        .map(|i| i as i32)
        .collect();
    ui.set_header(ModelRc::new(VecModel::from(header)));
    let (gain, places) = mixer_places(mixer_knobs);
    ui.set_mixer_gain(gain);
    ui.set_mixer_knobs(ModelRc::new(VecModel::from(places)));
}

/// A layout's `[mixer] knobs` as whether the gain (trim) knobs show and
/// the side knobs' places (0 high, 1 mid, 2 low, 3 filter) top to bottom;
/// `None` is the built-in mixer.
pub fn mixer_places(knobs: Option<&[String]>) -> (bool, Vec<i32>) {
    let Some(knobs) = knobs else {
        return (true, vec![0, 1, 2, 3]);
    };
    let places = knobs
        .iter()
        .filter_map(|k| ["high", "mid", "low", "filter"].iter().position(|n| n == k))
        .map(|p| p as i32)
        .collect();
    (knobs.iter().any(|k| k == "trim"), places)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_rows() {
        assert_eq!(mixer_places(None), (true, vec![0, 1, 2, 3]));
        let k: Vec<String> = ["filter", "low", "high"].map(String::from).to_vec();
        assert_eq!(mixer_places(Some(&k)), (false, vec![3, 2, 0]));
    }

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
