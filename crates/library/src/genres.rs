//! The genre table shipped with the app: known genres, each with its
//! parent genre and the other ways it is written (`genres.txt`), and what
//! Library Health's Tags page works out from it. Nothing here touches the
//! library: it takes names and track counts and says what it found.

use std::collections::HashMap;
use std::sync::OnceLock;

const TABLE: &str = include_str!("genres.txt");

/// A genre the table knows.
#[derive(Debug, PartialEq, Eq)]
pub struct Genre {
    /// As DJs and stores write it: "Drum & Bass".
    pub name: &'static str,
    /// Its top-level genre ("House" for "Deep House"); itself at the top.
    pub parent: &'static str,
}

struct Table {
    genres: Vec<Genre>,
    /// Key of a name or of another spelling, to its place in `genres`.
    by_key: HashMap<String, usize>,
}

/// A table line: how deep it is, its name and its other spellings.
fn parse_line(line: &str) -> Option<(usize, &str, impl Iterator<Item = &str>)> {
    let depth = line.chars().take_while(|c| *c == '\t').count();
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let mut parts = line.split('|').map(str::trim);
    let name = parts.next()?;
    Some((depth, name, parts))
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        let mut genres = Vec::new();
        let mut by_key = HashMap::new();
        let mut top = "";
        for (depth, name, others) in TABLE.lines().filter_map(parse_line) {
            if depth == 0 {
                top = name;
            }
            let at = genres.len();
            genres.push(Genre { name, parent: top });
            by_key.entry(key(name)).or_insert(at);
            for other in others {
                by_key.entry(key(other)).or_insert(at);
            }
        }
        Table { genres, by_key }
    })
}

/// A letter without its accent, for the ones genre names use.
fn plain(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        c => c,
    }
}

/// What a genre name comes down to when case, spaces, punctuation, accents
/// and the ways of writing "and" are set aside: "Drum & Bass",
/// "drum and bass" and "Drum'n'Bass" all give "drumandbass". A trailing
/// "music" is dropped ("House Music", and "Bass" for "Bass Music").
pub fn key(name: &str) -> String {
    let lower: String = name
        .chars()
        .flat_map(char::to_lowercase)
        .map(plain)
        .collect();
    let spaced = lower.replace("'n'", " and ").replace(['&', '+'], " and ");
    let mut k = String::new();
    for word in spaced.split_whitespace() {
        if word == "n" {
            k.push_str("and");
        } else {
            k.extend(word.chars().filter(|c| c.is_alphanumeric()));
        }
    }
    match k.strip_suffix("music") {
        Some(rest) if !rest.is_empty() => rest.to_string(),
        _ => k,
    }
}

/// The genre the table has for a name, however it is written.
pub fn known(name: &str) -> Option<&'static Genre> {
    let t = table();
    t.by_key.get(&key(name)).map(|i| &t.genres[*i])
}

/// The key two names share when they mean the same genre: the table
/// genre's when the table knows the name, else the name's own.
pub fn twin_key(name: &str) -> String {
    match known(name) {
        Some(g) => key(g.name),
        None => key(name),
    }
}

/// Genres that mean the same, from each name with its tracks: the
/// spelling kept (the most used; between equals, one with capitals), then
/// the others. Sorted by the spelling kept.
pub fn twins(names: &[(String, usize)]) -> Vec<(String, Vec<String>)> {
    twins_by(names, twin_key)
}

/// Names that share a key, as [`twins`] gives them.
pub fn twins_by(
    names: &[(String, usize)],
    key: impl Fn(&str) -> String,
) -> Vec<(String, Vec<String>)> {
    let mut by_key: HashMap<String, Vec<&(String, usize)>> = HashMap::new();
    for n in names {
        by_key.entry(key(&n.0)).or_default().push(n);
    }
    let mut twins: Vec<(String, Vec<String>)> = by_key
        .into_values()
        .filter(|v| v.len() > 1)
        .map(|v| {
            let keep = v
                .iter()
                .max_by_key(|n| {
                    (
                        n.1,
                        n.0.chars().any(char::is_uppercase),
                        std::cmp::Reverse(&n.0),
                    )
                })
                .map(|n| n.0.clone())
                .unwrap_or_default();
            let others = v
                .iter()
                .map(|n| n.0.clone())
                .filter(|n| *n != keep)
                .collect();
            (keep, others)
        })
        .collect();
    twins.sort_by_key(|t| t.0.to_lowercase());
    twins
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_set_aside_how_and_is_written() {
        for name in [
            "Drum & Bass",
            "drum and bass",
            "Drum'n'Bass",
            "Drum n Bass",
            "DRUM+BASS",
            "Drum-and-Bass",
        ] {
            assert_eq!(key(name), "drumandbass", "{name}");
        }
        assert_eq!(key("Reggaetón"), "reggaeton");
        assert_eq!(key("House Music"), "house");
        assert_eq!(key("Video Game Music"), "videogame");
        assert_eq!(key("Music"), "music");
        // A lone letter n inside a word is left alone.
        assert_eq!(key("Northern Soul"), "northernsoul");
    }

    #[test]
    fn knows_genres_however_written() {
        for (written, name, parent) in [
            ("deep house", "Deep House", "House"),
            ("Deep-House", "Deep House", "House"),
            ("DnB", "Drum & Bass", "Drum & Bass"),
            ("d&b", "Drum & Bass", "Drum & Bass"),
            ("Liquid Funk", "Liquid Drum & Bass", "Drum & Bass"),
            ("Psy-Trance", "Psytrance", "Trance"),
            ("hip-hop", "Hip Hop", "Hip Hop"),
            ("RnB", "R&B", "R&B"),
            ("Melodic House & Techno", "Melodic House & Techno", "House"),
            ("Techno", "Techno", "Techno"),
        ] {
            let g = known(written).unwrap_or_else(|| panic!("{written} not known"));
            assert_eq!((g.name, g.parent), (name, parent), "{written}");
        }
        for unknown in ["Deep Huose", "Other", "Sunrise Set", "House / Techno", ""] {
            assert_eq!(known(unknown), None, "{unknown}");
        }
    }

    /// A name that is a genre of its own never stands for another genre.
    #[test]
    fn genres_of_their_own_stay_apart() {
        for (a, b) in [
            ("Garage", "UK Garage"),
            ("Hardcore", "Hardcore Punk"),
            ("Electronic", "EDM"),
            ("Minimal", "Minimal Techno"),
            ("Electro", "Electro House"),
            ("Dub", "Dubstep"),
            ("Funk", "Baile Funk"),
            ("Trap", "Rap"),
        ] {
            assert_ne!(twin_key(a), twin_key(b), "{a} / {b}");
        }
    }

    #[test]
    fn table_is_well_formed() {
        let mut keys: HashMap<String, &str> = HashMap::new();
        let mut last_depth = 0;
        let mut lines = 0;
        for (depth, name, others) in TABLE.lines().filter_map(parse_line) {
            lines += 1;
            assert!(depth <= last_depth + 1, "{name} is indented too far");
            last_depth = depth;
            for n in std::iter::once(name).chain(others) {
                assert!(!n.is_empty(), "an empty name beside {name}");
                let k = key(n);
                assert!(!k.is_empty(), "{n} has no letters");
                if let Some(first) = keys.insert(k, name) {
                    panic!("{n} (under {name}) is also {first}");
                }
            }
        }
        assert!(lines > 800, "{lines} genres");
        assert_eq!(table().genres.len(), lines);
        // Every parent is a top-level genre of the table.
        for g in &table().genres {
            assert_eq!(known(g.parent).map(|p| p.parent), Some(g.parent));
        }
    }

    fn names(list: &[(&str, usize)]) -> Vec<(String, usize)> {
        list.iter().map(|(n, c)| (n.to_string(), *c)).collect()
    }

    #[test]
    fn twins_by_meaning_keep_the_most_used_spelling() {
        let t = twins(&names(&[
            ("Drum & Bass", 40),
            ("Drum and Bass", 6),
            ("DnB", 2),
            ("Deep House", 2),
            ("deep house", 1),
            ("Techno", 9),
            ("Garage", 3),
            ("UK Garage", 3),
        ]));
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].0, "Deep House");
        assert_eq!(t[0].1, ["deep house"]);
        assert_eq!(t[1].0, "Drum & Bass");
        let mut others = t[1].1.clone();
        others.sort();
        assert_eq!(others, ["DnB", "Drum and Bass"]);
    }

    #[test]
    fn unknown_names_twin_by_their_own_key() {
        let t = twins(&names(&[("synth", 1), ("Synth", 1), ("Sunrise Set", 4)]));
        assert_eq!(t, [("Synth".to_string(), vec!["synth".to_string()])]);
    }
}
