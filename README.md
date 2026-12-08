# openDJ

**Free, open-source DJ software for macOS, Linux and Windows.** Fast, easy to pick up, and built to be taken apart: add-ons, plugins, skins and scripts let you shape it into your own setup.

**[Download](https://opendj.app/download/)** · [Nightly build](https://github.com/openwave-studio/opendj/releases/tag/nightly) · [Website](https://opendj.app) · [User guide](https://opendj.app/docs/) · [Discord](https://discord.gg/Q628RYTCy) · [Discussions](https://github.com/openwave-studio/opendj/discussions)

![openDJ](docs/screenshot.jpg)

openDJ is in beta. The latest release is **v0.9.7**; v0.9.8 is next, and a nightly build comes out of `main` every night. Windows is a preview.

## What's in it

- **Decks**: two or four, with 16 hot cues, loops, slicer, slip, sync, key lock and key shift, a phrase bar, and smooth GPU waveforms. Layouts for 2-Deck, 4-Deck, Prep and Player.
- **Mixer and effects**: 3-band EQ, Color FX on the filter, a beat-locked FX bar, Remix FX, and your own CLAP, VST3 and Audio Unit plugins.
- **Stems** on every track: instant stems on load, high quality ones in the background, with a stems bar on the deck.
- **Automix** that mixes through a list for you, run from the app or from your phone.
- **Library**: your music folders with stages (Inbox, In Prep, Play Ready), crates, playlists, smart lists, tag groups, batch editing and forgiving search, plus **Library Health** to fix missing files, duplicates and poor tags.
- **Imports** from rekordbox, VirtualDJ, Traktor, Mixxx, djay Pro and the Music app with your cues, grids and lists; exports to Engine DJ USB, rekordbox XML and playlist files.
- **Jam**: play instruments, a Groove Box drum machine, the sampler, a looper, Pure Data patches and hardware synths right on the decks.
- **openDJ Studio**: a companion app for making music, with a piano roll, MIDI recording and Push 2 support. Your recorded sets open in it as arrangements.
- **Record and broadcast**: record your mix, export it for Mixcloud, or stream to Icecast and Shoutcast with a loudness meter and an OBS overlay.
- **Your way**: an accent color, light mode, keyboard shortcuts you can change, a command line and MCP server for library work, OSC, MIDI clock and Ableton Link.

See every feature on [opendj.app/features](https://opendj.app/features/).

## Controllers

Over 200 MIDI controllers work as soon as they're plugged in, through
[Mixxx](https://mixxx.org)'s controller mappings. About 80 popular ones get
extra care, each with a picture and a guide in the Controller Editor:
Pioneer DJ and AlphaTheta, Native Instruments Traktor Kontrol, Denon DJ,
Numark, Hercules, Reloop, Xone:K2 and more
([full list](https://opendj.app/gear/)). USB HID controllers work too,
including Traktor Kontrol S2 to S8, D2, F1, X1 MK3, Z1, MX2 and the Maschine
Mikro MK3. Map anything else in the Controller Editor, with a wizard and a
Map mode table. On Linux, the .deb and .rpm set up the USB permissions, or add
the udev rule that comes with the other downloads.

## Streaming services and add-ons

Spotify, TIDAL, Apple Music, SoundCloud and Mixcloud can be browsed, and
tracks you have as files play from your library. Plex, Navidrome and Jellyfin
servers play directly. Add-ons can bring in more sources; see
[Make](https://opendj.app/make/) to build your own add-on, skin or even your
own DJ app on openDJ.

## Coming next

openDJ Lite for the Mac App Store, skins you can share, an iPad app, and
the [roadmap](openspec/roadmap.md) toward 1.0.

## Beta testing

openDJ is in beta, and feedback of any kind helps: bugs, ideas, or just how
it felt to use. In the app, **Settings › Help** has links to report a
problem or suggest a feature, with your version already filled in, and opens
the folder with your logs to attach. You can also
[open an issue](https://github.com/openwave-studio/opendj/issues/new/choose)
directly, or come chat on [Discord](https://discord.gg/Q628RYTCy).

What testers get:

- **Credit.** Everyone whose report or idea makes it into a release is thanked
  by name in its release notes and listed below.
- **A vote.** Give a 👍 to the
  [feature requests](https://github.com/openwave-studio/opendj/issues?q=is%3Aissue+is%3Aopen+label%3Aenhancement+sort%3Areactions-%2B1-desc)
  you want most; the most wanted are built first.
- **Your controller first.** If your controller doesn't work right,
  [tell us which one](https://github.com/openwave-studio/opendj/issues/new?template=controller.yml)
  and testers' controllers are fixed before anything else.
- **Early builds.** Test builds come out as
  [pre-releases](https://github.com/openwave-studio/opendj/releases) before
  each version. Watch the repository (Watch → Custom → Releases) to hear
  about them.

### Beta testers

Thank you to everyone who has helped test openDJ:

- *Your name here: send a report or an idea.*

## Building from source

Needs a recent stable Rust, CMake and a C++ compiler. On Linux you also need:

```sh
sudo apt install cmake libfontconfig-dev libxkbcommon-dev libasound2-dev libudev-dev libclang-dev libpipewire-0.3-dev libspa-0.2-dev libdbus-1-dev
```

Then:

```sh
cargo run --release
```

Working on openDJ? `cargo run --profile fast --bin opendj` rebuilds much faster after a change and still plays smoothly; see [CONTRIBUTING.md](CONTRIBUTING.md#building-while-you-work).

openDJ reads your `~/Music` folder. Set `OPENDJ_MUSIC=/path/to/music` to use another one.

## Thanks to Mixxx

openDJ draws on [Mixxx](https://mixxx.org) for controller compatibility and much
of its inspiration. It is a separate project, not affiliated with or endorsed by
Mixxx.

## Licence

openDJ's source is GPL-2.0-or-later. Built copies are distributed under GPL-3.0,
because the app uses [Slint](https://slint.dev). An additional permission
lets builds go out through app stores, such as openDJ Lite on the Mac App
Store, while the source stays GPL. See [LICENSE](LICENSE) and
[NOTICE](NOTICE). To report a security problem, see [SECURITY.md](SECURITY.md).

---

Built with love in Oakland, CA by [DJ Nahuel](https://opendj.app/about/).
