# Proposal

Planned for: **v0.9.7**. Issue #1218, a user request (2026-11-29).

## Why

openDJ has no view of how it is used. Release download counts measure downloads, not people, and the in-app update check calls GitHub directly, so nothing counts it. Which layouts, controllers, imports and features are used, how quickly installs move to a new version, and how stable each platform is in real sets are all guesses today. Those answers decide which controllers to test on hardware, which features to polish and which to drop.

## What Changes

- **Usage stats, on by default**: once a week, at most, openDJ sends one HTTPS request with weekly totals to `https://opendj.app/api/usage`. Settings › Help "Share usage stats" turns it off; `DO_NOT_TRACK=1`, `OPENDJ_NO_STATS=1` or a build without the `usage-stats` feature turns it off too.
- **What is sent**: version, OS and its version family, CPU architecture, channel (stable, nightly, source), weeks since install as a bucket (1, 2-4, 5-12, 13+), minutes played as a bucket, sets over 30 minutes, layouts used, number of decks, controller models from the bundled mapping list only ("other" otherwise), features used (automix, sync, stems instant or HQ, FX bar, sampler, Groove Box, instrument decks, looper, recording, broadcast, phone remote, Studio), imports run, sources browsed, plugin formats hosted (counts), audio buffer size, sample rate, dropout and crash counts as buckets, graphics backend, library size bucket and UI language.
- **What is never sent**: track titles, file paths, search text, plugin or device names outside known lists, exact counts, an install or machine ID, account names. The endpoint keeps no IP address.
- **Counters on the machine**: a `usage` module bumps counters in memory (never on the audio thread) and saves them beside the settings; a send clears them. Turning the switch off deletes them and nothing more is sent.
- **When it sends**: at start or when idle, never while a deck plays; a failed send waits for the next week. Nightly and source builds report their channel.
- **See what's sent**: Settings › Help shows the exact next payload as text.
- **First-run tour**: one line says usage stats are on and where to turn them off.
- **Endpoint**: a Cloudflare Pages Function in `website/functions/api/usage.js` checks the payload against a fixed schema and writes it to Workers Analytics Engine, with no IP and no headers kept. A public page at `opendj.app/stats/` shows the totals; `opendj.app/privacy/` says what is collected.

## Out of scope

- Feedback without a GitHub account, crash reports offered on next launch, and the one-time check-in prompt: a separate change.
- Moving the update check itself to opendj.app.
- Per-event analytics, funnels or anything needing an install ID.

## Capabilities

### Modified Capabilities

- `updates-and-diagnostics`: usage stats, the switch, the payload viewer.
