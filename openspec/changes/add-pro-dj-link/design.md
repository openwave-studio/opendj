# Design

## Protocol pieces used

| Port | Packet | openDJ |
| --- | --- | --- |
| UDP 50000 | keep-alive (0x06), number claim | Sent while joined (Follow, Lead, show tools); not in Watch |
| UDP 50002 | CDJ status (0x0a), every 200 ms, unicast to each peer | Read always; sent while joined |
| UDP 50001 | beat (0x28); master takeover request (0x26) and response (0x27); sync commands (0x2a) | Read always; hand-off and beats sent in Lead |
| TCP 12523, then the advertised port | dbserver | Queried in Watch for players' tracks; answered for openDJ's own decks (show tools) |
| UDP 50002 from a DJM | mixer status: on air | Read |
| UDP 50002 | absolute position (CDJ-3000 style, every 30 ms) | Sent per playing deck for show tools |
| UDP portmap (111), then the mountd v1 and NFS v2 ports it names; UTF-16LE names | a player reading a track's file | Served in Link Export only |

Layouts follow djl-analysis and Beat Link; nothing is copied from either. The codec is FreeDJ-3000's (see Code taken from FreeDJ-3000).

## Facts from real units (Deckbench notes) to honour

- Status needs the header after the name (0x1f-0x24 with the length that follows), the master-valid word 0x90 = 0x8000, flag bits 7 and 2 always set, and byte 0xb6 = 1.
- A unit sends its status to a player's own address, so the listener binds to that address, not to any address.
- BPM (0x92) is the track's; pitch (0x8c, 0x100000 = none) is the change. Tempo heard = BPM × pitch.
- A unit answers a takeover request and names the requester in 0x9f only if the requester's status says it is synced; cancel after 3 s and log it.
- Requests can be 0x28 bytes; don't drop packets shorter than a status.
- Old players (NXS2, XDJ-1000MK2) answer dbserver and NFS only to numbers 1 to 4. openDJ uses 5 and above, so Watch may get no metadata from them; show the track id then, not an error.

## Player number

Auto picks the lowest free number from 5 upward after listening 5 s (CDJ-3000 networks use 1 to 6, so 7 and above when 5 and 6 are taken). Auto never takes 1 to 4: they belong to the players. The DJ can set a number from 1 to 4 by hand, because NXS2-era players answer dbserver and NFS only to those numbers and only load from them; openDJ then claims it the way a player does (three claim stages) and gives way if another device defends it. Watch sends nothing and needs no number.

## Code taken from FreeDJ-3000

Source: github.com/audiodestrukt/freedj-3000, GPL-2.0-or-later (README and workspace `license`), pinned at commit 3aefaf9 (2027-01-01). Copied into `crates/prodjlink/src/` as modules, each file keeping its header plus a line naming the source and commit; `NOTICE` lists them. After the copy the code is openDJ's to maintain: upstream is checked for fixes before each step, not tracked.

| Their file | Lines | Tests | Taken as | Step |
| --- | --- | --- | --- | --- |
| `crates/link/src/prodj.rs` (+ the two status templates) | about 1,370 | 67 in the crate, some pinned to XDJ-1000MK2 captures | `codec`: every packet built and parsed. Its one tie to their engine, `opendeck_types::EngineSnapshot`, is replaced by a plain struct of ours. | 1 to 3 |
| `crates/dbserver/src/lib.rs` | 734 | 28 across the crate | `dbclient`: track details from a player | 1 |
| `crates/dbserver/src/server.rs` | 1,137 | as above | `dbserver`: answers for our decks, then for the library | 4, 6 |
| `crates/nfs/src/server.rs` | 540 | 7 across the crate | `nfs`: read-only NFS v2 over UDP, one export | 6 |

Not taken: `crates/app/src/prodj.rs` (their network loop, 3,811 lines, tied to their app: a reference for timings and the hand-off), `crates/mediaserver` (depends on their decoder and analysis; ours serves `crates/export` output), `crates/rekordbox` (we have `rbox`), and `lanhid*` (a CDJ-3000 as a control surface, which logs in to the player as rekordbox).

No new crates.io dependency is needed for steps 1 to 4: the copied code uses only `log`, `anyhow` and `thiserror`. No tokio; blocking sockets on the Pro DJ Link thread, as the OSC and remote servers do.

The earlier candidates stay out: `prolink` is GPL-3.0-only, which would move the app to GPL-3; `prodjlink-rs` (MIT) has no hand-off or serving.

## Link Export

The served medium is the tree `crates/export` writes for a stick (`PIONEER/rekordbox/export.pdb`, `exportLibrary.db`, `USBANLZ`, artwork), built into a cache folder for the lists the DJ chose to share, plus the audio files served from where they are through an overlay, so nothing is copied. dbserver answers menus from the library database (artist, album, track, key, playlist, history, as FreeDJ-3000's server does); NFS serves the files. Players see openDJ the way they see a linked rekordbox or another player's USB. Off unless Share library is on.

## Threads

One Pro DJ Link thread owns the UDP sockets and timers; the dbserver and NFS servers take a thread each only while joined or sharing. The audio thread reads one leader snapshot (tempo, beat, bar, a monotonic time stamp) through the path Link and MIDI clock in use, and publishes each deck's state through the existing snapshot the UI reads. No lock, allocation or socket call on the audio thread.

## Testing

- Unit tests: the copied crates' tests come with them (captures from a real XDJ-1000MK2 and from prolink-cpp's virtual CDJ); openDJ adds fixtures from Deckbench output.
- Integration (Linux CI, `test` job or a separate job): start a pinned Deckbench release with `--numbers 2,3 --on`, then check Watch sees both, Follow tracks a tempo change within two beats with bars aligned, Lead takes and returns the master with Deckbench's scenario expectations, and the dbserver answers Deckbench's metadata request. Deckbench needs only Python 3.8+.
- macOS: Deckbench needs a bridge interface rather than loopback there, so CI covers Linux; macOS is checked by hand.
- By hand without Pioneer gear: FreeDJ-3000 (a Mac build, or OpenDeck DJ on an iPad) on the same network as a player to watch, follow, take master from and hand it back to. FreeDJ-3000's own Deckbench suite (`tools/deckbench/suite.py`: sync, follow, master, lead, trackinfo, waveform) is the model for ours; its `trackinfo` check is a known failure on Deckbench's side (12 arguments read of a CDJ-3000's 16).
- Hardware: Beta until a user confirms Follow and Lead on CDJs. FreeDJ-3000 reports its sync and master features on a real XDJ-1000MK2 and an emulated CDJ-3000; no physical CDJ-3000 or DJM.
- Link Export: Deckbench has no NFS client, so CI reads the served medium back with FreeDJ-3000's client side as a dev-only test helper or with our own reader over loopback; a real player is the acceptance test.
