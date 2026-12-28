#[test]
fn live_load_never_replaces_active_remix_insert_with_play_false() {
    let (reg, mut engine, mut input) = setup();
    load(&mut input, 0, short_track(120.0, 20.0));
    run(&mut engine, 0.02);
    reg.get("[Channel1]", "play").unwrap().set_bool(true);
    reg.get("[Remix2]", "enabled").unwrap().set_bool(true);
    reg.get("[Remix2]", "mode").unwrap().set(1.0);
    run(&mut engine, 0.05);
    assert!(!reg.get("[Channel2]", "play").unwrap().get_bool());
    assert!(reg.get("[Remix2]", "enabled").unwrap().get_bool());
    assert!(engine.decks[1].track.is_none());
    let receipt = crate::loader::StoppedLoad::new();
    input
        .send(Command::LoadStopped {
            deck: 1,
            track: short_track(120.0, 4.0),
            receipt: receipt.clone(),
        })
        .ok()
        .unwrap();
    run(&mut engine, 0.02);
    assert_eq!(receipt.state(), crate::live_receipt::State::Rejected);
    assert!(reg.get("[Remix2]", "enabled").unwrap().get_bool());
    assert!(engine.decks[1].track.is_none());
    assert!(reg.get("[Channel1]", "play").unwrap().get_bool());
}

#[test]
fn live_load_does_not_reset_fx_shared_with_nonplaying_live_deck() {
    let (reg, mut engine, mut input) = setup();
    load(&mut input, 0, short_track(120.0, 4.0));
    run(&mut engine, 0.02);
    let unit = "[EffectRack1_EffectUnit1]";
    let slot = "[EffectRack1_EffectUnit1_Effect1]";
    reg.get("[Controls]", "auto_reset_fx")
        .unwrap()
        .set_bool(true);
    reg.get("[Channel2]", "live_input").unwrap().set(1.0);
    reg.get(unit, "group_[Channel1]_enable")
        .unwrap()
        .set_bool(true);
    reg.get(unit, "group_[Channel2]_enable")
        .unwrap()
        .set_bool(true);
    reg.get(slot, "loaded_effect").unwrap().set(1.0);
    run(&mut engine, 0.02);
    reg.get(slot, "enabled").unwrap().set_bool(true);
    run(&mut engine, 0.02);
    assert!(!reg.get("[Channel2]", "play").unwrap().get_bool());
    assert!(reg.get(slot, "enabled").unwrap().get_bool());
    let receipt = crate::loader::StoppedLoad::new();
    input
        .send(Command::LoadStopped {
            deck: 0,
            track: short_track(124.0, 4.0),
            receipt: receipt.clone(),
        })
        .ok()
        .unwrap();
    run(&mut engine, 0.02);
    assert_eq!(receipt.state(), crate::live_receipt::State::Committed);
    assert!(
        reg.get(slot, "enabled").unwrap().get_bool(),
        "MCP must not reset shared FX"
    );
    assert_eq!(reg.get("[Channel2]", "live_input").unwrap().get(), 1.0);
    // Ordinary load behavior remains unchanged by the MCP-specific guard.
    load(&mut input, 0, short_track(124.0, 4.0));
    run(&mut engine, 0.02);
    assert!(!reg.get(slot, "enabled").unwrap().get_bool());
}

#[test]
fn live_load_refuses_paused_motion_and_unconsumed_jog_input() {
    let (reg, mut engine, mut input) = setup();
    let old = short_track(120.0, 4.0);
    load(&mut input, 1, old.clone());
    run(&mut engine, 0.02);
    for mode in ["jog_search", "jog_scratch", "scratch_pending", "velocity"] {
        let receipt = crate::loader::StoppedLoad::new();
        input
            .send(Command::LoadStopped {
                deck: 1,
                track: short_track(124.0, 4.0),
                receipt: receipt.clone(),
            })
            .ok()
            .unwrap();
        match mode {
            "scratch_pending" => engine.decks[1].scratch_pending = 0.1,
            "velocity" => engine.decks[1].velocity = 0.25,
            _ => reg.get("[Channel2]", mode).unwrap().set(5.0),
        }
        run(&mut engine, 0.02);
        assert_eq!(
            receipt.state(),
            crate::live_receipt::State::Rejected,
            "{mode}"
        );
        assert!(Arc::ptr_eq(engine.decks[1].track.as_ref().unwrap(), &old));
        assert!(!reg.get("[Channel2]", "play").unwrap().get_bool());
        engine.decks[1].scratch_pending = 0.0;
        engine.decks[1].velocity = 0.0;
        engine.decks[1].jog_pending = 0.0;
        engine.decks[1].jog_rate = 0.0;
        engine.decks[1].jog_in = 0.0;
    }
}

#[test]
fn manual_eject_play_stop_or_route_pulse_invalidates_pending_load() {
    for (group, key) in [
        ("[Channel2]", "eject"),
        ("[Channel2]", "play"),
        ("[Remix2]", "enabled"),
        ("[Channel2]", "live_input"),
    ] {
        let (reg, mut engine, mut input) = setup();
        load(&mut input, 1, short_track(120.0, 4.0));
        run(&mut engine, 0.02);
        let receipt = crate::loader::StoppedLoad::new();
        assert!(crate::live_guard::bind_transport(&receipt, &reg, 1));
        let control = reg.get(group, key).unwrap();
        control.set_bool(true);
        run(&mut engine, 0.02);
        control.set_bool(false);
        run(&mut engine, 0.05);
        let before = engine.decks[1].track.clone();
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
            "{group},{key}"
        );
        match (before, engine.decks[1].track.as_ref()) {
            (None, None) => {}
            (Some(a), Some(b)) => assert!(Arc::ptr_eq(&a, b)),
            _ => panic!("Manual deck takeover was overwritten"),
        }
    }
}
