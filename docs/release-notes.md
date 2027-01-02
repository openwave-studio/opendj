## Highlights

![openDJ 0.9.9](https://raw.githubusercontent.com/openwave-studio/opendj/main/docs/screenshot.jpg)

- 🌎 **openDJ in Spanish and Brazilian Portuguese (beta)**: pick a language in Settings › Appearance › Theme; the guide's main pages are in Spanish too.
- 🎛️ **Effects on one stem, and Trails**: put an effect on only the vocal, melody, bass or drums, and let echo and reverb tails ring on after you cut the fader.
- 4️⃣ **New 4-Deck layouts**: cleaner 4-Deck strips, plus 4-Deck Compact and 4-Deck Grid.

[Download](https://opendj.app/download/) · [Discord](https://discord.gg/Q628RYTCy) · [Full notes below](#whats-new)

---

**This is a release candidate for 0.9.9.** It is here so the changes below get tried on more computers and controllers before the release. openDJ 0.9.8 doesn't offer it as an update; download it from this page. When 0.9.9 comes out, this build offers it by itself. Please report what you find on [GitHub](https://github.com/openwave-studio/opendj/issues) or [Discord](https://discord.gg/Q628RYTCy).

openDJ 0.9.9 is another test release on the way to 1.0. The app speaks Spanish and Brazilian Portuguese, effects can work on a single stem and ring on after a fader cut, and 4-Deck gets two new layouts. Key detection is new, beat grids handle pickups and odd meters, high-quality stems run much faster on computers without a strong graphics card, and skins can change backgrounds, frames, button faces and where a deck's parts sit.

## What's new

**Languages**

- **Spanish and Brazilian Portuguese (beta)**: Settings › Appearance › Theme › Language switches the whole app: screens, Settings, menus, the tour, errors and the library. DJ words such as CUE, SYNC and BPM stay as DJs say them. Corrections are welcome in the translation issues on GitHub.
- **Guide in Spanish**: Decks, Loops, Your library, Music and Install at opendj.app/docs/es, and Help opens them when the app is in Spanish.

**Decks and mixer**

- **4-Deck**: the strips are cleaned up, and there are two new layouts, 4-Deck Compact and 4-Deck Grid. The mouse reaches the High, Mid and Low knobs again.
- **Controller Mode**: Settings › Decks › Auto reset on load › Controller Mode. With Follow, a loaded track takes the position of your controller's gain, EQ, filter and tempo instead of resetting on screen, so a knob never feels dead after a load. Reset keeps the old behaviour.
- **Smart Cues button**: each deck's Smart Cues button acts on its own deck.
- **PLAY brake and spin-up**: Settings › Decks can make PLAY slow a deck to a stop like a turntable (0.5, 1 or 2 s) and bring it up to speed on start. Off by default; CUE and hot cues still act at once.
- **No click on stop**: pausing fades the sound out over a few milliseconds instead of cutting it.
- **Faders**: click on a fader's track to jump to that level.
- **Prep**: type a BPM, the metronome has its own group, loading always replaces the track, and beat jump sizes step up and down.
- **Blocked loads**: a shorter alert when a playing deck refuses a load; the deck badge keeps its color when selected.
- **Sync**: a seek made in the same instant as beat sync snapping in is no longer lost.

**Effects**

- **Effects on one stem**: FX slots on Vocal, Melody, Bass or Drums, so an echo can catch only the voice.
- **Trails**: effect units can sit after the fader, so their tails ring on after you cut it.

**Beat grids and keys**

- **New key detection**: a new small neural detector, Compact, is the default, and reading the audio for it is faster. Tracks already analysed get their key detected again once.
- **Pickups**: a grid starts after a pickup instead of on it, and the beat lines before the first beat are dimmed (Settings › Appearance › Waveform).
- **Odd meters**: openDJ measures a track's meter and counts bars in 3/4, 6/8 and others.
- **Tighter grids**: beat phase is measured at 200 frames a second with a kick guard.
- **Energy and Set Stage**: two new library columns, energy from 1 to 10 and the part of a set a track suits.
- **Phrases**: sections are found from where the music really changes (harmony, level and kick), so phrase marks and Automix's mix points land on the section changes more often.

**Stems**

- **High-quality stems without a strong graphics card**: on the CPU, HTDemucs now runs as an ONNX model: about twice as fast as the music plays in our test, where it took twelve times the track's length before.
- **Muted stems stay silent**: a separation error no longer leaves faint noise while stems are muted.
- **Analyze All** uses half the cores for beat detection, leaves the longest files for last, skips recordings over 30 minutes and shows the time left.

**Library**

- **Library Health**: flags re-encoded files (fake lossless, upscaled MP3s), cleans download-site tags, can rename files, and no longer freezes the window while it looks for duplicates in a big library.
- **Genres**: a genre table on the Tags page finds genre twins by meaning, with Not known and Combined tabs, and `family:=` searches or filters by main genre.
- **Relink review**: the words a missing track shares with the file found are colored.
- **Backups**: a backup made on Windows restores on Mac or Linux and the other way round.
- **Mixxx 2.6**: its search terms, rating and grid lock controls, and Lancelot keys.
- **Lyrics**: Transcribe shows for tracks with no lyrics.
- **Settings**: folder arrows open the folder itself.
- **Covers**: a cover openDJ finds by itself never replaces the artwork a file already has.
- **Pioneer USB export**: writing a stick with hundreds of playlists is about ten times faster.

**Skins**

- **Backgrounds and logos**: a skin can set a background picture and a logo, shown in empty jogs; both are in Adjust skin.
- **Frames and button faces**: skins can draw panel frames, button faces and control faces that follow the color scheme, and a window outline on macOS.
- **Deck canvas**: a skin can place a deck's parts on a background of its own.
- The gallery and `opendj skin validate` show all of these.

**Instruments, Jam and Session**

- **MPE**: per-note bend, slide and pressure reach CLAP and VST3 plug-ins, with an MPE switch on the instrument's device card.
- **Session**: launch quantize offers Live's whole list, racks show the devices in them, a Session track's plug-in presets show on its deck face, and devices drop anywhere on a track or on empty space for a new track.
- Fixed: a key's release goes where its note went, and a quick tap through MIDI effects ends after it starts.

**openDJ Studio (preview)**

- **Ableton Live set export**: export a set as a `.als`, treat lists as mixes, and record into the Arrangement.
- **Collect All and Save**, and export of stems and formats.
- **Crash recovery** for unsaved sets, first steps of **delay compensation**, and a loopback latency check.
- `opendj plugins check` tests your plug-ins from the command line.

**Controllers**

- **New (Beta)**: Roland DJ-707M and M-Audio Torq Xponent.
- **DDJ-FLX4**: matched to AlphaTheta's official MIDI list (SHIFT LEDs, Beat FX routing, 14-bit LEVEL/DEPTH, deck 2 meter).
- **DDJ-400**: the platter lets go promptly after scratching, and a mode button shows its pad page on screen.
- **Mapping spec 2.1**: repeat, encoder acceleration, velocity, pressure and curves; beat-synced blink, wait in scripts and MIDI clock to controllers; pixel screens.
- Fixes from Mixxx 2.6 in the controller scripts that came from Mixxx.
- **DVS (preview)**: mixer presets and a Timecode vinyl guide page.

**Waveforms and speed**

- **Lighter drawing**: deck waveforms are sent to the graphics card in one batch, and the window redraws only the controls that changed instead of everything on each meter move.
- **Less work in the background**: openDJ checks the inbox folder, controller mapping files and the network address far less often, which frees about a third of a processor core while it runs.
- **Library Health**: its numbers are counted only while it is on screen, in one pass, and file dates are read in the background, so a big library no longer slows the window.
- **Steadier frame pace**: when the window is paced to 60 frames a second it no longer draws at every refresh of a faster display, and blinking marks don't force extra redraws.

**Windows**

- **ASIO**: if a driver brought openDJ down as it opened, the next start uses the system's output and says so, instead of crashing again.

**macOS**

- Releases are signed as before; nightlies say which build they are in About openDJ.

**Linux**

- Clicks no longer move the window after a window move on Wayland.
- Transcribing lyrics works on older processors (whisper.cpp is built for a generic CPU).

**Phone remote and iPad**

- **Session page** in the phone and iPad remote.
- **openDJ Mobile (in development)**: a first-run welcome and Settings page, playing without a controller, and AUv3 plug-ins on iOS.

**Website and install**

- A new home page in the splash screen's look, a one-file AI brief for writing controller mappings, and Bespoke Synth in the open-source apps directory.
- The splash screen stays up long enough to read.

**Thanks** to everyone who sent code for this release: HectarPeitar, zfgf11, kubamus, dmitrii-galantsev, Zacxxx and parthkhxndelwal, and to everyone who reported bugs and tested nightlies.

## Install

**macOS** (Apple Silicon and Intel, macOS 11 or newer): if you have 0.3.0 or newer, openDJ offers this update itself when it starts. Otherwise download `openDJ-…-macos.zip`, unzip it and move openDJ to Applications.

**Windows** (preview; 64-bit Windows 10 and 11):

- `openDJ-…-windows-x64-setup.exe`: installs for your user, no administrator needed, and updates itself from now on.
- `opendj-…-windows-x64.zip`: portable. Unzip anywhere and run `openDJ.exe`.

The Windows build is signed with a test certificate only for now, so on first run SmartScreen still says "Windows protected your PC": click More info, then Run anyway. ASIO drivers show next to Windows Audio devices in Settings › Audio. Windows on ARM runs it through emulation.

**Linux** (x86_64, or ARM64 as an experiment, glibc 2.36 or newer, e.g. Debian 12+, Ubuntu 24.04+, Mint 22+, Fedora 37+):

- `opendj_…_amd64.deb` (Ubuntu, Debian, Mint, Pop!_OS) or `opendj-…x86_64.rpm` (Fedora, openSUSE): open it to install with your software centre, or run `sudo apt install ./opendj_…_amd64.deb` / `sudo dnf install ./opendj-…x86_64.rpm`. openDJ then shows up with your other apps, Traktor Kontrol controllers work without extra setup, and when a new version is out openDJ offers the new package.
- `openDJ-…-x86_64.AppImage`: make it executable (`chmod +x`) and run it. AppImages from 0.3.0 on update themselves.
- `opendj-…-linux-x86_64.tar.gz`: unpack anywhere and run `bin/opendj`.

On an ARM64 computer, take the same files with `arm64` or `aarch64` in place of `amd64` or `x86_64`. openDJ needs PipeWire or ALSA and a Vulkan driver, which most desktops already have.

Add your music folders in Settings › Library, or let the guided tour do it the first time openDJ starts. MIDI controllers that Mixxx supports load their mapping when plugged in.

## Known limits

- Windows is a preview: not yet signed with a trusted certificate, and less tested than macOS and Linux.
- Streaming services are browse only, except rows a playing add-on loads. Buying from stores opens the store's page; openDJ doesn't check out for you.
- Automix uses decks 1 and 2 only.
- Controllers marked Beta, including the Reloop, DDJ-1000 and Komplete Kontrol M32 mappings, haven't all been tried on the hardware yet. The S5 and S8 mappings are partial, and the FLX10 jog screens need a tester.
- Plugins: their latency isn't compensated. On Linux, plugin windows need X11 (XWayland on Wayland).
- Pure Data patches are experimental.
- The phone remote works on your local network only.
- Broadcasting: Icecast and Shoutcast only for now. Twitch, YouTube and Mixcloud Live streaming come later.
- USB export for Pioneer and Engine DJ players is experimental.
- Room EQ has no Isolator or booth EQ knobs yet.
- One Remix deck at a time.
- openDJ Studio is a preview.
- Spanish and Brazilian Portuguese are new: some lines may still be in English or read oddly.
- DVS (timecode vinyl) is a preview: it decodes every Serato, Traktor and MixVibes timecode, but has only been tried with test recordings so far.
- Skins are new: the skin format may still change before 1.0.
