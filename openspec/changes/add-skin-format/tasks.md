# Tasks

## 1. Groundwork

- [ ] 1.1 Token table in Rust with every `Theme` colour's Dark and Light values; `Theme` colours become `in` properties set from it; Appearance applies Dark or Light through the table; screenshots show Dark and Light unchanged
- [ ] 1.2 Remaining colour literals in `.slint` files onto tokens (accent, controller editor, instrument deck, preferences, session and the rest), apart from the ones kept on purpose
- [ ] 1.3 Style values for the shared controls in `Theme` (radius, power ring width, arc width, pill fill, font size steps) in the token table; the hard-coded corner radii move onto them; screenshots unchanged

## 2. Skins

- [ ] 2.1 Skin loader: `Skins/` folders and `.opendjskin` zips, `skin.toml` manifest and scheme files over a Dark or Light base, unknown names reported; read at start and when the window regains focus
- [ ] 2.2 Settings › Layouts › Appearance: skin and scheme choice with previews and warnings, Make a copy (writes every token, shows the folder), saved and restored; the picked accent still wins over a skin's
- [ ] 2.3 JSON Schema for `skin.toml` and scheme files generated from the token table (CC0), and `opendj skin validate` with contrast and licence checks
- [ ] 2.4 Two or three original sample skins bundled
- [ ] 2.5 User guide: Skins page in website/docs (format, sample skin, validate), linked from layouts.md

## Workflow follow-up

- Archive the change once its last PR is merged, so the main specs take its requirements.
