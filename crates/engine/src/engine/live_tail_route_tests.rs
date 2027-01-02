#[test]
fn live_load_never_truncates_a_paused_stem_effect_tail() {
    for preset in [1.0, 2.0] {
        // echo and reverb
        let (reg, mut engine, mut input) = setup();
        let old = vocal_tone_track(14.0);
        load(&mut input, 0, old.clone());
        run(&mut engine, 0.02);
        reg.get("[Channel1]", "stem_fx").unwrap().set(preset);
        let play = reg.get("[Channel1]", "play").unwrap();
        let send = reg
            .get("[QuickEffectRack1_[Channel1_Stem4]]", "enabled")
            .unwrap();
        play.set_bool(true);
        send.set_bool(true);
        run(&mut engine, 1.0);
        send.set_bool(false);
        play.set_bool(false);
        let tail = run(&mut engine, 0.1);
        assert!(!play.get_bool());
        assert_eq!(engine.decks[0].velocity, 0.0);
        assert!(!engine.decks[0].was_playing);
        assert!(!engine.decks[0].nudging());
        assert!(engine.decks[0].stem_fx.ringing());
        assert!(tail > 1e-4, "the paused deck is still heard: {preset}");
        let receipt = crate::loader::StoppedLoad::new();
        input
            .send(Command::LoadStopped {
                deck: 0,
                track: short_track(124.0, 4.0),
                receipt: receipt.clone(),
            })
            .ok()
            .unwrap();
        let still_audible = run(&mut engine, 0.1);
        assert_eq!(
            receipt.state(),
            crate::live_receipt::State::Rejected,
            "stem effect {preset}"
        );
        assert!(Arc::ptr_eq(engine.decks[0].track.as_ref().unwrap(), &old));
        assert!(engine.decks[0].stem_fx.ringing());
        assert!(
            still_audible > 1e-4,
            "the original tail remains audible: {preset}"
        );
        // Ordinary manual load intentionally clears a tail as before.
        load(&mut input, 0, short_track(124.0, 4.0));
        run(&mut engine, 0.02);
        assert!(!engine.decks[0].stem_fx.ringing());
    }
}

#[test]
fn live_load_never_resets_audible_vinyl_passthrough() {
    let (reg, mut engine, mut input) = setup();
    // Synthetic stereo feed, no decoder, timecode device or audio hardware.
    let (feed, mut tx) = mic_feed();
    assert!(engine.set_vinyl_feed(0, Some(feed)).is_none());
    let ctl = |key| reg.get("[Channel1]", key).unwrap();
    ctl("vinylcontrol_enabled").set_bool(false);
    ctl("passthrough").set_bool(true);
    reg.get("[Controls]", "auto_reset_gain")
        .unwrap()
        .set_bool(true);
    ctl("pregain").set(0.4);
    // Let the operator's intentional initial gain ramp settle before the
    // before/after comparison. The load must preserve this steady level.
    let _ = talk(&mut engine, &mut tx, 0.2, sine(1000.0, 0.3));
    assert!((engine.decks[0].pregain - 0.4).abs() < 1e-6);
    let before = peak(&talk(&mut engine, &mut tx, 0.2, sine(1000.0, 0.3)));
    assert!(before > 0.02, "synthetic passthrough reaches master");
    assert!(!ctl("play").get_bool());
    assert!(!engine.decks[0].vinyl.active());
    assert!(engine.decks[0].vinyl.passing().is_some());
    assert!(engine.decks[0].track.is_none());
    let receipt = crate::loader::StoppedLoad::new();
    input
        .send(Command::LoadStopped {
            deck: 0,
            track: short_track(124.0, 4.0),
            receipt: receipt.clone(),
        })
        .ok()
        .unwrap();
    let after = peak(&talk(&mut engine, &mut tx, 0.2, sine(1000.0, 0.3)));
    assert_eq!(receipt.state(), crate::live_receipt::State::Rejected);
    assert!(engine.decks[0].track.is_none());
    assert_eq!(ctl("pregain").get(), 0.4);
    assert!(ctl("passthrough").get_bool());
    assert!(!ctl("play").get_bool());
    assert!(
        (after - before).abs() < 0.01,
        "passthrough master peak {before} -> {after}"
    );
}

#[test]
fn live_load_never_retimes_a_playing_synced_deck_via_empty_pinned_leader() {
    let fixture = |attempt: bool| {
        let (reg, mut engine, mut input) = setup();
        load(&mut input, 0, short_track(120.0, 12.0));
        run(&mut engine, 0.02);
        reg.get("[Channel1]", "play").unwrap().set_bool(true);
        reg.get("[Channel1]", "sync_enabled")
            .unwrap()
            .set_bool(true);
        reg.get("[Channel2]", "sync_leader").unwrap().set(2.0);
        // Disable automatic BPM matching so the new pinned source would
        // genuinely introduce the requested different tempo.
        reg.get("[Controls]", "bpm_match_on_load")
            .unwrap()
            .set_bool(false);
        run(&mut engine, 0.2);
        assert!(reg.get("[Channel1]", "play").unwrap().get_bool());
        assert!(reg.get("[Channel1]", "sync_enabled").unwrap().get_bool());
        assert_eq!(engine.sync_pinned, Some(1));
        assert_ne!(engine.sync_leader, Some(1));
        assert!(engine.decks[1].track.is_none());
        let receipt = crate::loader::StoppedLoad::new();
        if attempt {
            input
                .send(Command::LoadStopped {
                    deck: 1,
                    track: short_track(94.0, 4.0),
                    receipt: receipt.clone(),
                })
                .ok()
                .unwrap();
        }
        run(&mut engine, 0.25);
        let d = &engine.decks[0];
        let bpm = d.effective_bpm();
        let phase = d.track.as_ref().unwrap().beat_at(d.seconds());
        if attempt {
            assert_eq!(receipt.state(), crate::live_receipt::State::Rejected);
            assert!(engine.decks[1].track.is_none());
        }
        (bpm, phase)
    };
    let (reference_bpm, reference_phase) = fixture(false);
    let (actual_bpm, actual_phase) = fixture(true);
    assert!(
        (actual_bpm - reference_bpm).abs() < 0.01,
        "follower BPM changed"
    );
    assert!(
        (actual_phase - reference_phase).abs() < 1e-3,
        "follower phase changed"
    );
}

#[test]
fn live_load_lease_rejects_completed_passthrough_and_sync_pin_pulses() {
    for (key, on) in [
        ("passthrough", 1.0),
        ("sync_leader", 2.0),
        ("sync_enabled", 1.0),
    ] {
        let (reg, mut engine, mut input) = setup();
        run(&mut engine, 0.02);
        let receipt = crate::loader::StoppedLoad::new();
        assert!(crate::live_guard::bind_transport(&receipt, &reg, 1));
        let control = reg.get("[Channel2]", key).unwrap();
        control.set(on);
        control.set(0.0);
        input
            .send(Command::LoadStopped {
                deck: 1,
                track: short_track(124.0, 4.0),
                receipt: receipt.clone(),
            })
            .ok()
            .unwrap();
        run(&mut engine, 0.02);
        assert_eq!(
            receipt.state(),
            crate::live_receipt::State::Rejected,
            "{key}"
        );
        assert!(engine.decks[1].track.is_none());
    }
}

#[test]
fn live_load_never_changes_the_main_or_input_fx_clock_fallback() {
    for route in ["group_[Master]_enable", "group_[Microphone]_enable"] {
        let fixture = |attempt: bool| {
            let (reg, mut engine, mut input) = setup();
            let old = short_track(120.0, 12.0);
            load(&mut input, 0, old.clone());
            run(&mut engine, 0.02);
            let (feed, mut tx) = mic_feed();
            engine.set_input(MICROPHONE, Some(feed));
            reg.get("[Microphone]", "talkover").unwrap().set_bool(true);
            reg.get("[Master]", "talkover_ducking").unwrap().set(0.0);
            let (unit_index, slot_index) = if route == "group_[Microphone]_enable" {
                (crate::MIC_FX_UNIT, 1)
            } else {
                (0, 0)
            };
            let unit = crate::effect_unit_group(unit_index);
            let slot = crate::effect_group(unit_index, slot_index);
            let unit = unit.as_str();
            let slot = slot.as_str();
            reg.get(unit, route).unwrap().set_bool(true);
            reg.get(unit, "enabled").unwrap().set_bool(true);
            reg.get(unit, "bpm").unwrap().set(0.0);
            reg.get(slot, "loaded_effect").unwrap().set(1.0); // Echo
            run(&mut engine, 0.02);
            reg.get(slot, "enabled").unwrap().set_bool(true);
            let pre = talk(&mut engine, &mut tx, 0.5, sine(1000.0, 0.2));
            assert!(peak(&pre) > 0.05);
            assert!(!reg.get("[Channel1]", "play").unwrap().get_bool());
            let receipt = crate::loader::StoppedLoad::new();
            if attempt {
                input
                    .send(Command::LoadStopped {
                        deck: 0,
                        track: short_track(94.0, 4.0),
                        receipt: receipt.clone(),
                    })
                    .ok()
                    .unwrap();
            }
            let out = talk(&mut engine, &mut tx, 0.5, sine(1000.0, 0.2));
            if attempt {
                assert_eq!(
                    receipt.state(),
                    crate::live_receipt::State::Rejected,
                    "{route}"
                );
                assert!(Arc::ptr_eq(engine.decks[0].track.as_ref().unwrap(), &old));
                assert!(reg.get(slot, "enabled").unwrap().get_bool());
            }
            out
        };
        let reference = fixture(false);
        let actual = fixture(true);
        assert_eq!(reference.len(), actual.len());
        let diff = reference
            .iter()
            .zip(&actual)
            .fold(0.0f32, |d, (a, b)| d.max((a - b).abs()));
        assert!(
            diff < 1e-4,
            "{route} changed the live microphone master: {diff}"
        );
    }
}

#[test]
fn live_load_does_not_replace_a_potential_remix_grid_source() {
    let (reg, mut engine, mut input) = setup();
    let old = short_track(120.0, 4.0);
    load(&mut input, 0, old.clone());
    run(&mut engine, 0.02);
    reg.get("[Remix2]", "enabled").unwrap().set_bool(true);
    reg.get("[Remix2]", "mode").unwrap().set(1.0);
    run(&mut engine, 0.05);
    assert!(reg.get("[Remix2]", "enabled").unwrap().get_bool());
    assert!(!reg.get("[Channel1]", "play").unwrap().get_bool());
    let receipt = crate::loader::StoppedLoad::new();
    input
        .send(Command::LoadStopped {
            deck: 0,
            track: short_track(94.0, 4.0),
            receipt: receipt.clone(),
        })
        .ok()
        .unwrap();
    run(&mut engine, 0.02);
    assert_eq!(receipt.state(), crate::live_receipt::State::Rejected);
    assert!(Arc::ptr_eq(engine.decks[0].track.as_ref().unwrap(), &old));
    assert!(reg.get("[Remix2]", "enabled").unwrap().get_bool());
}
