//! Pinned lists: the lists and folders the DJ keeps under the tree's
//! Pinned heading, in the order given. A pin goes with its list when the
//! list is deleted.

use crate::{Error, Library};
use rusqlite::{params, Connection};
use std::collections::HashMap;

impl Library {
    /// The pinned lists' ids, in order.
    pub fn pinned_lists(&self) -> Result<Vec<i64>, Error> {
        let mut q = self
            .db
            .prepare("SELECT playlist_id FROM pinned_lists ORDER BY position, playlist_id")?;
        let ids = q.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        Ok(ids)
    }

    /// Pins exactly `ids`, in that order. Ids of no list are left out.
    pub fn set_pinned_lists(&self, ids: &[i64]) -> Result<(), Error> {
        let tx = self.db.unchecked_transaction()?;
        tx.execute("DELETE FROM pinned_lists", [])?;
        for (position, id) in ids.iter().enumerate() {
            tx.execute(
                "INSERT OR IGNORE INTO pinned_lists (playlist_id, position)
                 SELECT id, ?2 FROM playlists WHERE id = ?1",
                params![id, position as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

/// Each list of import `source` by the names from the import's top folder
/// down to it.
fn paths(db: &Connection, source: &str) -> Result<HashMap<i64, Vec<String>>, Error> {
    let mut q = db.prepare("SELECT id, parent, name FROM playlists WHERE source = ?1")?;
    let rows: Vec<(i64, Option<i64>, String)> = q
        .query_map([source], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let by_id: HashMap<i64, (Option<i64>, &str)> = rows
        .iter()
        .map(|(id, parent, name)| (*id, (*parent, name.as_str())))
        .collect();
    let mut out = HashMap::new();
    for (id, _, _) in &rows {
        let mut path = Vec::new();
        let mut at = Some(*id);
        // A list is never its own ancestor; the bound is for a broken file.
        while let Some((parent, name)) = at.and_then(|a| by_id.get(&a)) {
            path.push(name.to_string());
            at = *parent;
            if path.len() > rows.len() {
                break;
            }
        }
        path.reverse();
        out.insert(*id, path);
    }
    Ok(out)
}

/// The pinned lists of import `source`: where each sits in the import and
/// its place among the pins.
pub(crate) fn of_source(db: &Connection, source: &str) -> Result<Vec<(Vec<String>, i64)>, Error> {
    let paths = paths(db, source)?;
    let mut q = db.prepare(
        "SELECT p.playlist_id, p.position FROM pinned_lists p
         JOIN playlists l ON l.id = p.playlist_id WHERE l.source = ?1",
    )?;
    let pins: Vec<(i64, i64)> = q
        .query_map([source], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(pins
        .into_iter()
        .filter_map(|(id, position)| Some((paths.get(&id)?.clone(), position)))
        .collect())
}

/// Pins again the lists of import `source` that sit where `pinned` ones
/// did, at their old places among the pins. A list the other app no
/// longer has stays unpinned.
pub(crate) fn restore(
    db: &Connection,
    source: &str,
    pinned: &[(Vec<String>, i64)],
) -> Result<(), Error> {
    if pinned.is_empty() {
        return Ok(());
    }
    let paths = paths(db, source)?;
    for (path, position) in pinned {
        // Two lists of one name in one folder: the first made.
        let found = paths
            .iter()
            .filter(|(_, p)| *p == path)
            .map(|(id, _)| *id)
            .min();
        if let Some(id) = found {
            db.execute(
                "INSERT OR IGNORE INTO pinned_lists (playlist_id, position) VALUES (?1, ?2)",
                params![id, position],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> Library {
        Library::in_memory().unwrap()
    }

    #[test]
    fn pins_keep_their_order_and_skip_lists_that_are_not_there() {
        let lib = library();
        let a = lib.create_top_playlist("A").unwrap();
        let b = lib.create_top_playlist("B").unwrap();
        lib.set_pinned_lists(&[b, 999, a]).unwrap();
        assert_eq!(lib.pinned_lists().unwrap(), vec![b, a]);
        lib.set_pinned_lists(&[a]).unwrap();
        assert_eq!(lib.pinned_lists().unwrap(), vec![a]);
    }

    #[test]
    fn a_deleted_list_takes_its_pin_along() {
        let lib = library();
        let a = lib.create_top_playlist("A").unwrap();
        let b = lib.create_top_playlist("B").unwrap();
        lib.set_pinned_lists(&[a, b]).unwrap();
        lib.delete_playlist(a).unwrap();
        assert_eq!(lib.pinned_lists().unwrap(), vec![b]);
        // A list made under the freed id is not pinned.
        lib.create_top_playlist("C").unwrap();
        assert_eq!(lib.pinned_lists().unwrap(), vec![b]);
    }

    /// An import's lists as `import_lists` leaves them: a top folder with
    /// a folder and lists in it, all carrying the import's source.
    fn import(lib: &Library, names: &[&str]) -> Vec<i64> {
        lib.db
            .execute("DELETE FROM playlists WHERE source = 'app'", [])
            .unwrap();
        let make = |parent: Option<i64>, name: &str, kind: i64| {
            lib.db
                .execute(
                    "INSERT INTO playlists (parent, name, kind, source) VALUES (?1, ?2, ?3, 'app')",
                    params![parent, name, kind],
                )
                .unwrap();
            lib.db.last_insert_rowid()
        };
        let top = make(None, "App", 1);
        let gigs = make(Some(top), "Gigs", 1);
        names.iter().map(|n| make(Some(gigs), n, 0)).collect()
    }

    #[test]
    fn an_imported_list_stays_pinned_when_its_import_is_made_again() {
        let lib = library();
        let own = lib.create_top_playlist("Mine").unwrap();
        let first = import(&lib, &["Friday", "Saturday"]);
        lib.set_pinned_lists(&[first[1], own]).unwrap();
        let pinned = of_source(&lib.db, "app").unwrap();
        // The other app gained a list ahead of the pinned one, so the ids
        // shift, and lost none.
        let again = import(&lib, &["Thursday", "Friday", "Saturday"]);
        assert_eq!(lib.pinned_lists().unwrap(), vec![own]);
        restore(&lib.db, "app", &pinned).unwrap();
        assert_eq!(lib.pinned_lists().unwrap(), vec![again[2], own]);
    }

    #[test]
    fn a_pinned_list_gone_from_the_other_app_is_unpinned() {
        let lib = library();
        let first = import(&lib, &["Friday"]);
        lib.set_pinned_lists(&first).unwrap();
        let pinned = of_source(&lib.db, "app").unwrap();
        import(&lib, &["Saturday"]);
        restore(&lib.db, "app", &pinned).unwrap();
        assert!(lib.pinned_lists().unwrap().is_empty());
    }
}
