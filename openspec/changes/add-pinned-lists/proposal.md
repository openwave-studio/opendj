# Proposal

Planned for: **v0.9.9 · More test releases before 1.0** (a user request, 2026-12-30)

## Why

The library tree is one long list: All Tracks, then Crates, Playlists and Imported, each with its folders. The lists a DJ uses all night sit at different depths of it, so reaching one means opening headings and folders and scrolling, again and again. A tester who came from another DJ app, where a row of favourite lists stays at the top of the library, asked for the same: chosen playlists, crates and folders kept at hand.

## What Changes

- A **Pinned** heading in the library tree, between All Tracks and Crates. It is there only while something is pinned, and it folds like the other headings.
- Any crate, playlist, smart playlist or folder can be pinned, the DJ's own or an imported one: **Pin** on its right-click menu, or a drag onto the Pinned heading. A pinned row is the same list, shown a second time: it keeps its place in the tree, and selecting, renaming, deleting or dropping tracks on either row is one and the same.
- A pinned folder opens in place under Pinned, with its lists and folders inside it.
- Pins keep the order the DJ gives them: a pinned row dragged above or below another pinned row moves there. New pins go last.
- **Unpin** on the menu of a pinned row (and of the list's own row), and **Show in Tree** on a pinned row, which selects the list where it lives with the folders above it open.
- A list that is deleted leaves Pinned with it.

## Capabilities

### Modified Capabilities

- `track-browser`: Tree

## Out of Scope

- Pins in the side panel's Lists picker (left for later, by the requester's choice).
- Keyboard and controller actions that open pin 1 to 8.
- Pinning tracks, streaming services' playlists, History sessions or Files folders (Files has its own Pin to top).

## Impact

app `browser/tree.rs` (the Pinned heading and its rows are a second showing of the tree's own nodes, so nothing that reads the tree sees a list twice), new `browser/pins.rs` (pin, unpin, order, Show in Tree), `settings.rs` (`pinned_lists`, the lists' ids in order, carried by backups with the other settings), ui `library_tree.slint` and `library_state.slint` (menu lines, no + on the heading). User guide: Browser.
