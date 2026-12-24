# Proposal

Planned for: **v0.9.9** (issue #1871)

## Why

Genres are the messiest tag in a DJ library: files from stores, rips and other apps bring "Drum & Bass", "Drum and Bass" and "DnB", typos, placeholders such as "Other", and two genres in one field ("House / Techno"). Library Health's Tags page only finds names that differ by case, spaces or punctuation, so most of these stay, and the Genre filter lists every sub-genre flat. openDJ has no list of what a genre is to check them against.

## What Changes

- **A genre reference table** shipped with the app: about 870 genre names, each with its parent genre and the other ways it is written. Seeded from the genre tree of the beets music tagger (MIT, built from Wikipedia), with electronic genres one level up (House, Techno, Trance, Drum & Bass and so on are parents of their own) and the names DJ stores use added. One text file a contributor can edit; nothing is fetched at run time.
- **Smarter twins.** Genres that mean the same by the table count as spelled alike: "&", "+", "n" and "and"; abbreviations ("DnB", "D&B"); joined or hyphenated words ("Psy-Trance", "Psytrance"). Roll up keeps the DJ's most used spelling, as today.
- **Not a known genre.** A Show tab on the Tags page lists genres the table doesn't know, each with the nearest known genre when one is close ("Deep Huose → Deep House"), and none for placeholders ("Other", "Unknown", "Misc"). Fix gives the listed or ticked genres their suggestion.
- **Combined genres.** A Show tab lists genres that hold several ("House / Techno", "Disco, Funk"). Split keeps the first as the genre; the others become tags in a tag group the DJ picks on the page, or are dropped when none is picked.
- **Parent genres in the Genre filter.** The Genre filter's list groups sub-genres under their parent (House › Deep House, Tech House); picking a parent shows every track under it. A genre the table doesn't know is listed on its own.
- All of it changes only what the DJ accepts on the Tags page, is undone by the page's Undo, and writes genres to the files' tags as merges do today.

## Out of scope

- A map of genres or sorting by sound.
- Genres guessed from the audio.
- Editing the table in the app, or fetching a newer one online.
- Parents and the known-genre check for the DJ's own tag groups.

## Capabilities

### Modified Capabilities

- `library-health`: genre twins by meaning, Not known and Combined tabs on the Tags page
- `library-search`: the Genre filter groups sub-genres under parent genres

## Impact

- New `crates/library/src/genres.rs` with `genres.txt` (the table, built into the app); `NOTICE` credits beets.
- `crates/app/src/browser/tag_health.rs`, `cleanup.rs`, `filters.rs`; `crates/app/ui/library_health.slint`, `library_state.slint` and the filter list.
- No new dependency, no database change, no network use.
