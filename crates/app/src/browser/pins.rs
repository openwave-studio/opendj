//! Pinned lists: the crates, playlists and folders the DJ keeps under the
//! Pinned heading, between All Tracks and Crates.
//!
//! A pinned row is no copy. The heading is a node of its own, and the
//! rows under it show the tree's own nodes a second time, so everything
//! that reads the tree still meets each list once.

use super::*;

/// The heading's name, as the tree keeps it (see `BUILT_IN_NAMES`).
pub(super) const PINNED: &str = "Pinned";

/// Whether `n` is the Pinned heading.
pub(super) fn is_heading(n: &Node) -> bool {
    n.kind == KIND_SECTION && n.depth == 0 && n.playlist.is_none() && !n.history && n.name == PINNED
}

/// Whether a node of this kind can be pinned: one of the lists or folders
/// in the library's database.
pub(super) fn pinnable(n: &Node) -> bool {
    n.playlist.is_some()
        && !n.history
        && matches!(n.kind, KIND_FOLDER | KIND_LIST | KIND_SMART | KIND_CRATE)
}

/// The rows under the Pinned heading: each pinned list's node and the
/// depth it shows at, in the order pinned, with what is inside an open
/// pinned folder under it. Pins whose list is gone are left out.
pub(super) fn rows(nodes: &[Node], pins: &[i64]) -> Vec<(usize, i32)> {
    let mut out = Vec::new();
    for &id in pins {
        let Some(i) = nodes
            .iter()
            .position(|n| n.playlist == Some(id) && pinnable(n))
        else {
            continue;
        };
        let base = nodes[i].depth;
        out.push((i, 1));
        if !nodes[i].expanded {
            continue;
        }
        let mut hidden_below: Option<i32> = None;
        for (j, n) in nodes.iter().enumerate().skip(i + 1) {
            if n.depth <= base || n.history {
                break;
            }
            if let Some(d) = hidden_below {
                if n.depth > d {
                    continue;
                }
                hidden_below = None;
            }
            out.push((j, 1 + n.depth - base));
            let parent = nodes
                .get(j + 1)
                .is_some_and(|next| next.depth > n.depth && !next.history);
            if !n.expanded && parent {
                hidden_below = Some(n.depth);
            }
        }
    }
    out
}

/// `pins` with `moved` put before `target` (after it with `after`), or
/// last when `target` is none of the pins. Lists already pinned move;
/// the others are pinned there.
pub(super) fn placed(pins: &[i64], moved: &[i64], target: Option<i64>, after: bool) -> Vec<i64> {
    if target.is_some_and(|t| moved.contains(&t)) {
        return pins.to_vec();
    }
    let mut out: Vec<i64> = pins
        .iter()
        .copied()
        .filter(|p| !moved.contains(p))
        .collect();
    let at = target
        .and_then(|t| out.iter().position(|&p| p == t))
        .map_or(out.len(), |p| p + usize::from(after));
    let mut seen = HashSet::new();
    let moved: Vec<i64> = moved.iter().copied().filter(|m| seen.insert(*m)).collect();
    out.splice(at..at, moved);
    out
}

impl Browser {
    /// Reads the pins from the library, which drops a deleted list's.
    pub(super) fn load_pins(&mut self) {
        self.pins = self
            .db
            .as_ref()
            .and_then(|db| db.pinned_lists().ok())
            .unwrap_or_default();
    }

    fn save_pins(&self) {
        if let Some(db) = &self.db {
            if let Err(e) = db.set_pinned_lists(&self.pins) {
                eprintln!("can't save the pinned lists: {e}");
            }
        }
    }

    /// The tree row node `node` shows at, where it lives rather than
    /// under Pinned. A node can be on two rows, so look rows up here (or
    /// with [`Browser::current_row`]) and never by a search of
    /// `visible_nodes`.
    pub(super) fn tree_row(&self, node: usize) -> Option<usize> {
        self.visible_nodes
            .iter()
            .enumerate()
            .find(|&(row, &n)| n == node && !self.pin_rows.contains(&row))
            .map(|(row, _)| row)
    }

    /// Whether tree rows `a` and `b` are both under Pinned or both not.
    pub(super) fn same_side(&self, a: usize, b: usize) -> bool {
        self.pin_rows.contains(&a) == self.pin_rows.contains(&b)
    }

    /// The tree row the selection shows at: under Pinned when it was
    /// picked there, otherwise where the list lives.
    pub(super) fn current_row(&self) -> Option<usize> {
        let mut first = None;
        for (row, &n) in self.visible_nodes.iter().enumerate() {
            if n != self.current_node {
                continue;
            }
            if self.pin_rows.contains(&row) == self.via_pin {
                return Some(row);
            }
            first.get_or_insert(row);
        }
        first
    }

    /// Whether tree row `row` is one of the pinned lists themselves (not
    /// the heading, nor a list inside a pinned folder).
    pub(super) fn pin_at(&self, row: usize) -> Option<i64> {
        (self.pin_rows.contains(&row) && self.row_depths.get(row) == Some(&1))
            .then(|| self.playlist_at(row))
            .flatten()
    }

    /// Where lists dragged onto tree row `row` would go among the pins:
    /// last on the heading, before or after one of the pinned lists.
    /// A drop on a pinned list never moves a list into a folder, so
    /// putting pins in order can't refile one by a slip. None for the
    /// rows inside a pinned folder, where a drop is an ordinary move.
    pub(super) fn pin_drop(&self, row: usize, zone: DropZone) -> Option<(Option<i64>, bool)> {
        let n = self.nodes.get(*self.visible_nodes.get(row)?)?;
        if is_heading(n) {
            return Some((None, false));
        }
        let id = self.pin_at(row)?;
        Some((Some(id), !matches!(zone, DropZone::Before)))
    }

    /// Whether lists `ids` can be pinned or moved among the pins.
    pub(super) fn accepts_pins(&self, ids: &[i64]) -> bool {
        !ids.is_empty()
            && ids.iter().all(|id| {
                self.nodes
                    .iter()
                    .any(|n| n.playlist == Some(*id) && pinnable(n))
            })
    }

    /// Pins `ids` before or after pinned list `target` (last without one),
    /// moving those already pinned.
    pub(super) fn pin_lists(&mut self, ids: &[i64], target: Option<i64>, after: bool) {
        if !self.accepts_pins(ids) {
            return;
        }
        self.pins = placed(&self.pins, ids, target, after);
        self.save_pins();
        crate::settings::set_pinned_closed(false);
        self.reload_tree(None);
    }

    /// Pins the list at tree row `row` (every picked list, when it is one
    /// of several picked), or unpins it (and them) when it is pinned.
    pub(super) fn toggle_pin_at(&mut self, row: usize) {
        let Some(id) = self.playlist_at(row) else {
            return;
        };
        let mut ids = self.lists_at(row);
        if ids.is_empty() {
            // An imported list: not one that moves, but it pins.
            ids.push(id);
        }
        if self.pins.contains(&id) {
            self.pins.retain(|p| !ids.contains(p));
            self.save_pins();
            // The selection stays on the list, where it lives.
            self.via_pin = false;
            self.reload_tree(None);
            return;
        }
        self.pin_lists(&ids, None, false);
    }

    /// Selects the list at tree row `row` where it lives in the tree, with
    /// the folders above it open.
    pub(super) fn show_in_tree(&mut self, row: usize) {
        let Some(&n) = self.visible_nodes.get(row) else {
            return;
        };
        self.via_pin = false;
        self.current_node = n;
        let mut depth = self.nodes[n].depth;
        for i in (0..n).rev() {
            if self.nodes[i].depth < depth {
                self.nodes[i].expanded = true;
                depth = self.nodes[i].depth;
            }
        }
        self.save_open_folders();
        self.after_jump();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(id: i64, name: &str, depth: i32, kind: i32) -> Node {
        let mut n = Node::new(
            name,
            depth,
            kind,
            if kind == KIND_FOLDER {
                Contents::Folder
            } else {
                Contents::Playlist(id)
            },
        );
        n.playlist = Some(id);
        n.expanded = false;
        n
    }

    /// Crates: Balearic. Playlists: Gigs (folder) > Friday, Late (folder) >
    /// Closing; Sunset.
    fn tree() -> Vec<Node> {
        vec![
            Node::new("All Tracks", 0, 0, Contents::All),
            Node::new("Crates", 0, KIND_SECTION, Contents::Folder),
            list(1, "Balearic", 1, KIND_CRATE),
            Node::new("Playlists", 0, KIND_SECTION, Contents::Folder),
            list(2, "Gigs", 1, KIND_FOLDER),
            list(3, "Friday", 2, KIND_LIST),
            list(4, "Late", 2, KIND_FOLDER),
            list(5, "Closing", 3, KIND_LIST),
            list(6, "Sunset", 1, KIND_LIST),
        ]
    }

    #[test]
    fn pinned_rows_come_in_pin_order_at_one_level() {
        let nodes = tree();
        assert_eq!(rows(&nodes, &[6, 1]), vec![(8, 1), (2, 1)]);
    }

    #[test]
    fn a_closed_pinned_folder_is_one_row() {
        let nodes = tree();
        assert_eq!(rows(&nodes, &[2, 6]), vec![(4, 1), (8, 1)]);
    }

    #[test]
    fn an_open_pinned_folder_shows_what_is_in_it_in_place() {
        let mut nodes = tree();
        nodes[4].expanded = true;
        // Late stays closed, so Closing stays hidden.
        assert_eq!(rows(&nodes, &[2, 6]), vec![(4, 1), (5, 2), (6, 2), (8, 1)]);
        nodes[6].expanded = true;
        assert_eq!(
            rows(&nodes, &[2, 6]),
            vec![(4, 1), (5, 2), (6, 2), (7, 3), (8, 1)]
        );
    }

    #[test]
    fn a_pinned_folder_deep_in_the_tree_shows_at_the_first_level() {
        let mut nodes = tree();
        nodes[6].expanded = true;
        assert_eq!(rows(&nodes, &[4]), vec![(6, 1), (7, 2)]);
    }

    #[test]
    fn pins_of_deleted_lists_and_headings_are_left_out() {
        let nodes = tree();
        assert_eq!(rows(&nodes, &[99, 1]), vec![(2, 1)]);
        assert!(!pinnable(&nodes[1]));
        assert!(!pinnable(&nodes[0]));
    }

    #[test]
    fn new_pins_go_last_and_keep_their_order() {
        assert_eq!(placed(&[1, 2], &[5, 4, 5], None, false), vec![1, 2, 5, 4]);
    }

    #[test]
    fn a_pin_moves_before_or_after_another() {
        assert_eq!(placed(&[1, 2, 3], &[3], Some(1), false), vec![3, 1, 2]);
        assert_eq!(placed(&[1, 2, 3], &[1], Some(2), true), vec![2, 1, 3]);
        // A list not pinned yet lands where it is dropped.
        assert_eq!(placed(&[1, 2, 3], &[9], Some(2), false), vec![1, 9, 2, 3]);
        // Dropped on itself: nothing moves.
        assert_eq!(placed(&[1, 2, 3], &[2], Some(2), true), vec![1, 2, 3]);
    }

    #[test]
    fn the_heading_is_told_from_a_folder_of_the_same_name() {
        let heading = Node::new(PINNED, 0, KIND_SECTION, Contents::Folder);
        assert!(is_heading(&heading));
        assert!(!is_heading(&list(7, PINNED, 1, KIND_FOLDER)));
    }
}
