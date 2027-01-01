# Tasks

Revised 2027-01-01: built on code taken from FreeDJ-3000 (GPL-2.0-or-later) instead of a new codec; DJM fader start dropped; Link Export added as a gated last step. One PR per section unless a section says otherwise.

## 1. Copied code, test rig and Watch

Four PRs: 1.1, then 1.2, then 1.3 to 1.5, then 1.6.

- [ ] 1.1 `crates/prodjlink` (opendj-prodjlink), the copy alone: FreeDJ-3000's packet codec, XDJ status template and dbserver client at the pinned commit with their tests; SPDX, copyright and source lines added to each file; its engine snapshot type replaced by ours; the emulated CDJ-3000 template and its tests left out; `NOTICE` paragraph and About credits; an optional `pro-dj-link` feature of the app, off in `lite`, not linked by the tablet app
- [ ] 1.2 Deckbench integration test harness on Linux (pinned by commit hash, started and stopped by the test), run in CI; a loopback bind-and-receive socket test on the macOS and Windows runners
- [ ] 1.3 Network loop: interfaces, MAC address and shared-port sockets per system (`if-addrs`, `socket2`); join as a virtual player: number claim (auto 5 and up, 1 to 4 by hand, give way when defended), keep-alives, status every 200 ms unicast to peers; Listen only sends nothing
- [ ] 1.4 Watch: players list with model, number, play state, tempo, master, on air (from a DJM too), loaded track; dbserver metadata queries with backoff when refused; in Listen only, who is there, beats and tempo
- [ ] 1.5 app: Settings › Controllers › Pro DJ Link (switch, Listen only, interface, number, players list, Beta label, a line about the system's network permission prompt); `[ProDjLink]` controls; regenerate supported-controls.txt
- [ ] 1.6 Events: tempo master beats to OSC `/beat`, `/prodjlink/N/...` events, now-playing feed option
- [ ] 1.7 On macOS: watch FreeDJ-3000 (Mac or iPad) playing on the same network

## 2. Follow

- [ ] 2.1 `crates/prodjlink`: leader smoothing (tempo from the master's status, phase from its beat packets, last tempo kept when no master), tested without the engine
- [ ] 2.2 engine: `LeaderSource::ProDjLink` with its own snapshot slot read from atomics as MIDI clock in's is; `sync_leader_source` up to 3
- [ ] 2.3 app: Pro DJ Link in the MASTER panel leader choice; Deckbench test of a tempo change and bar alignment
- [ ] 2.4 On macOS: a deck follows FreeDJ-3000 through a tempo change

## 3. Lead

Starts once 2.3 passes in CI.

- [ ] 3.1 Tempo master hand-off both ways (request, accept, successor in 0x9f, 3 s cancel), sync commands obeyed, beats sent while master
- [ ] 3.2 Lead allowed setting; Deckbench scenarios for take, give back, stopped master and refusal
- [ ] 3.3 On macOS: take master from FreeDJ-3000 and hand it back, with never two masters shown

## 4. Show tools

- [ ] 4.1 dbserver (copied from FreeDJ-3000) answers for openDJ's own decks: title, artist, album, BPM, key, duration, artwork, beat grid; unknown requests answered without an error
- [ ] 4.2 Deckbench and Beat Link Trigger checks of the metadata

## 5. Docs

- [ ] 5.1 User guide: Pro DJ Link page (what it does, setup, player numbers, network permission and firewall prompts on macOS, Windows and Linux, Beta, troubleshooting)

## 6. Link Export

Gate: not started until add-pioneer-usb-export tasks 3.1 and 3.2 are ticked (an openDJ stick plays on a real player).

- [ ] 6.1 Ports and identity settled from captures and a real player (design.md): the port that works without privilege on each system, what the announce says openDJ is, and the maintainer's OK if it must announce as rekordbox
- [ ] 6.2 Served medium: the USB export's database and analysis files built into a cache folder for the shared lists; audio served in place
- [ ] 6.3 NFS v2 server (copied from FreeDJ-3000, with the client its tests drive) and dbserver menus over the shared lists: artist, album, track, key, playlist, history; bound to the chosen interface, read-only, its subnet only
- [ ] 6.4 app: Share library switch and which lists to share; players that loaded a track shown in the players list
- [ ] 6.5 Loopback test that reads a track, its grid, cues and waveform back from the served medium
- [ ] 6.6 On hardware: a CDJ or XDJ browses openDJ, loads a track and plays it with grid, cues and waveform
- [ ] 6.7 User guide: Link Export section

## Workflow follow-up

- Archive the change once its last PR is merged, so the main specs take its requirements.
