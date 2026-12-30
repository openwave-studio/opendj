# Tasks

## 0. Before

- [ ] 0.1 Archive `rework-beat-fx`, so the main spec holds its Beat FX requirement

## 1. Engine (first PR)

- [ ] 1.1 Long echo memory for four decks, the main mix and a tail; a newly lit target's buffer is not cleared whole in one audio callback; test, and the rack's memory and worst callback time before and after
- [ ] 1.2 Beat FX plugin window title

## 2. Screen (second PR)

- [ ] 2.1 `crates/controllers`: a Beat FX flag per loaded mapping (rows that use `[EffectRack1_EffectUnit5…]`, plus a marker for mappings whose scripts build the name), with a test over the bundled mappings
- [ ] 2.2 Target chips on the Beat FX line, header and section (1, 2, M in 2-Deck layouts; 1 to 4, M in 4-Deck layouts), one component shared with the unit headers, on the unit's `group_[…]_enable` controls so they follow `route`
- [ ] 2.3 Beat FX shown per the Auto / Always / Never setting (Auto: a flagged controller connected this session, or one of its effects on); the bar without it (4-Deck one line shorter, deck units widen elsewhere)
- [ ] 2.4 Starting sends per deck count in `crates/app-core` (4-Deck layouts: FX 1 on decks 1 and 3, FX 2 on decks 2 and 4), saved per deck count and restored, Beat FX's too; a layout switch leaves a unit with an effect on alone
- [ ] 2.5 Guide (guide/fx.md), tutorial steps that point at Beat FX
- [ ] 2.6 Check on a Mac: with a DDJ-FLX4 CH SELECT moves the chips; without a controller Beat FX is hidden; decks 3 and 4 take FX in each 4-Deck layout

## Workflow follow-up

- Archive the change once its last PR is merged, so the main specs take its requirements.
