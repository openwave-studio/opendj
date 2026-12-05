openDJ 0.9.7 is another test release on the way to 1.0. openDJ Studio now comes with every download and opens your recorded sets as an arrangement, which replaces the Mixed Set Editor. The 2-Deck screen gets a cleaner top bar, a labelled phrase bar you can click, a stems bar, flush pads with 16 hot cues in two banks, and a new tempo column. Waveforms get a closer look, a single-colour Mono style and steadier synced decks, and every lilac follows an accent colour you pick. Map mode lists what a controller maps in a table with lights you can set. Smart Cues place hot cues from a track's phrases, and tracks that change key are followed on the deck. Stems on Macs are accurate again and HQ stems are made for you in the background. Linux plays through PipeWire, and "Collection" is now called Library.

## What's new

**Decks (2-Deck)**

- **Phrase bar**: a labelled block per phrase under each overview. The playing phrase is solid, a click jumps to a phrase's start in phase, and on a paused deck press and hold previews from it. The header shows the next phrase and a beat counter, and a **KEY** button matches the other deck's key.
- **Pads**: a flush pad block with banks on the side (A/B for hot cues and the sampler, ×1/×½/×¼ for beat jump, Match for key shift), a Q corner for quantize and its grid, and pad names over a colour line. At 2000 px wide two pad pages sit side by side.
- **Smart Cues**: when a track loads, openDJ places up to eight hot cues from its phrases (Start, Intro end, All in, Build, Drop, Break, Drop 2, Outro) on bar lines, on bank B by default. They stay out of your library until you move or clear one, which keeps the whole set. Turn them on with **✦ Smart Cues** on the deck bar; Settings › Decks › Smart Cues sets the bank and how many.
- **16 hot cues** in banks A and B. Hot cues 9 to 16 that rekordbox, Traktor, Mixxx, djay or VirtualDJ already had now load; USB export writes them as memory cues.
- **Slicer settings**: the pad side column sets how much a held pad repeats (1/8 to 1 beat), a 4 or 8 beat range, and Loop or Ongoing (the next section takes the pads as the track plays on).
- **Tempo column**: a slim SYNC under the fader, the loop unit as one box (IN | OUT | ‹ 4 ›), and Instrumental and Acapella buttons next to PLAY/CUE.
- **Stems bar** under the FX bar: a button and level slider per stem, Acapella and Instrumental, and a ring that fills while HQ stems are made. It shares its place with the grid editor through a Stems | Grid switch. The Stems pad page has Vocals, Melody, Bass, Drums, Acapella, Instrumental, Vocal Echo and Drum Echo.
- **Top bar**: one view pill (waveform, FX, grid editor, pads, jogs) and one status pill whose remote, mic and record icons colour only while live. Right-click the waveform icon, or View › Waveform Look…, for the waveform panel.
- **Phase meter** is off by default; turn it on in Settings › Decks › Phase meter.
- **Key changes within a track**: analysis finds where a track changes key. The deck's key, KEY match and harmonic matching follow the part that plays, and the waveforms mark each change with a chip in its key colour. The track list shows the first key.
- **Master deck**: Ableton Link and MIDI clock now follow the sync leader, so pressing SYNC on the first deck playing hands the master to the other deck.

**Waveforms and look**

- **Settings, regrouped**: nine pages in groups (General; Play: Audio, Decks, Mixer, Appearance; Music: Library, Sources; Gear: Controllers, Instruments & plugins) with coloured icons, small pages moved into tabs of a neighbour, and rows grouped in cards. Search finds every setting by its new place.
- **Synced decks**: waveforms, the jog's tempo % and the phase meter follow a deck's real speed, even when sync takes it past the tempo fader's range. Zoomed out, the waveforms no longer shake and a drifting grid no longer jumps.
- **Mono** style: one colour from dim lows to bright highs, in the accent, white or your own colour.
- **Large waveforms, closer look**: more headroom, RGB colours that fade to grey as a sound dies away with white only at the start of a full hit, an even line where the real wave shows at close zooms, and a wider zoom range in 20 steps of 5%.
- **Overviews** outline each column's peak with the highs held down, with deeper shading at the edges and kicks that glow.
- **Accent color**: Settings › Appearance › Theme › Accent color picks one of eight colours or your own, and every lilac in the app follows.
- **Cue marks on the track list**: the Waveform column shows hot cues, memory cues and saved loops on each mini waveform.
- **Settings › Appearance** has tabs (Theme, Waveform, Phrases, Decks, Library, Karaoke), with a **Phrases** switch and a choice of phrase bar labels: type, type and length, or length.
- **New logo**: the Lilac Satin twin rings in the app icon, top bar and website.
- **Buttons by what they do**: choices are joined segments, on/off buttons light up, actions are plain grey buttons, and filter chips get a soft tint.

**openDJ Studio (preview)**

- **Studio ships in the downloads** for macOS, Windows and Linux.
- **Open in Studio** on a recording in Mixed Sets or a History session opens the set as an Arrangement: a track per deck with the original files, a DJ Mixer with openDJ's EQ and filter, the fader and knob moves as automation, and the recording as a muted Reference track.
- **Arrangement view** with an overview, locators, a track per row with lanes, trackpad pinch to zoom, and long recordings streamed from disk. **File › New Mixed Set** starts a set with two audio decks and a Tracklist; songs added take turns on the two decks with fades where they meet.
- **Push 2 on the Session deck**: Push drives the Session deck as it does a Live set, the Mix page shows Live-style meters, pad pressure reaches instruments and plug-ins as polyphonic aftertouch (VST3 plug-ins now also get CCs, pressure and pitch bend), and Device mode turns plug-in macros. Studio's browser search box works.
- **Save Pair Mixes** saves each mixed transition between two library tracks.
- **The Mixed Set Editor is gone**: mixed sets open in Studio. The guide page is now Recorded sets.

**Stems**

- **Accurate stems on Macs**: the Neural Engine's half precision left muted stems (drums most) audible. Instant stems now run through Core ML on the CPU and HQ stems on the GPU (about 20× real time). HQ stems made with 0.9.6 are separated again.
- **HQ stems without asking**: Settings › Library › Analysis › High quality stems (on by default) makes them on Analyze and when a track loads, the loaded track first.
- **Smoother while you play**: HQ stems run at low priority and rest while a deck plays, so Windows and Linux PCs that share the GPU with the waveforms no longer stutter. Analyze All keeps analysis it already has.
- **Fast track loads again**: HQ stems wait until a deck has finished loading, so loads from a slow drive or SD card no longer take seconds.

**Controllers**

- **Map mode table**: Map mode lists every mapped control (channel, control, target, action) with a Normal | SHIFT switch, search and target chips. Hovering a row lights its control and the other way round, × removes a mapping, and Show Advanced edits the chosen row. The Controller Editor's Controls tab is the same table.
- **Map mode on smaller screens**: the MIDI table column docks beside the app, which scales to fit, instead of covering deck 2.
- **Per-row feel**: range, smoothing for knobs and faders, and speed for endless encoders.
- **Lights**: a Light column turns a control's light on or off, and a light panel picks what it follows (the function or a level meter for a deck or the master) and its colour.
- **Learned pads let go**: pads learned in Map MIDI on controllers that send Note Off no longer stay held (thanks to the SMAYKDJ fork).
- **Shared Browse actions** and a category for every controller, so a controller browses the library, instrument presets or what has focus. The DDJ-FLX4's BROWSE knob uses them and works as before.
- **Pioneer pads play Slicer and Freeze**: when a deck's pad tab shows Slicer or Freeze, the pads on the DDJ-FLX2/FLX4/FLX6/FLX10, DDJ-800/1000, GRV6, REV5, XDJ-AZ and XDJ-RX3 play them.
- **New Beta mappings**: Akai APC Key 25 mk2 and APC mini mk2 for the instrument deck and Groove Box.
- **DDJ-FLX10**: BEAT FX ON/OFF works, and Windows ASIO drivers that only offer 24-bit audio (such as the FLX10's) now open.
- **Mapping downloads**: every MIDI mapping is a download on opendj.app, and Settings › Controllers can add one from a file.
- **Mapping format version 2**: an open, documented mapping format with device files for every bundled controller, JSON Schemas at opendj.app/schema, and `opendj mapping validate | convert | test` on the command line. The Xone K2 mappings use it; other mappings keep working as before.

**Library and sources**

- **"Collection" is now Library**: the sidebar's top item is All Tracks, Collection Health is Library Health, and Settings › Collection is Settings › Library.
- **Browser panels stay docked**: the lists and side panels no longer fold away on narrower windows. A **Hide Lists / Show Lists** button in the footer hides the lists for the current layout.
- **Smart playlist rules on the filter bar**: selecting a smart playlist shows its rules as chips you can edit, with In (which folder or crate it searches), a Limit (count by most or least played, newest, highest rated, last played or random) and Save / Save as New / Revert. Smart playlists live in any folder, show live counts, and can be made from a folder or crate menu. Searches gain brackets, `list:`, starts with (`^`) and ends with (`$`).
- **Smart lists in imports and exports**: Traktor smart lists import as smart playlists, rekordbox intelligent playlists import more of their rules, and USB export writes smart playlists as fixed lists.
- **Jam opens instantly**: the Jam column draws only the rows on screen, so a large preset library no longer freezes the window.
- **Rail source menu** lists only sources switched on, with **More sources…** for the rest.
- **YouTube chapters**: File › Export › YouTube Chapters… saves a History session's tracklist as chapters timed from play times, or a recorded mix's from its cue sheet.
- **Download Wanted tracks from TIDAL** (with the TIDAL add-on) when the same recording is found.
- Downloads from a source go to the Inbox stage folder by default, and a finished stream download shows as in the library everywhere.
- **Faster start on slow drives**: the window opens before library files are checked, and scans hold the database only briefly.
- **Analyze** on tracks picked in Folders adds them to the library first (thanks to the SMAYKDJ fork).
- **Traktor import**: MP3 cues, loops and grids no longer land about 51 ms late.
- **djay import**: keys are no longer a semitone high.
- **Steadier beat grids**: on swung, sparse or loose music, analysis no longer invents tempo changes or ramps (a steady 152 BPM track came out ramping from 96). A single steady tempo is used when tempo sections don't fit the beats better; real tempo changes keep their sections.
- **Removing an import** unlocks the grids it clears, so analysis gives those tracks a new grid.
- **Command line and MCP**: `opendj history` and the `play_history` tool list sets, most played and not played tracks; `opendj list create --smart`, `opendj list edit` and the `edit_smart_list` tool make and change smart playlists.

**Instruments and Jam**

- **Settings › Instruments & plugins**: add the hardware synths and MIDI instruments you own, each with its MIDI port, channel, audio input, gain, limiter, latency and clock. A known synth that is plugged in offers an Add button, and **Other MIDI instrument** covers synths without a profile. The Jam list shows only added instruments, with Favorites | All tabs. Synths set up before carry over.
- **Jam tags** use Arturia's sound types and sub-types, genres, styles and characters, so Arturia and openDJ presets share one set.
- **Audio Units on macOS**: App Store (AUv3) instruments such as Moog Model D, Model 15 and Animoog Z now start, and the plug-in helper no longer crashes while an AU's editor window is open.
- A plugin ticked in several formats shows as one row, in the preferred format set in Settings › Instruments & plugins.
- Presets follow the shared Browse actions: step loads the next preset, move walks a cursor without loading.
- **Get more Packs**: four free CC0 sample packs (Drum Hits, DJ Tools, Loops and Beds, Hand Percussion) download from the sampler, plus a new **Resonator** effect.

**Usage stats**

- Once a week openDJ sends anonymous totals to opendj.app: version and system, minutes played, layouts, controller models, features used, dropouts and crashes. Never track names, file paths or anything that identifies you, and never while a deck plays. **Settings › Help & Privacy › Share usage stats** turns it off, and **See what's sent** shows the next send. The totals are public at opendj.app/stats.

**Windows**

- **Full screen**: View › Enter Full Screen or F11 (also on Linux).
- **Starts without a usable GPU**: openDJ tries DirectX 12, then Vulkan, then OpenGL, and finally draws on the processor, with a note that updating the graphics driver fixes it.

**Linux**

- **PipeWire**: openDJ plays through PipeWire where it runs, with every output and input listed by name and shared with other apps on one clock. Raw ALSA cards are listed under "ALSA:".
- Builds now need glibc 2.36: Ubuntu 22.04 and Mint 21 are no longer supported.

**Website**

- A **Gear** page lists every supported controller by brand and type with photos, and the menu opens on phones.

## Install

**macOS** (Apple Silicon and Intel, macOS 11 or newer): if you have 0.3.0 or newer, openDJ offers this update itself when it starts. Otherwise download `openDJ-…-macos.zip`, unzip it and move openDJ to Applications.

**Windows** (preview; 64-bit Windows 10 and 11):

- `openDJ-…-windows-x64-setup.exe`: installs for your user, no administrator needed, and updates itself from now on.
- `opendj-…-windows-x64.zip`: portable. Unzip anywhere and run `openDJ.exe`.

The Windows build is signed with a test certificate only for now, so on first run SmartScreen still says "Windows protected your PC": click More info, then Run anyway. ASIO drivers show next to Windows Audio devices in Settings › Audio. Windows on ARM runs it through emulation.

**Linux** (x86_64, glibc 2.36 or newer, e.g. Debian 12+, Ubuntu 24.04+, Mint 22+, Fedora 37+):

- `opendj_…_amd64.deb` (Ubuntu, Debian, Mint, Pop!_OS) or `opendj-…x86_64.rpm` (Fedora, openSUSE): open it to install with your software centre, or run `sudo apt install ./opendj_…_amd64.deb` / `sudo dnf install ./opendj-…x86_64.rpm`. openDJ then shows up with your other apps, Traktor Kontrol controllers work without extra setup, and when a new version is out openDJ offers the new package.
- `openDJ-…-x86_64.AppImage`: make it executable (`chmod +x`) and run it. AppImages from 0.3.0 on update themselves.
- `opendj-…-linux-x86_64.tar.gz`: unpack anywhere and run `bin/opendj`.

openDJ needs PipeWire or ALSA and a Vulkan driver, which most desktops already have.

Add your music folders in Settings › Library, or let the guided tour do it the first time openDJ starts. MIDI controllers that Mixxx supports load their mapping when plugged in.

## Known limits

- Windows is a preview: not yet signed with a trusted certificate, and less tested than macOS and Linux.
- Streaming services are browse only, except rows a playing add-on loads. Buying from stores opens the store's page; openDJ doesn't check out for you.
- Automix uses decks 1 and 2 only.
- Controllers marked Beta, including the Reloop, DDJ-1000 and Komplete Kontrol M32 mappings, haven't all been tried on the hardware yet. The S5 and S8 mappings are partial, and the FLX10 jog screens need a tester.
- Plugins: their latency isn't compensated, and one instrument plugin plays at a time. On Linux, plugin windows need X11 (XWayland on Wayland).
- Pure Data patches are experimental.
- The phone remote works on your local network only.
- Broadcasting: Icecast and Shoutcast only for now. Twitch, YouTube and Mixcloud Live streaming come later.
- USB export for Pioneer and Engine DJ players is experimental.
- Room EQ has no Isolator or booth EQ knobs yet.
- One Remix deck at a time.
- openDJ Studio is a preview. Recorded sets open in its Arrangement; the .als export comes later.
