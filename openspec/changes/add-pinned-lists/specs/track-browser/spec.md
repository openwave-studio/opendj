## MODIFIED Requirements

### Requirement: Tree
The tree SHALL start with the stages (when set up), then All Tracks with Library Health beneath, then the DJ's playlists, folders and smart lists, imported folders, and History, each with its count.
The tree SHALL show a Pinned heading between All Tracks and Crates while at least one list is pinned. Any crate, playlist, smart playlist or folder SHALL be pinnable from its menu or by a drag onto the Pinned heading, and SHALL keep its own place in the tree. Selecting, renaming, deleting or dropping tracks on a pinned row SHALL act on the list itself. A pinned folder SHALL open in place under Pinned. Pins SHALL keep the order the DJ gives them by dragging, and be kept across restarts. A list dropped on a pinned row SHALL be pinned before or after it, never moved into it. A deleted list SHALL leave Pinned, and an imported list SHALL stay pinned when its import is made again. The Pinned heading, selected, SHALL list the tracks of every pinned list. A pinned row's menu SHALL offer Unpin and Show in Tree.

#### Scenario: Stages first
- **WHEN** triage and collection folders are set
- **THEN** the tree starts with Inbox, Triage and Collection

#### Scenario: Pin a playlist in a folder
- **WHEN** Pin is picked on the menu of playlist "Maya & Leo" inside folder "Weddings"
- **THEN** "Maya & Leo" shows under Pinned, above Crates, and still shows inside "Weddings"

#### Scenario: Pinned folder opens in place
- **WHEN** folder "Gigs 2026" is pinned and its arrow under Pinned is clicked
- **THEN** its playlists show under it, inside Pinned

#### Scenario: Put pins in order
- **WHEN** pinned row "Peak Time" is dragged to the top edge of pinned row "Balearic" and dropped
- **THEN** "Peak Time" sits above "Balearic" under Pinned, and keeps that place after a restart

#### Scenario: Deleted list
- **WHEN** a pinned playlist is deleted
- **THEN** it is gone from Pinned, and a playlist made next is not pinned

#### Scenario: Nothing pinned
- **WHEN** the last pinned list is unpinned
- **THEN** the Pinned heading is gone
