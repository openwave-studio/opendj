## ADDED Requirements

### Requirement: Energy and stage searches
The search SHALL accept `energy:` with a value (`energy:7`), a comparison (`energy:>=7`) or a range (`energy:3-5`), on the scale the Energy column shows, and `stage:warmup`, `stage:build` or `stage:peak`. Both SHALL work in smart-list rules. Tracks without energy or stage SHALL match neither.

#### Scenario: Peak tracks with high energy
- **WHEN** the DJ searches `stage:peak energy:>=7`
- **THEN** only tracks staged Peak with energy 7 or more are listed
