//! Lifting script handlers out of Mixxx mappings (`src/lift.rs`), checked
//! end to end: the lifted version 2 file, loaded as openDJ loads it, must
//! act as the Mixxx file does on every message.

use std::path::Path;
use std::sync::Arc;

use opendj_control::ControlRegistry;
use opendj_controllers::default_mappings_dir;
use opendj_controllers::lift;
use opendj_controllers::Mapping;

fn registry() -> Arc<ControlRegistry> {
    static TEMPLATE: std::sync::OnceLock<Arc<ControlRegistry>> = std::sync::OnceLock::new();
    let t = TEMPLATE.get_or_init(|| {
        let reg = ControlRegistry::new();
        // Creates every engine control; the engine itself isn't run.
        let engine = opendj_engine::engine::Engine::new(&reg, 44_100.0);
        std::mem::forget(engine);
        reg
    });
    lift::copy_registry(t)
}

/// Converts `file` with lifting, writes the version 2 file beside copies
/// of its scripts, loads it back and compares it with the original.
fn round_trip(file: &str) -> (lift::Report, usize, Vec<(u8, u8)>) {
    let dir = default_mappings_dir().unwrap();
    let path = dir.join(file);
    let original = Mapping::load(&path).unwrap();
    let report = lift::lift(&original, &registry);
    let xml = std::fs::read_to_string(&path).unwrap();
    let mut v2 = opendj_mapping::mixxx::read(&xml).unwrap();
    let n = lift::apply_to_v2(&mut v2, &report.lifted);
    let out = std::env::temp_dir().join(format!("opendj-lift-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&out);
    for s in &original.scripts {
        let name = s.path.file_name().unwrap();
        std::fs::copy(&s.path, out.join(name)).unwrap();
    }
    let target = out.join(
        Path::new(file)
            .with_extension("")
            .with_extension("opendj-mapping")
            .file_name()
            .unwrap(),
    );
    std::fs::write(&target, v2.to_json()).unwrap();
    let loaded = Mapping::load(&target).unwrap();
    let diffs = lift::differences(&original, &loaded, &registry).unwrap();
    (report, n, diffs)
}

#[test]
fn ddj_flx4_lifts_and_acts_the_same() {
    let (report, n, diffs) = round_trip("Pioneer-DDJ-FLX4.midi.xml");
    eprintln!(
        "FLX4: {} scripted, {} lifted, {} rows",
        report.scripted,
        report.lifted.len(),
        n
    );
    for l in report.lifted.iter().take(10) {
        eprintln!(
            "  {:02X} {:02X} {} -> {},{} {:?}",
            l.status, l.number, l.function, l.group, l.key, l.options
        );
    }
    assert_eq!(diffs, Vec::<(u8, u8)>::new());
    assert_eq!(n, report.lifted.len());
}
