# Tasks

## 1. Protected audio and recording

- [x] 1.1 `Protection` on decoded audio, `protected_loaded` and `[Master],protected`
- [x] 1.2 Recording and broadcast taps get silence while a protected track is on a deck; a recording or broadcast running stops and says why; neither starts

## 2. The rest of the guard

- [ ] 2.1 Sampler, slicer to sampler and CAPTURE refuse protected audio
- [ ] 2.2 Looper and openDJ Studio recording refuse protected audio
- [ ] 2.3 Stems of protected tracks stay in memory, never cached
- [ ] 2.4 USB export, Mixed Set render and backups skip protected audio and list what they skipped
- [ ] 2.5 MCP and CLI tools get no protected audio or service metadata

## 3. Add-on protocol

- [x] 3.1 Protocol: `protected` sources, `source.open_stream` / `source.read_stream` / `source.close_stream` with audio in memory, added to version 1 so older add-ons keep working
- [x] 3.2 The loader plays a protected stream from memory and marks its audio; a streamed row from a protected source's site loads straight onto a deck
- [ ] 3.3 Open-source test add-on serving a tone as a protected stream; CI checks each guard with it

## 4. Showing it

- [ ] 4.1 Lock mark on protected rows and decks
- [ ] 4.2 Switched-off controls say why (Rec, ON AIR, sampler, export); recording's refusal shown under Rec
