# Design

## Protocol pieces used

| Port | Packet | openDJ |
| --- | --- | --- |
| UDP 50000 | keep-alive (0x06), number claim | Sent while joined; not in Listen only |
| UDP 50002 | CDJ status (0x0a), every 200 ms, unicast to each peer | Read always; sent while joined |
| UDP 50001 | beat (0x28); master takeover request (0x26) and response (0x27); sync commands (0x2a) | Read always; hand-off and beats sent in Lead |
| TCP 12523, then the advertised port | dbserver | Queried while joined for players' tracks; answered for openDJ's own decks (show tools) |
| UDP 50002 from a DJM | mixer status: on air | Read |
| UDP portmap (111), then the mountd v1 and NFS v2 ports it names; UTF-16LE names | a player reading a track's file | Served in Link Export only |

Layouts follow djl-analysis and Beat Link; nothing is copied from either. The codec is FreeDJ-3000's (see Code taken from FreeDJ-3000).

## Facts from real units (Deckbench notes) to honour

- Status needs the header after the name (0x1f-0x24 with the length that follows), the master-valid word 0x90 = 0x8000, flag bits 7 and 2 always set, and byte 0xb6 = 1.
- A unit sends its status only to devices that have joined (claimed a number and send keep-alives), and to that device's own address. So Watch joins; Listen only gets keep-alives and beats, which are broadcast. See Sockets.
- BPM (0x92) is the track's; pitch (0x8c, 0x100000 = none) is the change. Tempo heard = BPM × pitch.
- A unit answers a takeover request and names the requester in 0x9f only if the requester's status says it is synced; cancel after 3 s and log it.
- Requests can be 0x28 bytes; don't drop packets shorter than a status.
- Old players (NXS2, XDJ-1000MK2) answer dbserver and NFS only to numbers 1 to 4. openDJ uses 5 and above, so Watch may get no metadata from them; show the track id then, not an error.

## Player number

Auto picks the lowest free number from 5 upward after listening 5 s (CDJ-3000 networks use 1 to 6, so 7 and above when 5 and 6 are taken). Auto never takes 1 to 4: they belong to the players. The DJ can set a number from 1 to 4 by hand, because NXS2-era players answer dbserver and NFS only to those numbers and only load from them; openDJ then claims it the way a player does (three claim stages) and gives way if another device defends it. Listen only sends nothing and needs no number.

## Code taken from FreeDJ-3000

Source: github.com/audiodestrukt/freedj-3000, GPL-2.0-or-later (README and workspace `license`), pinned at commit 3aefaf9 (2027-01-01). Copied into `crates/prodjlink/src/` as modules, each file keeping its header plus a line naming the source and commit; `NOTICE` lists them. After the copy the code is openDJ's to maintain: upstream is checked for fixes before each step, not tracked.

| Their file | Lines | Tests | Taken as | Step |
| --- | --- | --- | --- | --- |
| `crates/link/src/prodj.rs` and `status_template.rs` | 1,300 | 22 | `codec`: every packet built and parsed | 1 to 3 |
| `crates/dbserver/src/lib.rs` | 734 | 7 | `dbclient`: track details from a player | 1 |
| `crates/dbserver/src/server.rs` | 1,137 | 21 | `dbserver`: answers for our decks, then for the library | 4, 6 |
| `crates/nfs/src/server.rs` and `lib.rs` (the client its tests drive, and the portmap constants) | 1,052 | 5 | `nfs`: read-only NFS v2 over UDP, one export | 6 |

Work the copy needs, none of it a one-line swap:

- `opendeck_types::EngineSnapshot` is in the signatures of `build_beat` and `parse_packet` and in the tests; it is replaced by a plain struct of ours.
- `nfs/src/server.rs` calls `opendeck_net` (interfaces, send buffer) and `opendeck_types::time`; those calls move to our own helpers. Its tests need `tempfile` (dev only).
- The files carry no copyright or SPDX line. Each copied file gets `SPDX-License-Identifier: GPL-2.0-or-later`, `Copyright (C) OpenDeck contributors` (the authors named in their workspace manifest), and the source URL and commit.
- The first PR is the copy alone, so it can be compared with upstream line by line.

Captured bytes: `status_template.rs` is a status packet captured on the wire from a real XDJ-1000MK2, the kind of fixture Beat Link's tests use, and is taken. `status_template_cdj3000.rs` and the tests pinned to it are 860 bytes sent by Pioneer's CDJ-3000 firmware running in an emulator; they are **not** taken, since running the emulator needs a firmware image. The test that reads `testdata/cdj3000_master_status.bin` is left out with them. `build_status_cdj3000` and the other functions in `prodj.rs` that use that template are removed in the copy. CDJ-3000 style status and absolute position packets wait for a capture from a physical player.

Not taken: `crates/app/src/prodj.rs` (their network loop, 3,811 lines, tied to their app: a reference for timings and the hand-off), `crates/mediaserver` (depends on their decoder and analysis; ours serves `crates/export` output), `crates/rekordbox` (we have `rbox`), `status_template_cdj3000.rs`, and `lanhid*` (a CDJ-3000 as a control surface, which logs in to the player as rekordbox).

The copied codec and dbserver use only `log`, `anyhow` and `thiserror`. Our network loop needs two more: `if-addrs` (already used by `crates/remote`) for each interface's address, netmask and broadcast address, and `socket2` (new; MIT or Apache-2.0) for shared-port binds. Keep-alive and claim packets carry the interface's MAC address, read per OS (`getifaddrs` link-level address on macOS and Linux, `GetAdaptersAddresses` on Windows) in one small module. No tokio; blocking sockets on the Pro DJ Link thread, as the OSC and remote servers do.

## Licence and builds

`NOTICE` lets openDJ's own code go through app stores because every contributor agreed to that; FreeDJ-3000's authors have not. So all copied code lives in `crates/prodjlink`, which is an optional dependency of the app behind a `pro-dj-link` feature that is on by default and off in `lite`, and is not linked by `crates/tablet`. `crates/engine` never depends on it: the engine gets a leader snapshot slot and a leader id, nothing more. `NOTICE` gains a paragraph for the copied files in task 1.1.

The earlier candidates stay out: `prolink` is GPL-3.0-only, which would move the app to GPL-3; `prodjlink-rs` (MIT) has no hand-off or serving.

## Sockets

| | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Receive unicast status and broadcast keep-alives and beats on 50000 to 50002 | Two sockets a port: one at the interface address, one at its broadcast address (as FreeDJ-3000 does) | The same | One socket a port at the interface address; a broadcast address cannot be bound |
| Share the ports with another tool on the same machine (Beat Link Trigger, task 4.3) | `SO_REUSEADDR` | `SO_REUSEPORT` | `SO_REUSEADDR` (different meaning: test it) |
| First use | ufw or firewalld may drop the ports | Local Network permission prompt | Firewall prompt |

A bind-and-receive test over loopback runs on the macOS and Windows runners without Deckbench, since Deckbench covers Linux only.

## Link Export

The served medium is the tree `crates/export` writes for a stick (`PIONEER/rekordbox/export.pdb`, `exportLibrary.db`, `USBANLZ`, artwork), built into a cache folder for the lists the DJ chose to share, plus the audio files served from where they are through an overlay, so nothing is copied. dbserver answers menus from the library database (artist, album, track, key, playlist, history, as FreeDJ-3000's server does); NFS serves the files. Off unless Share library is on. The NFS and dbserver sockets bind to the chosen interface only, serve read-only, and answer only addresses on that interface's subnet: there is no sign-in in this protocol.

### Ports and identity (to settle in task 6.1, before any other Link Export work)

A player finds the file server by asking portmap on UDP 111, a privileged port:

- Linux: needs root, `CAP_NET_BIND_SERVICE` or a sysctl; a capability does not survive an AppImage or Flatpak, and the system's `rpcbind` may hold the port.
- macOS: low ports bind without privilege only on every address at once, against the bind-to-interface rule above, and the system's own rpcbind may hold 111 (to check).
- Windows: no privilege, a firewall prompt.

FreeDJ-3000 falls back to port 50111, which is where rekordbox serves. To our knowledge, not yet verified, players ask 50111 only of a device that announces itself as rekordbox, not as a player. So Link Export may need openDJ to announce a second, rekordbox-style device beside its player. Task 6.1 settles, from captures and a real player: which port works on each system without privilege, which identity the announce carries, and whether that identity is acceptable to ship. If the answer is that it only works as rekordbox, that is a decision for the maintainer before 6.2 starts.

## Threads and the sync path

One Pro DJ Link thread owns the UDP sockets and timers; the dbserver and NFS servers take a thread each only while joined or sharing. No lock, allocation or socket call on the audio thread.

Link and MIDI clock in reach the engine's external leader by two different paths; Pro DJ Link copies the MIDI clock one: a snapshot in atomics (`ClockIn` and `BeatClock` in `crates/engine/src/clock_in.rs`) that the audio thread reads. The engine gains a second slot of that kind, a leader id, and `sync_leader_source`'s maximum goes from 2 to 3. Its time stamps are in the Link clock's microseconds, so the Pro DJ Link thread is handed that clock.

The smoothing is not MIDI clock in's: that fit expects 24 pulses a beat (a 250 ms gap resets it, 500 ms is stale), and one beat packet a beat would trip both below 120 BPM. Here tempo comes from the master's status (track BPM × pitch, every 200 ms) and phase from its beat packets (beat in bar and the time to the next beats), with constants of their own, and it lives in `crates/prodjlink` so it is tested without the engine. When the master stops being master and nobody takes over, synced decks keep the last tempo (unlike MIDI clock in, which drops the leader when stale): a CDJ network is often without a master for a moment during a hand-off.

## Testing

- Unit tests: the copied crates' tests come with them (captures from a real XDJ-1000MK2 and from prolink-cpp's virtual CDJ); openDJ adds fixtures from Deckbench output.
- Integration (Linux CI, `test` job or a separate job): start Deckbench, pinned by commit hash, with `--numbers 2,3 --on`, then check Watch sees both, Follow tracks a tempo change within two beats with bars aligned, Lead takes and returns the master with Deckbench's scenario expectations, and the dbserver answers Deckbench's metadata request. Deckbench needs only Python 3.8+.
- macOS: Deckbench needs a bridge interface rather than loopback there, so CI covers Linux; macOS is checked by hand.
- By hand without Pioneer gear: FreeDJ-3000 (a Mac build, or OpenDeck DJ on an iPad) on the same network as a player to watch, follow, take master from and hand it back to. FreeDJ-3000's own Deckbench suite (`tools/deckbench/suite.py`: sync, follow, master, lead, trackinfo, waveform) is the model for ours; its `trackinfo` check is a known failure on Deckbench's side (12 arguments read of a CDJ-3000's 16).
- Hardware: Beta until a user confirms Follow and Lead on CDJs. FreeDJ-3000 reports its sync and master features on a real XDJ-1000MK2 and an emulated CDJ-3000; no physical CDJ-3000 or DJM.
- Link Export: Deckbench has no NFS client, so CI reads the served medium back with FreeDJ-3000's client side as a dev-only test helper or with our own reader over loopback; a real player is the acceptance test.
