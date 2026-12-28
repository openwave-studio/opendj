#[test]
fn live_load_stages_decoded_audio_at_cue_and_rechecks_transport() {
    let (reg, mut engine, mut input) = setup();
    let outgoing = tone_track(440.0, "A");
    load(&mut input, 0, outgoing.clone());
    run(&mut engine, 0.01);
    reg.get("[Channel1]", "play").unwrap().set_bool(true);
    reg.get("[Controls]", "AllowTrackLoadToPlayingDeck")
        .unwrap()
        .set_bool(true);

    let path = std::env::temp_dir().join(format!("opendj-live-{}.wav", std::process::id()));
    crate::decode::tests::write_wav(&path, SR as u32, 1, &vec![0; SR as usize]);
    let mut incoming = (*outgoing).clone();
    incoming.id = 42;
    incoming.source = crate::Source::File(path.clone());
    let mut prepared = prepare(&incoming).unwrap();
    std::fs::remove_file(path).unwrap();
    prepared.first_beat = 0.25;
    let prepared = Arc::new(prepared);
    let receipt = crate::loader::StoppedLoad::new();
    input
        .send(Command::LoadStopped {
            deck: 1,
            track: prepared.clone(),
            receipt: receipt.clone(),
        })
        .ok()
        .unwrap();
    run(&mut engine, 0.01);
    assert_eq!(receipt.state(), crate::live_receipt::State::Committed);
    assert_eq!(engine.decks[1].track.as_ref().unwrap().id, 42);
    assert_eq!(reg.get("[Channel2]", "cue_point").unwrap().get(), 0.25);
    assert_eq!(engine.decks[1].seconds(), 0.25);
    assert!(!reg.get("[Channel2]", "play").unwrap().get_bool());
    assert!(Arc::ptr_eq(
        engine.decks[0].track.as_ref().unwrap(),
        &outgoing
    ));
    assert!(reg.get("[Channel1]", "play").unwrap().get_bool());

    let receipt = crate::loader::StoppedLoad::new();
    input
        .send(Command::LoadStopped {
            deck: 1,
            track: outgoing.clone(),
            receipt: receipt.clone(),
        })
        .ok()
        .unwrap();
    reg.get("[Channel2]", "play").unwrap().set_bool(true);
    run(&mut engine, 0.01);
    assert_eq!(receipt.state(), crate::live_receipt::State::Rejected);
    assert!(Arc::ptr_eq(
        engine.decks[1].track.as_ref().unwrap(),
        &prepared
    ));
    assert!(reg.get("[Channel2]", "play").unwrap().get_bool());
}

#[test]
fn live_load_cancelled_or_stale_before_callback_preserves_previous_track() {
    let (reg, mut engine, mut input) = setup();
    let existing = tone_track(440.0, "A");
    load(&mut input, 1, existing.clone());
    run(&mut engine, 0.01);
    for stale in [false, true] {
        let next = tone_track(220.0, "B");
        let receipt = crate::loader::StoppedLoad::new();
        let generation = Arc::new(std::sync::atomic::AtomicU64::new(1));
        assert!(receipt.bind_generation(generation.clone(), 1));
        input
            .send(Command::LoadStopped {
                deck: 1,
                track: next,
                receipt: receipt.clone(),
            })
            .ok()
            .unwrap();
        if stale {
            generation.store(2, std::sync::atomic::Ordering::Release);
        } else {
            assert!(receipt.cancel());
        }
        run(&mut engine, 0.01);
        assert_eq!(receipt.state(), crate::live_receipt::State::Rejected);
        assert!(Arc::ptr_eq(
            engine.decks[1].track.as_ref().unwrap(),
            &existing
        ));
        assert!(!reg.get("[Channel2]", "play").unwrap().get_bool());
    }
}
