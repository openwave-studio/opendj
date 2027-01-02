## Purpose

Letting openDJ work next to Pioneer CDJs, XDJs and DJM mixers on a Pro DJ Link network: see what they play, follow or lead their tempo, be visible to show tools that follow them, and let players load tracks from openDJ's library.

## ADDED Requirements

### Requirement: Off until switched on
Pro DJ Link SHALL be off at first and marked Beta. With it off, openDJ SHALL open no Pro DJ Link socket. openDJ Lite and the tablet app SHALL not include Pro DJ Link.

#### Scenario: First launch
- **WHEN** openDJ starts for the first time on a network with CDJs
- **THEN** openDJ sends nothing on ports 50000 to 50002 and the players do not list it

### Requirement: Watch
With Pro DJ Link on, openDJ SHALL join the network as a virtual player and list every player and mixer on the chosen interface with its model, number, play state, tempo, master and on-air flags and loaded track. Where a player's dbserver answers, the list SHALL show the track's title, artist and artwork; where it refuses, the track id.

#### Scenario: Two CDJs
- **WHEN** two CDJs are on the network and one plays a track
- **THEN** both appear in Settings › Controllers › Pro DJ Link and the playing one shows its track and tempo

#### Scenario: Beats for visuals
- **WHEN** OSC is on and a CDJ is tempo master and playing
- **THEN** OSC `/beat` messages follow that CDJ's beats

### Requirement: Listen only
With Listen only chosen, openDJ SHALL send nothing on the network and SHALL list the players it hears with their model and number, and the beats and tempo they broadcast. Follow, Lead, show tools and Link Export SHALL be unavailable, and Settings SHALL say why.

#### Scenario: Silent on the network
- **WHEN** Listen only is on and two CDJs play
- **THEN** both are listed with their tempo, openDJ sends no packet, and the players do not list openDJ

### Requirement: Player number
When openDJ joins the network with the number set to Auto it SHALL take the lowest free player number from 5 upward, after listening for 5 seconds, and SHALL never take 1 to 4. The DJ SHALL be able to set a number from 1 to 4 by hand; openDJ SHALL then claim it as a player does and SHALL give it up, and say so, when another device already holds it.

#### Scenario: Four CDJs
- **WHEN** players 1 to 4 are on the network and openDJ joins
- **THEN** openDJ appears as player 5

#### Scenario: Number taken
- **WHEN** the DJ sets player number 2 and a CDJ is already player 2
- **THEN** openDJ does not join as player 2 and Settings says the number is in use

### Requirement: Lead
With Lead allowed, openDJ's master deck SHALL be able to become the network's tempo master, only through the hand-off the players use: a request to the current master, its acceptance, and openDJ naming itself master only once handed the role. openDJ SHALL hand the role on the same way when asked, and SHALL cancel a request not granted within 3 seconds. There SHALL never be a moment when openDJ and another player both claim to be master.

#### Scenario: CDJs follow openDJ
- **WHEN** Lead is allowed, openDJ takes tempo master and a CDJ has SYNC on
- **THEN** the CDJ plays at openDJ's master deck tempo, in phase

#### Scenario: Hand back
- **WHEN** openDJ is master and a CDJ asks for the role
- **THEN** openDJ names the CDJ as its successor, the CDJ takes the role, and openDJ stops claiming it

#### Scenario: No answer
- **WHEN** openDJ asks for the role and the master does not hand it over within 3 seconds
- **THEN** the request is cancelled and openDJ does not claim master

### Requirement: Visible to show tools
While joined, openDJ SHALL announce each playing deck's state in its status and beats, and SHALL answer metadata queries for its loaded tracks with title, artist, album, BPM, key, duration, artwork and beat grid. Requests it does not support SHALL get an empty answer, not an error.

#### Scenario: Lighting follows openDJ
- **WHEN** a show tool that follows CDJs is on the network and openDJ plays a track
- **THEN** the tool shows openDJ as a player with that track's title and artwork and receives its beats

### Requirement: DJM on-air flags
openDJ SHALL read the on-air flags a DJM on the network sends and show them in the players list.

#### Scenario: Channel closed
- **WHEN** a DJM reports channel 2 off air
- **THEN** player 2 shows as off air in the players list

### Requirement: Link Export
With Share library on, players on the network SHALL be able to browse the lists the DJ shared by artist, album, track, key, playlist and history, and load a track from openDJ with its beat grid, hot cues, memory cues, loops, waveforms and artwork, without a USB stick. Sharing SHALL be off at first, SHALL read the audio files where they are without copying them, and SHALL never change a file or the library. With it off, openDJ SHALL serve no files and answer no library menus. While sharing, openDJ SHALL serve only the chosen interface's network.

#### Scenario: CDJ loads from openDJ
- **WHEN** Share library is on with one playlist shared and a DJ browses openDJ from a CDJ
- **THEN** the CDJ lists that playlist, loads a track from it and shows openDJ's grid, cues and waveform

#### Scenario: Sharing off
- **WHEN** Share library is off
- **THEN** a player that browses the network finds no library on openDJ
