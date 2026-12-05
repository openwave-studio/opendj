//! The side panel's rows and linked tracks.

use super::*;

impl Browser {
    pub(super) fn refresh_side(&mut self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let tab = self.side_tab();
        if tab == LINKED_TAB {
            self.refresh_linked(&app);
            return;
        }
        if tab == info::INFO_TAB {
            return;
        }
        let ids = &self.side[tab];
        let row = |id: usize, suggested: bool| {
            let t = &self.library[id];
            let cover = self.art.get(t);
            let picks = if tab == 0 && !suggested {
                self.mix_into(id)
            } else {
                (None, None)
            };
            let pick = |p: Option<usize>| p.map_or(0, |p| p as i32 + 1);
            SideRow {
                heading: SharedString::new(),
                title: t.title.clone().into(),
                artist: t.artist.clone().into(),
                bpm: if t.bpm > 0.0 {
                    format!("{:.1}", t.bpm).into()
                } else {
                    SharedString::new()
                },
                key: show_key(&t.key, self.camelot).into(),
                key_match: self.mixes_with_deck(&t.key),
                key_shift: self.key_shift_to_deck(&t.key),
                length: short_time(t.duration),
                has_cover: cover.is_some(),
                cover: cover.unwrap_or_default(),
                suggested,
                mix: up_next::label(picks).into(),
                mix_length: pick(picks.0),
                mix_style: pick(picks.1),
            }
        };
        let mut rows: Vec<SideRow> = ids.iter().map(|&id| row(id, false)).collect();
        if tab == 0 && self.keeps_going() && !self.keep_going.picks.is_empty() {
            rows.push(SideRow {
                heading: self.keep_going_heading().into(),
                suggested: true,
                ..Default::default()
            });
            rows.extend(self.keep_going.picks.iter().map(|&id| row(id, true)));
        }
        let total: f64 = ids.iter().map(|&id| self.library[id].duration).sum();
        app.set_side_total(
            format!(
                "{} · {} song{}",
                // Past an hour, as hours and minutes: easier to read.
                if total >= 3600.0 {
                    total_time(total)
                } else {
                    short_time(total).to_string()
                },
                ids.len(),
                if ids.len() == 1 { "" } else { "s" }
            )
            .into(),
        );
        app.set_side_rows(ModelRc::new(VecModel::from(rows)));
    }

    /// The side panel's rows as library indices, `None` for a heading.
    pub(super) fn side_ids(&self) -> Vec<Option<usize>> {
        self.side_ids_of(self.side_tab())
    }

    /// The tracks of a side panel tab, `None` for the Linked tab's headings.
    pub(super) fn side_ids_of(&self, tab: usize) -> Vec<Option<usize>> {
        match tab {
            LINKED_TAB => self.linked.clone(),
            tab => self
                .side
                .get(tab)
                .map(|l| l.iter().map(|&i| Some(i)).collect())
                .unwrap_or_default(),
        }
    }

    pub(super) fn side_id(&self, row: usize) -> Option<usize> {
        self.side_ids().get(row).copied().flatten()
    }

    /// Fills the Linked tab for the selected track: tracks linked to it,
    /// then those played right before or after it in the history.
    pub(super) fn refresh_linked(&mut self, app: &AppWindow) {
        self.linked.clear();
        let subject = self.linked_to.map(|i| &self.library[i]);
        let (mut linked, mut history) = (Vec::new(), Vec::new());
        if let (Some(t), Some(db)) = (subject, &self.db) {
            let index = |ids: Vec<usize>| -> Vec<usize> {
                ids.into_iter()
                    .filter_map(|id| self.index_of.get(&id).copied())
                    .collect()
            };
            linked = index(db.linked(t.id).unwrap_or_default());
            history = index(db.played_with(t.id).unwrap_or_default());
            history.retain(|i| !linked.contains(i));
        }
        let mut rows = Vec::new();
        for (heading, ids) in [("Linked", &linked), ("Played with", &history)] {
            if ids.is_empty() {
                continue;
            }
            self.linked.push(None);
            rows.push(SideRow {
                heading: heading.into(),
                ..Default::default()
            });
            for &i in ids {
                self.linked.push(Some(i));
                let t = &self.library[i];
                let cover = self.art.get(t);
                rows.push(SideRow {
                    heading: SharedString::new(),
                    title: t.title.clone().into(),
                    artist: t.artist.clone().into(),
                    bpm: if t.bpm > 0.0 {
                        format!("{:.1}", t.bpm).into()
                    } else {
                        SharedString::new()
                    },
                    key: show_key(&t.key, self.camelot).into(),
                    key_match: self.mixes_with_deck(&t.key),
                    key_shift: self.key_shift_to_deck(&t.key),
                    length: short_time(t.duration),
                    has_cover: cover.is_some(),
                    cover: cover.unwrap_or_default(),
                    suggested: false,
                    ..Default::default()
                });
            }
        }
        self.link_rows = if linked.is_empty() {
            0
        } else {
            linked.len() + 1
        };
        app.set_side_total(match subject {
            Some(t) if t.artist.is_empty() => t.title.clone().into(),
            Some(t) => format!("{} - {}", t.artist, t.title).into(),
            None => SharedString::new(),
        });
        app.set_side_rows(ModelRc::new(VecModel::from(rows)));
    }

    /// Links a track dropped on the Linked tab to the selected one.
    pub(super) fn link(&mut self, index: usize) {
        if let Some(subject) = self.linked_to {
            self.adopt(&[subject, index]);
        }
        let (Some(subject), Some(db)) = (self.linked_to, &self.db) else {
            return;
        };
        let _ = db.link(self.library[subject].id, self.library[index].id);
        // Picking the dragged track up selected it; go back to the one the
        // tab is showing.
        if let (Some(app), Some(row)) = (
            self.app.upgrade(),
            self.rows.iter().position(|r| *r == Some(subject)),
        ) {
            app.set_current_track(row as i32);
        }
        self.refresh_side();
    }

    /// Unlinks a row of the Linked tab; history rows stay, as they are
    /// what was played.
    pub(super) fn unlink_row(&mut self, row: usize) {
        let is_link = row < self.link_rows;
        let (Some(subject), Some(Some(other)), Some(db)) =
            (self.linked_to, self.linked.get(row).copied(), &self.db)
        else {
            return;
        };
        if is_link {
            let _ = db.unlink(self.library[subject].id, self.library[other].id);
            self.refresh_side();
        }
    }
}
