//! Smart Cues on the decks: hot cues placed from the loaded track's
//! phrases (see `opendj_engine::smart_cues`), shown on the pads but not
//! saved until the DJ keeps them. Editing any of them keeps the whole set.

use super::{Browser, CueWatch};
use crate::settings;
use opendj_engine::phrases;
use opendj_engine::smart_cues::{self as smart, SLOTS};
use opendj_engine::track::{Hotcue, Track};

/// Settings keys.
pub const ON_KEY: &str = "smart_cues";
pub const BANK_KEY: &str = "smart_cues_bank";
pub const COUNT_KEY: &str = "smart_cues_count";

/// The bank (0 = A, 1 = B; B by default) and number of Smart cues, or
/// None while Smart Cues are off.
pub fn chosen() -> Option<(usize, usize)> {
    settings::flag(ON_KEY, false).then(|| {
        let bank = settings::number(BANK_KEY, 1.0).clamp(0.0, 1.0) as usize;
        let count = settings::number(COUNT_KEY, SLOTS as f64).clamp(1.0, SLOTS as f64) as usize;
        (bank, count)
    })
}

fn same(a: &Hotcue, b: &Hotcue) -> bool {
    a.number == b.number && (a.seconds - b.seconds).abs() < 1e-6 && a.end == b.end
}

/// Takes the Smart cues still on their pads out of `now` (the cues on the
/// pads), so they aren't saved; once the DJ moved or cleared one, the set
/// is kept and `now` saves every one left with its name and colour.
pub(super) fn settle(w: &mut CueWatch, now: &mut Vec<Hotcue>) {
    if w.smart.is_empty() {
        return;
    }
    if w.smart.iter().all(|s| now.iter().any(|c| same(c, s))) {
        now.retain(|c| !w.smart.iter().any(|s| same(c, s)));
    } else {
        w.smart.clear();
    }
}

impl Browser {
    /// Places the Smart cues on deck `deck`'s pads once its track `t` is
    /// settled, places them again when the settings change, and takes the
    /// unsaved ones off when Smart Cues are switched off. Called every frame.
    pub(super) fn place_smart_cues(&mut self, deck: usize, t: &Track) {
        let want = chosen();
        if self.watch[deck].smart_for == want {
            return;
        }
        let set = match want {
            Some((bank, count)) => {
                let ready = phrases::waveform_ready(t);
                let found = if ready {
                    phrases::detect(t)
                } else {
                    phrases::stored(t)
                };
                if !ready && (found.is_empty() || t.bpm <= 0.0) {
                    // Still being analysed: try again once its tempo and
                    // phrases are in.
                    return;
                }
                let own = &self.watch[deck].saved;
                smart::on_pads(&smart::phrases_set(t, &found), own, bank, count)
            }
            None => Vec::new(),
        };
        // The set shown before, where its pads still hold it.
        let old = std::mem::take(&mut self.watch[deck].smart);
        for c in &old {
            if !self.watch[deck].saved.iter().any(|s| s.number == c.number) {
                self.clear_pad(deck, c.number);
            }
        }
        for c in &set {
            self.set_pad(deck, c);
        }
        let w = &mut self.watch[deck];
        w.smart = set;
        w.smart_for = want;
    }
}
