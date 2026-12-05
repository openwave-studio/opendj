//! `opendj mapping`: controller mapping tools for authors, after the open
//! mapping spec (opendj.app/docs/spec/controller-mappings). They need no
//! library and never touch a controller.

use std::io::Write;
use std::path::{Path, PathBuf};

use opendj_controllers::format::{find_device, OpenDjMapping};
use opendj_mapping::validate::{self, Level};
use opendj_mapping::{simulate, Device, File, Mapping};

pub const HELP: &str = "openDJ controller mapping tools

  opendj mapping validate <file…> [--device <file>]
      Checks device files and mappings (version 1 or 2, or Mixxx .midi.xml)
      against the spec. Exits 1 when a file has errors.
  opendj mapping convert <file> [--to v2|mixxx] [--device <file>] [--out <file>]
      Reads a VirtualDJ mapper, Traktor .tsi, rekordbox .csv, djay Pro
      .djayMidiMapping, Mixxx .midi.xml or openDJ mapping and writes it as a
      version 2 mapping (the default) or a Mixxx .midi.xml. With a device
      file, rows get its control names. What didn't convert is listed.
  opendj mapping test <mapping> <recording> [--device <file>]
      Plays recorded MIDI through the mapping and prints what each message
      does. A recording has one message per line, 'ms status data1 data2'
      in hex after the time (250 90 0B 7F); 'state deck1.playing 1' sets app
      state; # starts a comment.

A mapping that names its device file finds it beside itself or in a
devices folder there; --device gives it instead.";

struct Args {
    plain: Vec<String>,
    device: Option<PathBuf>,
    to: Option<String>,
    out: Option<PathBuf>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        plain: Vec::new(),
        device: None,
        to: None,
        out: None,
    };
    let mut it = args.iter();
    while let Some(w) = it.next() {
        let mut value = |flag: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match w.as_str() {
            "--device" => a.device = Some(value("--device")?.into()),
            "--to" => a.to = Some(value("--to")?),
            "--out" => a.out = Some(value("--out")?.into()),
            f if f.starts_with("--") => return Err(format!("Unknown option {f}")),
            _ => a.plain.push(w.clone()),
        }
    }
    Ok(a)
}

/// Runs `opendj mapping …`; returns the exit code.
pub fn run(args: &[String]) -> i32 {
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    let Some(command) = args.first().map(String::as_str) else {
        let _ = writeln!(out, "{HELP}");
        return 0;
    };
    let result = parse(&args[1..]).and_then(|a| match command {
        "validate" => validate_files(&a, &mut out),
        "convert" => convert(&a, &mut out, &mut err),
        "test" => test(&a, &mut out, &mut err),
        "help" | "--help" | "-h" => {
            let _ = writeln!(out, "{HELP}");
            Ok(0)
        }
        other => Err(format!(
            "Unknown mapping command '{other}'. Try: opendj mapping help"
        )),
    });
    match result {
        Ok(code) => code,
        Err(e) => {
            let _ = writeln!(err, "{e}");
            2
        }
    }
}

fn read_device(path: &Path) -> Result<Device, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Device::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The device file a mapping uses: `--device`, or the one it names.
fn device_for(m: &Mapping, path: &Path, given: &Option<PathBuf>) -> Result<Option<Device>, String> {
    if let Some(d) = given {
        return read_device(d).map(Some);
    }
    let Some(name) = &m.device else {
        return Ok(None);
    };
    find_device(name, &m.sources, path.parent())
        .map(Some)
        .ok_or_else(|| {
            format!(
                "{}: the device file '{name}' wasn't found; give it with --device",
                path.display()
            )
        })
}

fn validate_files(a: &Args, out: &mut impl Write) -> Result<i32, String> {
    if a.plain.is_empty() {
        return Err("Usage: opendj mapping validate <file…> [--device <file>]".into());
    }
    let mut code = 0;
    for file in &a.plain {
        let path = Path::new(file);
        let issues = match opendj_mapping::read_file(path) {
            Err(e) => {
                let _ = writeln!(out, "{file}: error: {e}");
                code = 1;
                continue;
            }
            Ok(File::Device(d)) => validate::device(&d),
            Ok(File::Mapping(m)) => match device_for(&m, path, &a.device) {
                Ok(d) => validate::mapping(&m, d.as_ref()),
                Err(e) => {
                    let _ = writeln!(out, "{e}");
                    code = 1;
                    continue;
                }
            },
        };
        if issues.iter().any(|i| i.level == Level::Error) {
            code = 1;
        }
        if issues.is_empty() {
            let _ = writeln!(out, "{file}: ok");
        }
        for i in &issues {
            let _ = writeln!(out, "{file}: {i}");
        }
    }
    Ok(code)
}

/// Any mapping file as version 2, with notes on what didn't come across.
fn read_any(path: &Path) -> Result<(Mapping, Vec<String>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name.ends_with(".opendj-mapping") || name.ends_with(".midi.xml") {
        let text = String::from_utf8_lossy(&bytes);
        return match opendj_mapping::read_str(&text)? {
            File::Mapping(m) => Ok((m, Vec::new())),
            File::Device(_) => Err(format!("{}: is a device file", path.display())),
        };
    }
    let import = opendj_controllers::import::import_file(path)?;
    let mut notes = import.notes.clone();
    if import.mappings.len() > 1 {
        notes.push(format!(
            "The file has {} controllers; converting the first ({}).",
            import.mappings.len(),
            import.mappings[0].name
        ));
    }
    let first: &OpenDjMapping = import
        .mappings
        .first()
        .ok_or_else(|| format!("{}: no controller mapping in it", path.display()))?;
    for r in first.rows.iter().filter(|r| r.off) {
        let what = if r.original.is_empty() {
            &r.name
        } else {
            &r.original
        };
        notes.push(format!("{} {what}: {}", r.midi.text(), r.note));
    }
    let m = Mapping::from_value(first.to_json())?;
    Ok((m, notes))
}

fn convert(a: &Args, out: &mut impl Write, err: &mut impl Write) -> Result<i32, String> {
    let [file] = a.plain.as_slice() else {
        return Err(
            "Usage: opendj mapping convert <file> [--to v2|mixxx] [--device <file>] [--out <file>]"
                .into(),
        );
    };
    let path = Path::new(file);
    let (mut m, mut notes) = read_any(path)?;
    let device = match &a.device {
        Some(d) => Some(read_device(d)?),
        None => device_for(&m, path, &None).ok().flatten(),
    };
    if let (Some(d), None) = (&device, &m.device) {
        let n = opendj_mapping::upgrade::name_controls(&mut m, d);
        notes.push(format!(
            "{n} rows, lights and modifiers got {}'s control names.",
            d.name
        ));
    }
    let text = match a.to.as_deref().unwrap_or("v2") {
        "v2" | "opendj" => m.to_json(),
        "mixxx" => {
            let (xml, report) = opendj_mapping::mixxx::write(&m, device.as_ref());
            notes.extend(report);
            xml
        }
        other => return Err(format!("--to {other}: use v2 or mixxx")),
    };
    match &a.out {
        Some(p) => std::fs::write(p, &text).map_err(|e| format!("{}: {e}", p.display()))?,
        None => {
            let _ = write!(out, "{text}");
        }
    }
    if !notes.is_empty() {
        let _ = writeln!(err, "Not converted or changed ({}):", notes.len());
        for n in &notes {
            let _ = writeln!(err, "  {n}");
        }
    }
    Ok(0)
}

fn test(a: &Args, out: &mut impl Write, err: &mut impl Write) -> Result<i32, String> {
    let [mapping, recording] = a.plain.as_slice() else {
        return Err("Usage: opendj mapping test <mapping> <recording> [--device <file>]".into());
    };
    let path = Path::new(mapping);
    let m = match opendj_mapping::read_file(path)? {
        File::Mapping(m) => m,
        File::Device(_) => return Err(format!("{mapping}: is a device file")),
    };
    let device = device_for(&m, path, &a.device)?;
    let text = std::fs::read_to_string(recording).map_err(|e| format!("{recording}: {e}"))?;
    let events = simulate::read_recording(&text)?;
    let mut player = simulate::Player::new(&m, device.as_ref());
    for line in &player.report {
        let _ = writeln!(err, "{line}");
    }
    for acted in player.play(&events) {
        let _ = writeln!(out, "{acted}");
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Args {
        parse(&words.iter().map(|w| w.to_string()).collect::<Vec<_>>()).unwrap()
    }

    fn spec_examples() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../website/schema/controller-mapping/2/examples")
    }

    #[test]
    fn validates_the_spec_examples() {
        let dir = spec_examples();
        let files: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path().display().to_string())
            .filter(|p| !p.contains("my-example"))
            .collect();
        let refs: Vec<&str> = files.iter().map(String::as_str).collect();
        let mut out = Vec::new();
        let code = validate_files(&args(&refs), &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(code, 0, "{text}");
        assert!(text.contains(": ok"));
    }

    #[test]
    fn converts_a_mixxx_mapping_and_tests_it() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../res/controllers");
        let xml = std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.to_string_lossy().contains("DDJ-FLX4")
                    && p.to_string_lossy().ends_with(".midi.xml")
            })
            .unwrap();
        let tmp = std::env::temp_dir().join(format!("opendj-mapping-cli-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let v2 = tmp.join("flx4.opendj-mapping");
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let a = args(&[xml.to_str().unwrap(), "--out", v2.to_str().unwrap()]);
        assert_eq!(convert(&a, &mut out, &mut err).unwrap(), 0);
        let m = Mapping::from_json(&std::fs::read_to_string(&v2).unwrap()).unwrap();
        assert!(!m.rows.is_empty());
        // Back to Mixxx.
        let a = args(&[v2.to_str().unwrap(), "--to", "mixxx"]);
        let mut xml_out = Vec::new();
        assert_eq!(convert(&a, &mut xml_out, &mut err).unwrap(), 0);
        assert!(String::from_utf8(xml_out)
            .unwrap()
            .contains("<MixxxControllerPreset"));
        // Play a press of the first bound row's message.
        let row = m
            .rows
            .iter()
            .find(|r| r.bind.is_some() && r.midi.as_deref().is_some_and(|t| t.starts_with('9')))
            .unwrap();
        let rec = tmp.join("rec.txt");
        std::fs::write(&rec, format!("0 {} 7F\n", row.midi.as_deref().unwrap())).unwrap();
        let a = args(&[v2.to_str().unwrap(), rec.to_str().unwrap()]);
        let mut played = Vec::new();
        assert_eq!(test(&a, &mut played, &mut err).unwrap(), 0);
        let played = String::from_utf8(played).unwrap();
        assert!(played.contains("press"), "{played}");
        std::fs::remove_dir_all(&tmp).ok();
    }
}
