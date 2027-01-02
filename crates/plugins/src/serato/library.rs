//! Serato DJ 4 and 5's library, `master.sqlite` (schema 203 in Serato DJ
//! Lite 5.1), read from a copy so a running Serato is never disturbed.
//!
//! - `location`: one row per drive (its `path` is empty; the boot drive is
//!   `root.sqlite` beside `master.sqlite`, each music drive has its own
//!   `<drive>/_Serato_/Library/location.sqlite`).
//! - `asset`: one row per track, sample, plugin or streamed track. `type`
//!   (`audio`, `video`, `plugin`, ...), `format` (`mp3`, ..., `streaming`),
//!   `portable_id`: the file's path from its drive's root without the
//!   leading `/` ("Users/dj/Music/a.mp3"), or `streaming://spotify/<id>`.
//!   Tags as Serato shows them (`name` is the title), `bpm`, `key` ("Am"),
//!   `length_ms`, `rating` (0 to 1), `color` (stored as in the tags'
//!   `COLOR`; `FFFFFF` for none), `time_added`, `dj_play_count`,
//!   `is_beatgrid_locked`.
//! - `space`: sections of Serato's browser: "Serato Library" holds the
//!   DJ's own tracks and crates; others are iTunes, each streaming service,
//!   Serato's samples and plugins. `space_asset` says which assets are in
//!   which.
//! - `container`: crates, nested by `parent_id`, ordered by `list_order`,
//!   in a space; each space has a root (`type` 0). Crates are `type` 1.
//!   A smart crate has a `smart_crate_rules` row (JSON rules).
//! - `location_container` and `container_asset`: a crate's tracks, by
//!   `list_order`.
//! - `history_session` (`start_time`, `name`) and `history_entry`: each
//!   play, with the track's own copy of its tags, `portable_id`,
//!   `start_time` and `played`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use opendj_engine::import::{ImportedEntry, ImportedList, ImportedListKind, StreamedTrack};
use opendj_engine::{LibraryInfo, Source, Track};
use rusqlite::{Connection, OpenFlags, Row};

use super::colours;
use super::paths::{drive_roots, join_relative};
use crate::ImportedLibrary;

pub const CRATES: &str = "crates";
pub const SMART: &str = "smart";
pub const HISTORY: &str = "history";

/// The space that holds the DJ's own tracks and crates.
const LIBRARY_SPACE: &str = "Serato Library";

/// Serato's library where Serato keeps it (or `OPENDJ_SERATO_LIBRARY`).
pub fn default_database() -> Option<PathBuf> {
    let override_env = std::env::var_os("OPENDJ_SERATO_LIBRARY")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let local = cfg!(windows)
        .then(|| {
            std::env::var_os("LOCALAPPDATA")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
        .flatten();
    let home = opendj_engine::paths::home_dir();
    default_database_from(
        override_env.as_deref(),
        local.as_deref(),
        home.as_deref(),
        cfg!(windows),
    )
}

fn default_database_from(
    override_env: Option<&Path>,
    local_app_data: Option<&Path>,
    home: Option<&Path>,
    windows: bool,
) -> Option<PathBuf> {
    if let Some(p) = override_env {
        return Some(p.to_path_buf());
    }
    let mut bases = Vec::new();
    if windows {
        if let Some(local) = local_app_data {
            bases.push(local.to_path_buf());
        }
        if let Some(home) = home {
            bases.push(home.join("AppData").join("Local"));
        }
    } else if let Some(home) = home {
        bases.push(home.join("Library").join("Application Support"));
    }
    bases
        .into_iter()
        .map(|base| base.join("Serato").join("Library").join("master.sqlite"))
        .find(|p| p.is_file())
}

/// A copy of the library in a folder of its own, removed when dropped.
struct Copy {
    dir: PathBuf,
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A copy of the library, open. `db` comes first so it is closed before
/// `_copy` removes the folder: Windows can't delete an open file.
struct OpenedDb {
    db: Connection,
    _copy: Copy,
}

/// Whether `db` has every table and column [`Library::load`] reads, so the
/// preview and the lists fail where the import would. Reads no rows.
fn check_layout(db: &Connection) -> rusqlite::Result<()> {
    for sql in [
        SPACE_SQL,
        &tracks_sql(),
        CRATES_SQL,
        CRATE_ITEMS_SQL,
        SESSIONS_SQL,
        &plays_sql(),
    ] {
        db.prepare(sql)?;
    }
    Ok(())
}

fn open_copy(path: &Path) -> Result<OpenedDb, String> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "opendj-serato-{}-{}",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let copy = Copy { dir };
    let to = copy.dir.join("master.sqlite");
    let side = |p: &Path, s: &str| {
        let mut o = p.as_os_str().to_owned();
        o.push(s);
        PathBuf::from(o)
    };
    std::fs::copy(path, &to).map_err(|e| format!("can't read Serato's library: {e}"))?;
    for s in ["-wal", "-shm"] {
        if side(path, s).is_file() {
            let _ = std::fs::copy(side(path, s), side(&to, s));
        }
    }
    let db = Connection::open_with_flags(&to, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(err)?;
    let opened = OpenedDb { db, _copy: copy };
    check_layout(&opened.db).map_err(err)?;
    Ok(opened)
}

fn err(e: rusqlite::Error) -> String {
    format!("can't read Serato's library: {e}")
}

/// One track as Serato keeps it, in `asset` or `history_entry`.
#[derive(Clone, Debug, Default)]
pub(super) struct Asset {
    pub(super) portable_id: String,
    pub(super) artist: String,
    pub(super) title: String,
    pub(super) album: String,
    pub(super) genre: String,
    pub(super) key: String,
    pub(super) bpm: f64,
    pub(super) length_ms: i64,
    pub(super) color: Option<i64>,
    pub(super) rating: f64,
    pub(super) comment: String,
    pub(super) grouping: String,
    pub(super) label: String,
    pub(super) composer: String,
    pub(super) remixer: String,
    pub(super) year: String,
    pub(super) track_number: String,
    pub(super) added: i64,
    pub(super) play_count: i64,
    pub(super) locked: bool,
}

const ASSET_COLUMNS: &str = "portable_id, artist, name, album, genre, key, \
    COALESCE(bpm, 0), COALESCE(length_ms, 0), color, COALESCE(rating, 0), comments, \
    grouping, label, composer, remixer, year, track_number, time_added, \
    COALESCE(dj_play_count, 0), is_beatgrid_locked";

const SPACE_SQL: &str = "SELECT id FROM space WHERE name = ?1";

/// The DJ's own tracks in a space.
fn tracks_sql() -> String {
    format!(
        "SELECT a.id, {ASSET_COLUMNS} FROM asset a \
         JOIN space_asset s ON s.asset_id = a.id AND s.space_id = ?1 \
         WHERE a.type IN ('audio', 'video') AND a.format != 'streaming' \
         AND a.is_missing = 0 ORDER BY a.id"
    )
}

/// The crates in a space, and whether each is a smart crate.
const CRATES_SQL: &str = "SELECT c.id, c.parent_id, c.name, \
    EXISTS (SELECT 1 FROM smart_crate_rules r WHERE r.container_id = c.id) \
    FROM container c WHERE c.space_id = ?1 AND c.type != 0 \
    ORDER BY c.list_order, c.id";

const CRATE_ITEMS_SQL: &str = "SELECT ca.asset_id FROM location_container lc \
    JOIN container_asset ca ON ca.location_container_id = lc.id \
    WHERE lc.container_id = ?1 ORDER BY ca.list_order, ca.id";

const SESSIONS_SQL: &str = "SELECT id, start_time FROM history_session ORDER BY start_time, id";

/// The tracks played in a session.
fn plays_sql() -> String {
    format!(
        "SELECT {ASSET_COLUMNS}, start_time FROM history_entry \
         WHERE session_id = ?1 AND played != 0 ORDER BY start_time, id"
    )
}

impl Asset {
    fn from_row(r: &Row) -> rusqlite::Result<Asset> {
        asset_at(r, 0)
    }

    fn streamed(&self) -> Option<StreamedTrack> {
        let rest = self.portable_id.strip_prefix("streaming://")?;
        let (service, id) = rest.split_once('/').unwrap_or((rest, ""));
        Some(StreamedTrack {
            service: match service {
                "tidal" | "spotify" | "soundcloud" | "beatport" | "beatsource" => service,
                "applemusic" | "apple_music" | "apple" => "applemusic",
                _ => "online",
            }
            .to_string(),
            id: id.to_string(),
            uri: self.portable_id.clone(),
            artist: self.artist.clone(),
            title: self.title.clone(),
            duration: self.length_ms.max(0) as f64 / 1000.0,
            isrc: String::new(),
        })
    }
}

/// The names of the crates `parent` and up, outermost first.
fn folder_path(parent: Option<i64>, by_id: &HashMap<i64, &Crate>) -> Vec<String> {
    let mut folders = Vec::new();
    let mut up = parent.and_then(|p| by_id.get(&p));
    while let Some(p) = up {
        folders.insert(0, p.name.clone());
        up = p.parent.and_then(|q| by_id.get(&q));
    }
    folders
}

/// What the importer reads from the library, before files are found.
struct Library {
    /// The DJ's own tracks (Serato Library space), by asset id, in order.
    tracks: Vec<(i64, Asset)>,
    /// Crates by id: parent, name, whether smart, and their asset ids.
    crates: Vec<Crate>,
    /// Every asset a crate or history names, by id.
    assets: HashMap<i64, Asset>,
    sessions: Vec<Session>,
}

struct Crate {
    id: i64,
    parent: Option<i64>,
    name: String,
    smart: bool,
    items: Vec<i64>,
}

struct Session {
    started: i64,
    plays: Vec<(Asset, i64)>,
}

impl Library {
    fn load(path: &Path) -> Result<Library, String> {
        let opened = open_copy(path)?;
        let db = &opened.db;
        let space: Option<i64> = db.query_row(SPACE_SQL, [LIBRARY_SPACE], |r| r.get(0)).ok();
        let mut tracks = Vec::new();
        if let Some(space) = space {
            let mut q = db.prepare(&tracks_sql()).map_err(err)?;
            let rows = q
                .query_map([space], |r| Ok((r.get::<_, i64>(0)?, asset_at(r, 1)?)))
                .map_err(err)?;
            for row in rows {
                tracks.push(row.map_err(err)?);
            }
        }

        let mut crates = Vec::new();
        if let Some(space) = space {
            let mut q = db.prepare(CRATES_SQL).map_err(err)?;
            let rows = q
                .query_map([space], |r| {
                    Ok(Crate {
                        id: r.get(0)?,
                        parent: r.get(1)?,
                        name: r.get(2)?,
                        smart: r.get::<_, i64>(3)? != 0,
                        items: Vec::new(),
                    })
                })
                .map_err(err)?;
            for row in rows {
                crates.push(row.map_err(err)?);
            }
            let mut q = db.prepare(CRATE_ITEMS_SQL).map_err(err)?;
            for c in &mut crates {
                let rows = q.query_map([c.id], |r| r.get(0)).map_err(err)?;
                for row in rows {
                    c.items.push(row.map_err(err)?);
                }
            }
        }

        let mut assets: HashMap<i64, Asset> = tracks.iter().cloned().collect();
        let wanted: Vec<i64> = crates
            .iter()
            .flat_map(|c| c.items.iter().copied())
            .filter(|id| !assets.contains_key(id))
            .collect();
        if !wanted.is_empty() {
            let mut q = db
                .prepare(&format!("SELECT {ASSET_COLUMNS} FROM asset WHERE id = ?1"))
                .map_err(err)?;
            for id in wanted {
                if let Ok(a) = q.query_row([id], Asset::from_row) {
                    assets.insert(id, a);
                }
            }
        }

        let mut sessions = Vec::new();
        let mut q = db.prepare(SESSIONS_SQL).map_err(err)?;
        let rows = q
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
            .map_err(err)?;
        let ids: Vec<(i64, i64)> = rows.collect::<Result<_, _>>().map_err(err)?;
        let mut q = db.prepare(&plays_sql()).map_err(err)?;
        for (id, started) in ids {
            let rows = q
                .query_map([id], |r| Ok((Asset::from_row(r)?, r.get::<_, i64>(20)?)))
                .map_err(err)?;
            let plays: Vec<(Asset, i64)> = rows.collect::<Result<_, _>>().map_err(err)?;
            if !plays.is_empty() {
                sessions.push(Session { started, plays });
            }
        }
        Ok(Library {
            tracks,
            crates,
            assets,
            sessions,
        })
    }
}

/// An [`Asset`] from the columns starting at `at`.
fn asset_at(r: &Row, at: usize) -> rusqlite::Result<Asset> {
    Ok(Asset {
        portable_id: r.get(at)?,
        artist: r.get(at + 1)?,
        title: r.get(at + 2)?,
        album: r.get(at + 3)?,
        genre: r.get(at + 4)?,
        key: r.get(at + 5)?,
        bpm: r.get(at + 6)?,
        length_ms: r.get(at + 7)?,
        color: r.get(at + 8)?,
        rating: r.get(at + 9)?,
        comment: r.get(at + 10)?,
        grouping: r.get(at + 11)?,
        label: r.get(at + 12)?,
        composer: r.get(at + 13)?,
        remixer: r.get(at + 14)?,
        year: r.get(at + 15)?,
        track_number: r.get(at + 16)?,
        added: r.get(at + 17)?,
        play_count: r.get(at + 18)?,
        locked: r.get::<_, i64>(at + 19)? != 0,
    })
}

/// Where a file named by its path from a drive's root is, and whether
/// `exists` finds it: on the first of `roots` that has it, else named as
/// if on the first.
fn file_path(
    portable_id: &str,
    roots: &[PathBuf],
    exists: &impl Fn(&Path) -> bool,
) -> (PathBuf, bool) {
    let mut files = roots.iter().map(|r| join_relative(r, portable_id));
    match files.find(|p| exists(p)) {
        Some(p) => (p, true),
        None => (
            join_relative(roots.first().map_or(Path::new("/"), |r| r), portable_id),
            false,
        ),
    }
}

/// What [`read`] would bring in, as a line for the DJ.
pub fn preview(path: &Path) -> Result<String, String> {
    let opened = open_copy(path)?;
    let db = &opened.db;
    let space: Option<i64> = db.query_row(SPACE_SQL, [LIBRARY_SPACE], |r| r.get(0)).ok();
    let count = |sql: &str, param: Option<i64>| -> Result<usize, String> {
        let n: i64 = match param {
            Some(p) => db.query_row(sql, [p], |r| r.get(0)).map_err(err)?,
            None => db.query_row(sql, [], |r| r.get(0)).map_err(err)?,
        };
        Ok(n.max(0) as usize)
    };
    let (tracks, crates, smart) = match space {
        Some(sid) => {
            let tracks = count(
                "SELECT COUNT(*) FROM asset a \
                 JOIN space_asset s ON s.asset_id = a.id AND s.space_id = ?1 \
                 WHERE a.type IN ('audio', 'video') AND a.format != 'streaming' \
                 AND a.is_missing = 0",
                Some(sid),
            )?;
            let smart = count(
                "SELECT COUNT(*) FROM container c \
                 WHERE c.space_id = ?1 AND c.type != 0 \
                 AND EXISTS (SELECT 1 FROM smart_crate_rules r WHERE r.container_id = c.id)",
                Some(sid),
            )?;
            let total_crates = count(
                "SELECT COUNT(*) FROM container c WHERE c.space_id = ?1 AND c.type != 0",
                Some(sid),
            )?;
            (tracks, total_crates.saturating_sub(smart), smart)
        }
        None => (0, 0, 0),
    };
    let sessions = count(
        "SELECT COUNT(*) FROM history_session s \
         WHERE EXISTS (SELECT 1 FROM history_entry e WHERE e.session_id = s.id AND e.played != 0)",
        None,
    )?;
    let n = |count: usize, one: &str, many: &str| {
        format!("{count} {}", if count == 1 { one } else { many })
    };
    Ok(format!(
        "{}, {}, {} and {}.",
        n(tracks, "track", "tracks"),
        n(crates, "crate", "crates"),
        n(smart, "smart crate", "smart crates"),
        n(sessions, "session of history", "sessions of history"),
    ))
}

fn picker_entries(total: usize, streamed: usize) -> Vec<ImportedEntry> {
    let streamed = streamed.min(total);
    let mut entries = Vec::with_capacity(total);
    for _ in 0..(total - streamed) {
        entries.push(ImportedEntry {
            path: PathBuf::new(),
            played_at: None,
            streamed: None,
        });
    }
    for _ in 0..streamed {
        entries.push(ImportedEntry {
            path: PathBuf::new(),
            played_at: None,
            streamed: Some(StreamedTrack {
                service: String::new(),
                id: String::new(),
                uri: String::new(),
                artist: String::new(),
                title: String::new(),
                duration: 0.0,
                isrc: String::new(),
            }),
        });
    }
    entries
}

/// The crates, smart crates and history sessions in `groups`, with their
/// total and streamed entry counts, for the list picker: it only counts
/// entries, so theirs have empty paths and no audio file is read.
pub fn lists(path: &Path, groups: &[&str]) -> Result<Vec<ImportedList>, String> {
    let opened = open_copy(path)?;
    let db = &opened.db;
    let mut out = Vec::new();
    let want_crates = groups.contains(&CRATES);
    let want_smart = groups.contains(&SMART);
    if want_crates || want_smart {
        let space: Option<i64> = db.query_row(SPACE_SQL, [LIBRARY_SPACE], |r| r.get(0)).ok();
        if let Some(space) = space {
            let mut q = db.prepare(CRATES_SQL).map_err(err)?;
            let rows = q
                .query_map([space], |r| {
                    Ok(Crate {
                        id: r.get(0)?,
                        parent: r.get(1)?,
                        name: r.get(2)?,
                        smart: r.get::<_, i64>(3)? != 0,
                        items: Vec::new(),
                    })
                })
                .map_err(err)?;
            let crates: Vec<Crate> = rows.collect::<Result<_, _>>().map_err(err)?;
            let smart_filter = match (want_crates, want_smart) {
                (true, true) => "",
                (true, false) => {
                    " AND NOT EXISTS (SELECT 1 FROM smart_crate_rules r WHERE r.container_id = c.id)"
                }
                (false, true) => {
                    " AND EXISTS (SELECT 1 FROM smart_crate_rules r WHERE r.container_id = c.id)"
                }
                (false, false) => unreachable!(),
            };
            let mut counts_by_crate: HashMap<i64, (usize, usize)> = HashMap::new();
            let mut eq = db
                .prepare(&format!(
                    "SELECT lc.container_id, COUNT(*), \
                     COALESCE(SUM(CASE WHEN a.portable_id LIKE 'streaming://%' THEN 1 ELSE 0 END), 0) \
                     FROM container c \
                     JOIN location_container lc ON lc.container_id = c.id \
                     JOIN container_asset ca ON ca.location_container_id = lc.id \
                     JOIN asset a ON a.id = ca.asset_id \
                     WHERE c.space_id = ?1 AND c.type != 0{smart_filter} \
                     GROUP BY lc.container_id"
                ))
                .map_err(err)?;
            let erows = eq
                .query_map([space], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?.max(0) as usize,
                        r.get::<_, i64>(2)?.max(0) as usize,
                    ))
                })
                .map_err(err)?;
            for row in erows {
                let (cid, total, streamed) = row.map_err(err)?;
                counts_by_crate.insert(cid, (total, streamed));
            }
            let by_id: HashMap<i64, &Crate> = crates.iter().map(|c| (c.id, c)).collect();
            for c in &crates {
                let wanted = if c.smart { want_smart } else { want_crates };
                if !wanted {
                    continue;
                }
                let (total, streamed) = counts_by_crate.get(&c.id).copied().unwrap_or((0, 0));
                out.push(ImportedList {
                    folders: folder_path(c.parent, &by_id),
                    name: c.name.clone(),
                    kind: ImportedListKind::List,
                    entries: picker_entries(total, streamed),
                });
            }
        }
    }
    if groups.contains(&HISTORY) {
        let mut hq = db
            .prepare(
                "SELECT s.start_time, COUNT(e.id), \
                 COALESCE(SUM(CASE WHEN e.portable_id LIKE 'streaming://%' THEN 1 ELSE 0 END), 0) \
                 FROM history_session s \
                 JOIN history_entry e ON e.session_id = s.id AND e.played != 0 \
                 GROUP BY s.id, s.start_time \
                 ORDER BY s.start_time, s.id",
            )
            .map_err(err)?;
        let hrows = hq
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?.max(0) as usize,
                    r.get::<_, i64>(2)?.max(0) as usize,
                ))
            })
            .map_err(err)?;
        for row in hrows {
            let (started, total, streamed) = row.map_err(err)?;
            out.push(ImportedList {
                folders: Vec::new(),
                name: crate::djay::day_name(started),
                kind: ImportedListKind::History { started },
                entries: picker_entries(total, streamed),
            });
        }
    }
    Ok(out)
}

/// The tracks whose files `exists` says are here, each with the cues,
/// loops and grid in its tags, and the lists in `groups`.
pub fn read(
    path: &Path,
    groups: &[&str],
    exists: impl Fn(&Path) -> bool,
) -> Result<ImportedLibrary, String> {
    let roots = drive_roots();
    read_in(path, groups, &roots, exists)
}

fn read_in(
    path: &Path,
    groups: &[&str],
    roots: &[PathBuf],
    exists: impl Fn(&Path) -> bool,
) -> Result<ImportedLibrary, String> {
    let lib = Library::load(path)?;
    // The DJ's tracks are in many crates and sessions: look for each once.
    let mut files: HashMap<&str, PathBuf> = HashMap::new();
    let mut tracks = Vec::new();
    for (_, a) in &lib.tracks {
        let (file, here) = file_path(&a.portable_id, roots, &exists);
        if here {
            tracks.push(track(a, file.clone()));
        }
        files.insert(&a.portable_id, file);
    }
    let entry = |a: &Asset, played_at: Option<i64>| -> ImportedEntry {
        match a.streamed() {
            Some(s) => ImportedEntry {
                path: PathBuf::from(&a.portable_id),
                played_at,
                streamed: Some(s),
            },
            None => ImportedEntry {
                path: match files.get(a.portable_id.as_str()) {
                    Some(p) => p.clone(),
                    None => file_path(&a.portable_id, roots, &exists).0,
                },
                played_at,
                streamed: None,
            },
        }
    };
    let mut lists = Vec::new();
    let by_id: HashMap<i64, &Crate> = lib.crates.iter().map(|c| (c.id, c)).collect();
    for c in &lib.crates {
        let wanted = if c.smart {
            groups.contains(&SMART)
        } else {
            groups.contains(&CRATES)
        };
        if !wanted {
            continue;
        }
        // A crate with sub-crates is also a list of its own in Serato.
        lists.push(ImportedList {
            folders: folder_path(c.parent, &by_id),
            name: c.name.clone(),
            // Smart crates come in as the tracks they last held; their
            // rules are not yet turned into searches.
            kind: ImportedListKind::List,
            entries: c
                .items
                .iter()
                .filter_map(|id| lib.assets.get(id))
                .map(|a| entry(a, None))
                .collect(),
        });
    }
    if groups.contains(&HISTORY) {
        for s in &lib.sessions {
            lists.push(ImportedList {
                folders: Vec::new(),
                name: crate::djay::day_name(s.started),
                kind: ImportedListKind::History { started: s.started },
                entries: s.plays.iter().map(|(a, t)| entry(a, Some(*t))).collect(),
            });
        }
    }
    Ok(ImportedLibrary { tracks, lists })
}

pub(super) fn track(a: &Asset, file: PathBuf) -> Track {
    let mut t = Track {
        id: 0,
        artist: a.artist.clone(),
        title: a.title.clone(),
        album: a.album.clone(),
        genre: a.genre.clone(),
        rating: (a.rating.clamp(0.0, 1.0) * 5.0).round() as u8,
        bpm: a.bpm.max(0.0),
        key: a.key.clone(),
        duration: a.length_ms.max(0) as f64 / 1000.0,
        first_beat: 0.0,
        grid: Default::default(),
        source: Source::File(file),
        waveform: Default::default(),
        audio: None,
        cover: None,
        info: LibraryInfo {
            comment: a.comment.clone(),
            grouping: a.grouping.clone(),
            color: a.color.and_then(|c| colours::track(c as u32)),
            play_count: a.play_count.max(0) as u32,
            added: a.added,
            year: a.year.clone(),
            track_number: a
                .track_number
                .split('/')
                .next()
                .and_then(|n| n.trim().parse().ok())
                .unwrap_or(0),
            label: a.label.clone(),
            composer: a.composer.clone(),
            remixer: a.remixer.clone(),
            ..Default::default()
        },
    };
    // Cues, loops, colour and grid live in the file's own tags.
    super::apply_to(&mut t);
    if t.info.fixed_grid && a.locked {
        t.info.grid_locked = true;
    }
    t
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A small library in Serato 5's layout (only the columns read).
    pub fn library(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "opendj-serato-{name}-{}.sqlite",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let db = Connection::open(&path).unwrap();
        db.execute_batch(include_str!("fixture.sql")).unwrap();
        path
    }

    #[test]
    fn reads_tracks_crates_and_history() {
        let path = library("read");
        let root = PathBuf::from("/");
        let here = |p: &Path| p.starts_with(root.join("Users").join("dj").join("Music"));
        let lib = read_in(
            &path,
            &[CRATES, SMART, HISTORY],
            std::slice::from_ref(&root),
            here,
        )
        .unwrap();
        let preview = preview(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(
            preview,
            "3 tracks, 3 crates, 1 smart crate and 2 sessions of history."
        );

        // The one on a drive that isn't here is left out; samples,
        // plugins, iTunes and streamed tracks aren't the DJ's tracks.
        let titles: Vec<&str> = lib.tracks.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["Drop It", "Second"]);
        let t = &lib.tracks[0];
        assert_eq!(t.artist, "DJ A");
        assert_eq!(t.album, "LP");
        assert_eq!(t.key, "Am");
        assert_eq!(t.bpm, 124.0);
        assert_eq!(t.duration, 301.5);
        assert_eq!(t.rating, 4);
        assert_eq!(t.info.color, Some(0x993399));
        assert_eq!(t.info.play_count, 7);
        assert_eq!(t.info.track_number, 3);
        assert_eq!(t.info.added, 1_700_000_000);
        let expected_a = root.join("Users").join("dj").join("Music").join("a.mp3");
        let expected_b = root.join("Users").join("dj").join("Music").join("b.flac");
        assert!(matches!(&t.source, Source::File(p) if p == &expected_a));
        assert_eq!(lib.tracks[1].info.color, None);

        let names: Vec<(Vec<String>, &str, usize)> = lib
            .lists
            .iter()
            .map(|l| (l.folders.clone(), l.name.as_str(), l.entries.len()))
            .collect();
        assert_eq!(
            names,
            [
                (vec![], "House", 2),
                (vec!["House".to_string()], "Deep", 1),
                (vec![], "Warm up", 2),
                (vec![], "Smart", 1),
                (vec![], "2026-11-18", 2),
                (vec![], "2026-11-21", 1),
            ]
        );
        let warm = &lib.lists[2];
        assert_eq!(warm.entries[0].path, expected_b);
        let s = warm.entries[1].streamed.as_ref().unwrap();
        assert_eq!(
            (
                s.service.as_str(),
                s.id.as_str(),
                s.title.as_str(),
                s.duration
            ),
            ("spotify", "4Bc7Bm", "Flor", 200.0)
        );
        let h = &lib.lists[4];
        assert_eq!(
            h.kind,
            ImportedListKind::History {
                started: 1_795_000_000
            }
        );
        assert_eq!(h.entries[0].played_at, Some(1_795_000_010));
        assert!(h.entries[1].streamed.is_some());

        let crates_path = library("crates");
        let only_crates = read(&crates_path, &[CRATES], |_| false).unwrap();
        let _ = std::fs::remove_file(&crates_path);
        assert_eq!(only_crates.lists.len(), 3);
        assert!(only_crates.tracks.is_empty());
    }

    #[test]
    fn open_copy_cleans_up_temp_directory_on_drop() {
        let path = library("temp-cleanup");
        let temp_dir = {
            let opened = open_copy(&path).unwrap();
            let dir = opened._copy.dir.clone();
            assert!(dir.is_dir());
            dir
        };
        let _ = std::fs::remove_file(&path);
        assert!(
            !temp_dir.exists(),
            "temp copy dir leaked after drop: {}",
            temp_dir.display()
        );
    }

    /// Adds tracks named by their path from a drive's root to the DJ's own.
    fn add_tracks(path: &Path, portable_ids: &[&str]) {
        let db = Connection::open(path).unwrap();
        for (i, p) in portable_ids.iter().enumerate() {
            let id = 100 + i as i64;
            db.execute(
                "INSERT INTO asset (id, location_id, portable_id, type, format, name, is_missing, is_beatgrid_locked) \
                 VALUES (?1, 1, ?2, 'audio', 'mp3', ?2, 0, 0)",
                rusqlite::params![id, p],
            )
            .unwrap();
            db.execute(
                "INSERT INTO space_asset (id, asset_id, space_id) VALUES (?1, ?1, 5)",
                [id],
            )
            .unwrap();
        }
    }

    #[test]
    fn one_missing_file_does_not_move_the_rest_to_a_backup_drive() {
        let path = library("backup-drive");
        add_tracks(&path, &["Music/1.mp3", "Music/2.mp3", "Music/3.mp3"]);
        let boot = PathBuf::from("/");
        let clone = PathBuf::from("/Volumes/Clone");
        let on = |root: &Path, name: &str| root.join("Music").join(name);
        let present = [
            on(&boot, "2.mp3"),
            on(&boot, "3.mp3"),
            on(&clone, "1.mp3"),
            on(&clone, "2.mp3"),
            on(&clone, "3.mp3"),
        ];
        let lib = read_in(&path, &[], &[boot.clone(), clone.clone()], |p| {
            present.iter().any(|k| k == p)
        })
        .unwrap();
        let _ = std::fs::remove_file(&path);
        let files: Vec<&Path> = lib
            .tracks
            .iter()
            .filter_map(|t| match &t.source {
                Source::File(p) => Some(p.as_path()),
                _ => None,
            })
            .collect();
        assert_eq!(
            files,
            [on(&clone, "1.mp3"), on(&boot, "2.mp3"), on(&boot, "3.mp3")]
        );
    }

    #[test]
    fn looking_leaves_seratos_folder_as_it_was() {
        let dir = std::env::temp_dir().join(format!("opendj-serato-wal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("master.sqlite");
        {
            let db = Connection::open(&path).unwrap();
            db.pragma_update(None, "journal_mode", "WAL").unwrap();
            db.execute_batch(include_str!("fixture.sql")).unwrap();
        }
        let files = || {
            let mut names: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .flatten()
                .map(|e| e.file_name())
                .collect();
            names.sort();
            names
        };
        let before = std::fs::read(&path).unwrap();
        assert_eq!(files(), ["master.sqlite"]);
        preview(&path).unwrap();
        lists(&path, &[CRATES, SMART, HISTORY]).unwrap();
        let (names, after) = (files(), std::fs::read(&path).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(names, ["master.sqlite"]);
        assert!(before == after, "master.sqlite changed");
    }

    #[test]
    fn resolves_windows_drives_with_native_separators() {
        let path = library("win-drives");
        {
            let db = Connection::open(&path).unwrap();
            db.execute(
                "INSERT INTO asset (id, location_id, portable_id, type, format, artist, name, bpm, length_ms, is_missing, is_beatgrid_locked) \
                 VALUES (7, 2, 'Dj/Playlists/Músicα/song.flac', 'audio', 'flac', 'DJ E', 'External', 122.0, 240000, 0, 0), \
                        (8, 2, 'Dj/Playlists/club.flac', 'audio', 'flac', 'DJ E2', 'Club', 126.0, 240000, 0, 0)",
                [],
            )
            .unwrap();
            db.execute(
                "INSERT INTO space_asset (id, asset_id, space_id) VALUES (7, 7, 5), (8, 8, 5)",
                [],
            )
            .unwrap();
            db.execute(
                "INSERT INTO container_asset (asset_id, location_container_id, space_asset_id, list_order) VALUES (7, 1, 7, 3), (8, 1, 8, 4)",
                [],
            )
            .unwrap();
            db.execute(
                "INSERT INTO history_entry (session_id, asset_id, location_id, portable_id, artist, name, start_time, played) \
                 VALUES (2, 7, 2, 'Dj/Playlists/Músicα/song.flac', 'DJ E', 'External', 1795250090, 1)",
                [],
            )
            .unwrap();
        }
        let c_root = PathBuf::from(r"C:\");
        let d_root = PathBuf::from(r"D:\");
        let e_root = PathBuf::from(r"E:\");
        let a_expected = c_root.join("Users").join("dj").join("Music").join("a.mp3");
        let b_expected = e_root.join("Users").join("dj").join("Music").join("b.flac");
        let ext_expected = e_root
            .join("Dj")
            .join("Playlists")
            .join("Músicα")
            .join("song.flac");
        let club_expected = e_root.join("Dj").join("Playlists").join("club.flac");
        let present = [
            a_expected.clone(),
            b_expected.clone(),
            ext_expected.clone(),
            club_expected.clone(),
        ];
        let here = |p: &Path| present.iter().any(|k| k == p);
        let lib = read_in(
            &path,
            &[CRATES, SMART, HISTORY],
            &[c_root.clone(), d_root, e_root.clone()],
            here,
        )
        .unwrap();
        let _ = std::fs::remove_file(&path);

        let paths: Vec<PathBuf> = lib
            .tracks
            .iter()
            .filter_map(|t| match &t.source {
                Source::File(p) => Some(p.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            paths,
            [
                a_expected.clone(),
                b_expected.clone(),
                ext_expected.clone(),
                club_expected.clone()
            ]
        );
        #[cfg(windows)]
        for p in &paths {
            assert!(
                !p.to_string_lossy().contains('/'),
                "mixed slashes in {}",
                p.display()
            );
        }

        let house = lib.lists.iter().find(|l| l.name == "House").unwrap();
        let house_paths: Vec<PathBuf> = house.entries.iter().map(|e| e.path.clone()).collect();
        assert_eq!(
            house_paths,
            [
                a_expected.clone(),
                b_expected.clone(),
                ext_expected.clone(),
                club_expected
            ]
        );

        // Streamed entries stay streaming placeholders without Windows drive roots.
        let warm = lib.lists.iter().find(|l| l.name == "Warm up").unwrap();
        assert_eq!(warm.entries[0].path, b_expected);
        let streamed = warm.entries[1].streamed.as_ref().unwrap();
        assert_eq!(streamed.uri, "streaming://spotify/4Bc7Bm");

        let history: Vec<_> = lib
            .lists
            .iter()
            .filter(|l| matches!(l.kind, ImportedListKind::History { .. }))
            .collect();
        assert_eq!(
            history[0].entries[1].streamed.as_ref().unwrap().uri,
            "streaming://spotify/4Bc7Bm"
        );
        let h2_paths: Vec<PathBuf> = history[1].entries.iter().map(|e| e.path.clone()).collect();
        assert_eq!(h2_paths, [b_expected, ext_expected]);
    }

    #[test]
    fn resolves_macos_boot_and_external_volumes() {
        let path = library("mac-volumes");
        let boot = PathBuf::from("/");
        let ext = PathBuf::from("/Volumes/USB");
        let a_expected = boot.join("Users").join("dj").join("Music").join("a.mp3");
        let b_expected = ext.join("Users").join("dj").join("Music").join("b.flac");
        let present = [a_expected.clone(), b_expected.clone()];
        let lib = read_in(&path, &[CRATES, HISTORY], &[boot, ext], |p| {
            present.iter().any(|k| k == p)
        })
        .unwrap();
        let _ = std::fs::remove_file(&path);
        let paths: Vec<PathBuf> = lib
            .tracks
            .iter()
            .filter_map(|t| match &t.source {
                Source::File(p) => Some(p.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(paths, [a_expected, b_expected.clone()]);
        let warm = lib.lists.iter().find(|l| l.name == "Warm up").unwrap();
        assert_eq!(warm.entries[0].path, b_expected);
    }

    #[test]
    fn finds_master_sqlite_on_windows_and_macos() {
        let dir =
            std::env::temp_dir().join(format!("opendj-serato-default-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let local = dir.join("LocalAppData");
        let home = dir.join("Home");
        let custom = dir.join("custom-master.sqlite");

        // OPENDJ_SERATO_LIBRARY override takes precedence even if nothing else exists.
        assert_eq!(
            default_database_from(Some(&custom), Some(&local), Some(&home), true),
            Some(custom)
        );

        // None when neither location has master.sqlite.
        assert_eq!(
            default_database_from(None, Some(&local), Some(&home), true),
            None
        );
        assert_eq!(
            default_database_from(None, Some(&local), Some(&home), false),
            None
        );

        // macOS Application Support path.
        let mac = home.join("Library/Application Support/Serato/Library/master.sqlite");
        std::fs::create_dir_all(mac.parent().unwrap()).unwrap();
        std::fs::write(&mac, b"").unwrap();
        assert_eq!(
            default_database_from(None, Some(&local), Some(&home), false),
            Some(mac)
        );
        // Windows lookup does not probe macOS path.
        assert_eq!(
            default_database_from(None, Some(&local), Some(&home), true),
            None
        );

        // Windows home AppData\Local fallback.
        let home_win = home
            .join("AppData")
            .join("Local")
            .join("Serato")
            .join("Library")
            .join("master.sqlite");
        std::fs::create_dir_all(home_win.parent().unwrap()).unwrap();
        std::fs::write(&home_win, b"").unwrap();
        assert_eq!(
            default_database_from(None, Some(&local), Some(&home), true),
            Some(home_win)
        );

        // Windows LOCALAPPDATA takes precedence over home fallback.
        let local_win = local.join("Serato").join("Library").join("master.sqlite");
        std::fs::create_dir_all(local_win.parent().unwrap()).unwrap();
        std::fs::write(&local_win, b"").unwrap();
        assert_eq!(
            default_database_from(None, Some(&local), Some(&home), true),
            Some(local_win)
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn drive_roots_starts_with_system_drive() {
        let roots = drive_roots();
        assert!(!roots.is_empty());
        if let Some(sys) = std::env::var_os("SystemDrive")
            .and_then(|v| super::super::paths::windows_drive_root(Path::new(&v)))
        {
            assert_eq!(roots[0], sys);
        }
    }

    #[test]
    fn says_when_it_isnt_serato() {
        let path =
            std::env::temp_dir().join(format!("opendj-serato-not-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Connection::open(&path)
            .unwrap()
            .execute_batch("CREATE TABLE x (a)")
            .unwrap();
        let e = read(&path, &[], |_| true).unwrap_err();
        std::fs::remove_file(&path).unwrap();
        assert!(e.starts_with("can't read Serato's library"), "{e}");
    }

    /// The preview and the list picker mustn't offer what the import then
    /// can't read, so all three fail (and read the older files instead).
    #[test]
    fn says_when_the_layout_is_new() {
        for (table, column) in [
            ("space", "name"),
            ("asset", "dj_play_count"),
            ("history_entry", "start_time"),
            ("container_asset", "list_order"),
        ] {
            let path = library(&format!("new-{table}"));
            Connection::open(&path)
                .unwrap()
                .execute_batch(&format!(
                    "ALTER TABLE {table} RENAME COLUMN {column} TO renamed"
                ))
                .unwrap();
            let failed = [
                preview(&path).is_err(),
                lists(&path, &[CRATES]).is_err(),
                read(&path, &[CRATES], |_| false).is_err(),
            ];
            std::fs::remove_file(&path).unwrap();
            assert_eq!(failed, [true; 3], "{table}.{column}");
        }
    }

    /// Reads a real library: `OPENDJ_SERATO_REAL=<master.sqlite> cargo
    /// test -p opendj-plugins serato_real_library -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn serato_real_library() {
        let Some(path) = std::env::var_os("OPENDJ_SERATO_REAL") else {
            return;
        };
        let path = PathBuf::from(path);
        let t0 = std::time::Instant::now();
        let prev = preview(&path).unwrap();
        let preview_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t1 = std::time::Instant::now();
        let c_lists = lists(&path, &[CRATES]).unwrap();
        let s_lists = lists(&path, &[SMART]).unwrap();
        let h_lists = lists(&path, &[HISTORY]).unwrap();
        let lists_ms = t1.elapsed().as_secs_f64() * 1000.0;
        println!(
            "{prev} [preview={preview_ms:.1}ms, 3x lists={lists_ms:.1}ms ({} crates, {} smart, {} history)]",
            c_lists.len(),
            s_lists.len(),
            h_lists.len()
        );
        let lib = read(&path, &[CRATES, SMART, HISTORY], |_| true).unwrap();
        println!("{} tracks", lib.tracks.len());
        for l in &lib.lists {
            let streamed = l.entries.iter().filter(|e| e.streamed.is_some()).count();
            println!(
                "{:?} {:?} / {}: {} ({} streamed)",
                l.kind,
                l.folders,
                l.name,
                l.entries.len(),
                streamed
            );
        }
    }
}
