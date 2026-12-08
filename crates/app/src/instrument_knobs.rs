//! Which parameter each of the instrument's knobs turns. A right click on a
//! knob (`ParamKnob` in `ui/deck_instrument.slint`) searches all of the plugin's
//! parameters and puts the one picked there; the plugin restarts with its
//! sound to take it, and keeps the pick (beside its kept sound, and in a
//! preset saved from it).

use std::rc::Rc;

use opendj_engine::AudioEngine;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{AppWindow, InstrumentsUi, KnobLabel, ParamMatch, ParamRow};

/// The most parameters a search lists.
const SHOWN: usize = 300;

/// `all`'s parameters whose name holds every word of `text`, ignoring
/// case, in the plugin's order.
fn matches(all: &[(u32, String)], text: &str) -> Vec<(u32, String)> {
    every_match(all, text).take(SHOWN).cloned().collect()
}

fn every_match<'a>(
    all: &'a [(u32, String)],
    text: &str,
) -> impl Iterator<Item = &'a (u32, String)> {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    all.iter().filter(move |(_, name)| {
        let name = name.to_lowercase();
        words.iter().all(|w| name.contains(w.as_str()))
    })
}

/// The plugin panel's full list: every parameter matching `text`, each
/// with the first knob (from 0) whose id is its own, -1 for none.
fn rows(all: &[(u32, String)], knob_ids: &[u32], text: &str) -> Vec<(u32, String, i32)> {
    every_match(all, text)
        .map(|(id, name)| {
            let knob = knob_ids
                .iter()
                .position(|k| k == id)
                .map_or(-1, |k| k as i32);
            (*id, name.clone(), knob)
        })
        .collect()
}

/// Lists instrument `inst`'s parameters matching `text` in the plugin
/// panel.
fn list(app: &AppWindow, engine: &AudioEngine, inst: usize, text: &str) {
    let all = engine.instrument_all_parameters(inst);
    let found: Vec<ParamRow> = rows(&all, &engine.instrument_knob_ids(inst), text)
        .into_iter()
        .map(|(id, name, knob)| ParamRow {
            id: id as i32,
            name: SharedString::from(name),
            knob,
        })
        .collect();
    let ui = app.global::<InstrumentsUi>();
    ui.set_all_params_total(all.len() as i32);
    ui.set_all_params(ModelRc::new(VecModel::from(found)));
}

pub fn install(app: &AppWindow, engine: Rc<AudioEngine>) {
    let ui = app.global::<InstrumentsUi>();
    ui.on_knob_label(|name, width, size, lines| {
        let l = crate::knob_label::layout(&name, width, size, lines.max(1) as usize);
        KnobLabel {
            text: l.text.into(),
            size: l.size,
            cut: l.cut,
        }
    });
    let weak = app.as_weak();
    let e = engine.clone();
    ui.on_search_params(move |inst, text| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let inst = inst.max(0) as usize;
        let found: Vec<ParamMatch> = matches(&e.instrument_all_parameters(inst), &text)
            .into_iter()
            .map(|(id, name)| ParamMatch {
                id: id as i32,
                name: SharedString::from(name),
            })
            .collect();
        app.global::<InstrumentsUi>()
            .set_param_matches(ModelRc::new(VecModel::from(found)));
    });
    let weak = app.as_weak();
    let e = engine.clone();
    ui.on_list_params(move |inst, text| {
        if let Some(app) = weak.upgrade() {
            list(&app, &e, inst.max(0) as usize, &text);
        }
    });
    ui.on_pick_knob(move |inst, knob, id| {
        let id = u32::try_from(id).ok();
        if let Err(e) = engine.pick_instrument_knob(inst.max(0) as usize, knob.max(0) as usize, id)
        {
            eprintln!("instrument knob {}: {e}", knob + 1);
        }
    });
}

/// Shows which of instrument `n`'s knobs were picked and what each turns,
/// when they changed.
pub fn show(
    app: &AppWindow,
    engine: &AudioEngine,
    n: usize,
    last: &mut (Vec<(usize, u32)>, Vec<u32>),
) {
    let now = (engine.instrument_picks(n), engine.instrument_knob_ids(n));
    if now == *last {
        return;
    }
    let mut picked = vec![false; now.1.len()];
    for &(knob, _) in &now.0 {
        if let Some(p) = picked.get_mut(knob) {
            *p = true;
        }
    }
    let ids: Vec<i32> = now.1.iter().map(|&id| id as i32).collect();
    crate::instrument_slots::update(app, n, |v| {
        v.knob_picked = ModelRc::new(VecModel::from(picked));
        v.knob_ids = ModelRc::new(VecModel::from(ids));
    });
    *last = now;
    // The plugin panel's list shows which knob turns each parameter.
    let ui = app.global::<InstrumentsUi>();
    if ui.get_panel_shown() && ui.get_panel_slot().max(0) as usize == n {
        list(app, engine, n, &ui.get_all_params_text());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_matches_every_word_in_any_case() {
        let all = vec![
            (1, "Filter Cutoff".to_string()),
            (2, "Filter Resonance".to_string()),
            (3, "Env Attack".to_string()),
        ];
        let ids = |text| {
            matches(&all, text)
                .iter()
                .map(|(id, _)| *id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(""), [1, 2, 3]);
        assert_eq!(ids("filter"), [1, 2]);
        assert_eq!(ids("res FIL"), [2]);
        assert!(ids("lfo").is_empty());
    }

    #[test]
    fn a_row_shows_the_first_knob_that_turns_it() {
        let all = vec![
            (1, "Filter Cutoff".to_string()),
            (2, "Filter Resonance".to_string()),
            (3, "Env Attack".to_string()),
        ];
        let knobs = rows(&all, &[3, 1, 1], "");
        assert_eq!(
            knobs.iter().map(|r| (r.0, r.2)).collect::<Vec<_>>(),
            [(1, 1), (2, -1), (3, 0)]
        );
        assert_eq!(rows(&all, &[], "res").len(), 1);
    }
}
