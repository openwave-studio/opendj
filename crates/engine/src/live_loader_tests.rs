#[test]
fn live_load_publishes_the_id_only_after_audio_commit() {
    let path = std::env::temp_dir().join(format!("opendj-live-loader-{}.wav", std::process::id()));
    crate::decode::tests::write_wav(&path, 8_000, 1, &[0; 8_000]);
    let mut track = (*crate::synth::sample_library()[0]).clone();
    track.id = 73;
    track.source = Source::File(path.clone());
    track.info.fixed_grid = true;
    track.set_grid(BeatGrid::constant(120.0, 0.25));
    let reg = ControlRegistry::new();
    let (engine, input) = Engine::new(&reg, 48_000.0);
    let mut engine = Box::new(engine);
    let loaded: LoadedTracks = Default::default();
    let (requests, rx) = mpsc::channel();
    let worker = {
        let loaded = loaded.clone();
        std::thread::spawn(move || run(rx, input, loaded, Default::default()))
    };
    let receipt = StoppedLoad::new();
    requests
        .send(LoadRequest {
            deck: 1,
            track: Arc::new(track),
            stopped: Some(receipt.clone()),
        })
        .unwrap();
    assert!(loaded.read().unwrap()[1].is_none());
    run_until(&mut engine, || receipt.state().terminal());
    assert_eq!(receipt.state(), crate::live_receipt::State::Published);
    let track = loaded.read().unwrap()[1].clone().unwrap();
    assert_eq!(track.id, 73);
    assert!(track.audio.as_ref().unwrap().is_complete());
    let cue = reg.get("[Channel2]", "cue_point").unwrap().get();
    let duration = reg.get("[Channel2]", "duration").unwrap().get();
    let position = reg.get("[Channel2]", "playposition").unwrap().get() * duration;
    assert!((cue - 0.25).abs() < 1e-6);
    assert!((cue - position).abs() < 1e-6);
    drop(requests);
    worker.join().unwrap();
    std::fs::remove_file(path).unwrap();
}
