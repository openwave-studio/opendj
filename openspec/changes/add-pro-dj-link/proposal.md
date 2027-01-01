# Proposal

Planned for: **v0.9** (2026-11-13, a user request after a Pro DJ Link review; issue #674)

## Why

Pro DJ Link is the Ethernet protocol that ties Pioneer (AlphaTheta) CDJs, XDJs and DJM mixers together. Clubs run it everywhere: players sync beats over it, rekordbox serves tracks over it, and show tools (PRO DJ LINK Bridge, ShowKontrol, Beat Link Trigger, SoundSwitch, lighting desks, VJ apps) listen to it to follow the decks. No mainstream DJ app besides rekordbox joins it. A laptop running openDJ in a b2b with CDJs, or openDJ's Groove Box and instruments played next to them, today has no way to stay in time with the players except by ear.

The protocol is unpublished but well analysed ([djl-analysis](https://djl-analysis.deepsymmetry.org/)). The change was paused on 2026-11-19 to wait for open libraries to mature. Since then [FreeDJ-3000](https://github.com/audiodestrukt/freedj-3000) (OpenDeck, Rust, GPL-2.0-or-later like openDJ) has implemented the whole protocol as a player: number claim, status, beats, sync both ways, master hand-off, dbserver as client and server, and serving its library to a CDJ-3000 over NFS, with tests pinned to captures from a real XDJ-1000MK2. Its protocol crates are small and separate from its app, so openDJ takes them as source with their notices instead of writing the codec again (revised 2027-01-01). There is no Pioneer player to test on, but [Deckbench](https://github.com/commit-collective/deckbench) (MIT or Apache-2.0, Python with no dependencies) runs simulated CDJs and a DJM on loopback with an HTTP API, so every step here can be tested in Linux CI, and FreeDJ-3000 itself runs on a Mac or an iPad as a second "player" for checks by hand. Its notes also record what real units insist on (master-valid word, flag bit 7, unicast status, player numbers), which are the traps an implementation hits.

## What Changes

- **Settings › Controllers › Pro DJ Link**, off by default: a switch, the network interface, the player number (auto picks 5 or above; 1 to 4 by hand), Lead allowed, and a list of players and mixers found with their model, number and what they have loaded. Marked Beta.
- **Watch:** with the switch on, openDJ listens without sending anything: every CDJ's loaded track (title, artist, artwork, from its dbserver where it answers), tempo, pitch, play state, master and on-air flags, and beats. The tempo master's beats drive OSC `/beat`; each player's track drives OSC `/deck/N/track`-style events under `/prodjlink/N/...`, the now-playing feed (as an option) and History (tracks played on the players are logged as such).
- **Follow:** `[Master],sync_leader_source` gains **Pro DJ Link**. Decks with SYNC on follow the network's tempo master in tempo, beat and bar, smoothed the way MIDI clock in is. openDJ joins as a virtual player for this (status and keep-alives) so players treat it as linked, using a number they don't need.
- **Lead:** with Lead allowed, openDJ's master deck can become the network's tempo master and CDJs set to SYNC follow it. openDJ takes the role only through the hand-off the players use (request, accept, successor named in status) and hands it back the same way, so there are never two masters.
- **Show tools:** openDJ answers metadata queries for its own decks' tracks (title, artist, album, BPM, key, artwork, duration, beat grid) on a small dbserver and sends each playing deck's position, so tools that follow CDJs show openDJ's tracks too.
- **DJM:** on-air flags from a DJM mixer are read and shown in the players list.
- **Link Export (last step, behind a gate):** players browse openDJ's library over the network and load its tracks with openDJ's grids, cues, loops and waveforms, with no USB stick. It serves what the USB export writes. It is not started until a stick exported by openDJ has played on a real player (add-pioneer-usb-export tasks 3.1 and 3.2).

## Capabilities

### New Capabilities

- `pro-dj-link`: join a Pro DJ Link network as a virtual player; watch players, follow and lead the tempo master, be visible to show tools, read the DJM

### Modified Capabilities

- `sync`: the sync leader can also be the Pro DJ Link tempo master

## Out of Scope

- DJM fader start (dropped 2026-11-19: nobody to test it).
- Driving a CDJ as a control surface, and anything else that needs openDJ to log in to a player as rekordbox's performance mode does.
- Cue and grid changes written back from players, and CDJ play history read from sticks.
- Loading a track from a CDJ's USB or SD into an openDJ deck.
- Taking a player number from 1 to 4 without the DJ choosing it, or a number assigned by a mixer's channel port.
- StagelinQ (Denon), TCNet (ShowKontrol), and any bridging between protocols beyond following one leader.
- Waveforms, grids and cues read from players.

## Difficulty

**Medium for steps 1 to 4: about 10 working days, four PRs** (rig and Watch, Follow, Lead, show tools), down from the first estimate because the packet and dbserver code is taken from FreeDJ-3000 with its tests. **Large for Link Export: 2 to 3 weeks**, one or two PRs, after its gate. Watch and Follow are the same smoothing MIDI clock in already has. Lead is a small state machine but the riskiest part, because a wrong hand-off leaves two masters on a live network; Deckbench's DJS-1000 findings and its scenarios cover it. The network loop (sockets, timers, who is master) is written for openDJ's engine; FreeDJ-3000's is tied to its app and is only a reference.

## Performance

Everything runs on a Pro DJ Link thread of its own, with nothing new on the audio thread beyond reading one more leader snapshot through the lock-free path Link and MIDI clock in already use. Status goes out every 200 ms, beats once a beat; that is a few packets a second. With the switch off, no socket is opened.

## Impact

new `crates/prodjlink` (opendj-prodjlink: packet codec, dbserver client and server and, for Link Export, the NFS server, taken from FreeDJ-3000 at a pinned commit with its copyright notices; openDJ's own network loop on top), `NOTICE` and the About credits (FreeDJ-3000, Deep Symmetry's protocol analysis), export (Link Export serves its output), engine (`LeaderSource::ProDjLink`, leader snapshot), osc (events from players), remote (now-playing option), library (History rows for player tracks), app (Settings › Controllers › Pro DJ Link, leader choice), controls `[ProDjLink],enabled`, `[ProDjLink],lead`, supported-controls.txt, CI (Deckbench integration tests on Linux), user guide (Pro DJ Link page). Research: the doc "Pro DJ Link for openDJ" in the project notes.
