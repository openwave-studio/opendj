#[test]
fn bound_live_load_publishes_to_blank_and_previously_stopped_deck_with_other_playing() {
    let path = std::env::temp_dir().join(format!(
        "opendj-live-bound-loader-{}.wav",
        std::process::id()
    ));
    crate::decode::tests::write_wav(&path, 8000, 1, &[0; 8000]);
    let reg = ControlRegistry::new();
    let (engine, mut input) = Engine::new(&reg, 48000.0);
    let mut engine = Box::new(engine);
    let mut outgoing = (*crate::synth::sample_library()[0]).clone();
    outgoing.id = 71;
    outgoing.duration = 120.0;
    outgoing.audio = Some(Arc::new(Audio::from_frames(8000, vec![[0.01; 2]; 960_000])));
    outgoing.set_grid(BeatGrid::constant(120.0, 0.25));
    input
        .send(Command::Load {
            deck: 0,
            track: Arc::new(outgoing),
        })
        .ok()
        .unwrap();
    let mut buf = vec![0.0f32; 1024];
    engine.process(&mut buf, 2);
    reg.get("[Channel1]", "play").unwrap().set_bool(true);
    engine.process(&mut buf, 2);
    let loaded: LoadedTracks = Default::default();
    let (requests, rx) = mpsc::channel();
    let worker = {
        let loaded = loaded.clone();
        std::thread::spawn(move || run(rx, input, loaded, Default::default()))
    };
    for id in [73, 74] {
        let mut track = (*crate::synth::sample_library()[0]).clone();
        track.id = id;
        track.source = Source::File(path.clone());
        track.info.fixed_grid = true;
        track.set_grid(BeatGrid::constant(120.0, 0.25));
        let receipt = StoppedLoad::new();
        assert!(crate::live_guard::bind_transport(&receipt, &reg, 1));
        assert!(receipt.begin_preparation());
        requests
            .send(LoadRequest {
                deck: 1,
                track: Arc::new(track),
                stopped: Some(receipt.clone()),
            })
            .unwrap();
        run_until(&mut engine, || {
            receipt.state().terminal() && !receipt.preparation_active()
        });
        assert_eq!(receipt.state(), crate::live_receipt::State::Published);
        assert_eq!(loaded.read().unwrap()[1].as_ref().unwrap().id, id);
        assert!(reg.get("[Channel1]", "play").unwrap().get_bool());
        assert!(!reg.get("[Channel2]", "play").unwrap().get_bool());
        assert!((reg.get("[Channel2]", "cue_point").unwrap().get() - 0.25).abs() < 1e-6);
    }
    drop(requests);
    worker.join().unwrap();
    std::fs::remove_file(path).unwrap();
}

#[test]
fn reader_holding_loaded_slot_cannot_observe_a_new_published_receipt_with_old_slot() {
    let path = std::env::temp_dir().join(format!(
        "opendj-live-snapshot-loader-{}.wav",
        std::process::id()
    ));
    crate::decode::tests::write_wav(&path, 8000, 1, &[0; 8000]);
    let reg = ControlRegistry::new();
    let (engine, input) = Engine::new(&reg, 48000.0);
    let mut engine = Box::new(engine);
    let loaded: LoadedTracks = Default::default();
    let mut track = (*crate::synth::sample_library()[0]).clone();
    track.id = 75;
    track.source = Source::File(path.clone());
    track.info.fixed_grid = true;
    track.set_grid(BeatGrid::constant(120.0, 0.25));
    let (requests, rx) = mpsc::channel();
    let worker = {
        let loaded = loaded.clone();
        std::thread::spawn(move || run(rx, input, loaded, Default::default()))
    };
    let receipt = StoppedLoad::new();
    let read = loaded.read().unwrap();
    assert!(read[1].is_none());
    requests
        .send(LoadRequest {
            deck: 1,
            track: Arc::new(track),
            stopped: Some(receipt.clone()),
        })
        .unwrap();
    run_until(&mut engine, || {
        receipt.state() == crate::live_receipt::State::Committed || receipt.state().terminal()
    });
    assert_eq!(receipt.state(), crate::live_receipt::State::Committed);
    assert!(read[1].is_none());
    drop(read);
    run_until(&mut engine, || receipt.state().terminal());
    let read = loaded.read().unwrap();
    assert_eq!(receipt.state(), crate::live_receipt::State::Published);
    assert_eq!(read[1].as_ref().unwrap().id, 75);
    drop(read);
    drop(requests);
    worker.join().unwrap();
    std::fs::remove_file(path).unwrap();
}
