# Tasks

## 1. Spec

- [ ] 1.1 Device files: `on_connect`, `on_disconnect`, screen `text`/`fields`/`length`; schema and changelog (2.1)
- [ ] 1.2 Lights: `text` (touched, pickup, words), `show: value`, `color: page`; rows: `fine`
- [ ] 1.3 Ports: a version 2 mapping matches its device file's `match.midi_ports`

## 2. Runtime

- [ ] 2.1 Connect and disconnect messages sent; `opendj mapping test` prints them
- [ ] 2.2 Port match for version 2 mappings; Akai APC Key 25 mk2 and APC mini mk2 moved to version 2
- [ ] 2.3 Screen writer: touched parameter, pickup hint, resting text
- [ ] 2.4 Value lights in a colour or the macro page's colour
- [ ] 2.5 Engine `[InstrumentN],macro1..8` following the Map Macros page, with names, value text, steps and page colour

## 3. Mappings

- [ ] 3.1 Novation Launchpad X device file and mapping (Programmer mode), checked on hardware
- [ ] 3.2 Novation Launch Control XL 3 device file and mapping (DAW mode), Beta until someone tries it
