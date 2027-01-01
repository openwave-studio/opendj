# Tasks

Revised 2027-01-01: built on code taken from FreeDJ-3000 (GPL-2.0-or-later) instead of a new codec; DJM fader start dropped; Link Export added as a gated last step. One PR per section.

## 1. Test rig and Watch

- [ ] 1.1 `crates/prodjlink` (opendj-prodjlink): FreeDJ-3000's packet codec and dbserver client copied at the pinned commit with their tests and notices; its engine snapshot type replaced by ours; `NOTICE` and About credits
- [ ] 1.2 Deckbench integration test harness on Linux (pinned release, started and stopped by the test), run in CI
- [ ] 1.3 Watch: passive listener bound per interface; players list with model, number, play state, tempo, master, on air, loaded track; dbserver metadata queries with backoff when refused
- [ ] 1.4 Events: tempo master beats to OSC `/beat`, `/prodjlink/N/...` events, now-playing feed option, History rows for tracks played on players
- [ ] 1.5 app: Settings › Controllers › Pro DJ Link (switch, interface, number, players list, Beta label, a line about the system's network permission prompt); `[ProDjLink]` controls; regenerate supported-controls.txt
- [ ] 1.6 On macOS: watch FreeDJ-3000 (Mac or iPad) playing on the same network

## 2. Follow

- [ ] 2.1 Join as a virtual player: number claim (auto 5 and up, 1 to 4 by hand, give way when defended), keep-alives, status every 200 ms unicast to peers
- [ ] 2.2 engine: `LeaderSource::ProDjLink`; tempo, beat and bar from the master's beats and status through the lock-free leader path, smoothed as MIDI clock in is
- [ ] 2.3 app: Pro DJ Link in the MASTER panel leader choice; Deckbench test of a tempo change and bar alignment
- [ ] 2.4 On macOS: a deck follows FreeDJ-3000 through a tempo change

## 3. Lead

Starts once 2.3 passes in CI.

- [ ] 3.1 Tempo master hand-off both ways (request, accept, successor in 0x9f, 3 s cancel), sync commands obeyed, beats sent while master
- [ ] 3.2 Lead allowed setting; Deckbench scenarios for take, give back, stopped master and refusal
- [ ] 3.3 On macOS: take master from FreeDJ-3000 and hand it back, with never two masters shown

## 4. Show tools

- [ ] 4.1 dbserver (copied from FreeDJ-3000) answers for openDJ's own decks: title, artist, album, BPM, key, duration, artwork, beat grid; unknown requests answered without an error
- [ ] 4.2 Absolute position packets for each playing deck
- [ ] 4.3 Deckbench and Beat Link Trigger checks of the metadata

## 5. Docs

- [ ] 5.1 User guide: Pro DJ Link page (what it does, setup, player numbers, network permission prompts, Beta, troubleshooting)

## 6. Link Export

Gate: not started until add-pioneer-usb-export tasks 3.1 and 3.2 are ticked (an openDJ stick plays on a real player).

- [ ] 6.1 Served medium: the USB export's database and analysis files built into a cache folder for the shared lists; audio served in place
- [ ] 6.2 NFS v2 server (copied from FreeDJ-3000) and dbserver menus over the shared lists: artist, album, track, key, playlist, history
- [ ] 6.3 app: Share library switch and which lists to share; players that loaded a track shown in the players list
- [ ] 6.4 Loopback test that reads a track, its grid, cues and waveform back from the served medium
- [ ] 6.5 On hardware: a CDJ or XDJ browses openDJ, loads a track and plays it with grid, cues and waveform
- [ ] 6.6 User guide: Link Export section

## Workflow follow-up

- Archive the change once its last PR is merged, so the main specs take its requirements.
