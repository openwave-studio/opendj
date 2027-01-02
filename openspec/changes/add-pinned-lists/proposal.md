# Proposal

Planned for: **v0.9.9 · More test releases before 1.0** (a user request, 2026-12-30, issue #1976)

## Why

The library tree is one long list: All Tracks, then Crates, Playlists and Imported, each with its folders. The lists a DJ uses all night sit at different depths of it, so reaching one means opening headings and folders and scrolling, again and again. A tester who came from another DJ app, where a row of favourite lists stays at the top of the library, asked for the same: chosen playlists, crates and folders kept at hand.

## What Changes

- A **Pinned** heading in the library tree, between All Tracks and Crates. It is there only while something is pinned, and it folds like the other headings.
- Any crate, playlist, smart playlist or folder can be pinned, the DJ's own or an imported one: **Pin** on its right-click menu, or a drag onto the Pinned heading. A pinned row is the same list, shown a second time: it keeps its place in the tree, and selecting, renaming, deleting or dropping tracks on either row is one and the same. An imported list pins from its menu.
- A pinned folder opens in place under Pinned, with its lists and folders inside it.
- Pins keep the order the DJ gives them: a pinned row dragged above or below another pinned row moves there. New pins go last. A list dropped on a pinned row is pinned beside it and never moved into it, so ordering pins can't refile a list by a slip; the rows inside an open pinned folder take ordinary moves.
- The Pinned heading, selected, lists the tracks of every pinned list.
- **Unpin** on the menu of a pinned row (and of the list's own row), and **Show in Tree** on a pinned row, which selects the list where it lives with the folders above it open.
- A list that is deleted leaves Pinned with it. An imported list stays pinned when its app is imported again, found by its place in that app's folders.

## Capabilities

### Modified Capabilities

- `track-browser`: Tree

## Out of Scope

- Pins in the side panel's Lists picker (left for later, by the requester's choice).
- Keyboard and controller actions that open pin 1 to 8.
- Pinning tracks, streaming services' playlists, History sessions or Files folders (Files has its own Pin to top).

## Impact

app `browser/tree.rs` (the Pinned heading and its rows are a second showing of the tree's own nodes, so nothing that reads the tree sees a list twice), new `browser/pins.rs` (pin, unpin, order, Show in Tree), library `pins.rs` and a `pinned_lists` table (list id and position, gone with the list by `ON DELETE CASCADE`, schema version 16; in the library rather than the settings because list ids are reused after a delete and the library can be restored or changed without the settings), `import_lists` (pins of an import carried over its lists being made again), `settings.rs` (`pinned_closed`), ui `library_tree.slint` and `library_state.slint` (menu lines, no + on the heading). User guide: Browser.
