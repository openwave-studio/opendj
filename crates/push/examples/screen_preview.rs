//! Push 2's screen without a Push: plays the demo set with an audio loop
//! added, renders the Device, Mix and Scales pages and Clip mode's views
//! into one PNG, and prints how long a frame takes to draw and encode.
//!
//! `cargo run --release -p opendj-push --example screen_preview -- out.png`

use std::sync::Arc;
use std::time::{Duration, Instant};

use opendj_push::display::{self, Frame, HEIGHT, WIDTH};
use opendj_push::surface::{Mode, Surface};
use opendj_push::wave::Style;
use opendj_studio_engine::clip::{demo_set, AudioClip, Clip, Sound, Track, SCENES};
use opendj_studio_engine::control::{Controls, Mix};
use opendj_studio_engine::engine::Studio;

const RATE: f64 = 48_000.0;
const TEMPO: f64 = 124.0;

/// Eight bars of a made-up house loop: kicks, off-beat bass, hats, and a
/// breakdown in bar 7.
fn loop_audio() -> opendj_engine::track::Audio {
    let beat = (RATE * 60.0 / TEMPO) as usize;
    let frames = beat * 32;
    let mut out = Vec::with_capacity(frames);
    let mut seed = 1u32;
    for i in 0..frames {
        let b = i / beat;
        let t = (i % beat) as f32 / RATE as f32;
        let bar = b / 4;
        let breakdown = bar == 6;
        let kick = if breakdown {
            0.0
        } else {
            (-(t * 18.0)).exp()
                * (t * 2.0 * std::f32::consts::PI * (50.0 + 90.0 * (-(t * 30.0)).exp())).sin()
                * 0.95
        };
        let off = ((i + beat / 2) % beat) as f32 / RATE as f32;
        let bass = (-(off * 6.0)).exp() * (off * 2.0 * std::f32::consts::PI * 55.0).sin() * 0.45;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (seed >> 9) as f32 / (1u32 << 23) as f32 * 2.0 - 1.0;
        let hat_t = ((i + beat / 2) % (beat / 2)) as f32 / RATE as f32;
        let hats = noise * (-(hat_t * 60.0)).exp() * if bar >= 2 { 0.35 } else { 0.12 };
        let riser = if breakdown {
            noise * (i % (beat * 4)) as f32 / (beat * 4) as f32 * 0.5
        } else {
            0.0
        };
        let x = kick + bass + hats + riser;
        out.push([x, x]);
    }
    opendj_engine::track::Audio::from_frames(RATE as u32, out)
}

/// A 124 BPM house track on a DJ deck: its waveform bins (kicks in the
/// lows, hats in the highs, a breakdown) for the deck lane.
fn deck_track() -> opendj_engine::Track {
    use opendj_engine::track::{Waveform, WAVEFORM_RATE};
    let seconds = 240.0;
    let beat = 60.0 / TEMPO;
    let bins: Vec<[u8; 8]> = (0..(seconds * WAVEFORM_RATE) as usize)
        .map(|i| {
            let t = i as f64 / WAVEFORM_RATE;
            let in_beat = (t % beat) / beat;
            let bar = (t / (beat * 4.0)) as usize;
            let breakdown = (32..40).contains(&(bar % 48));
            let kick = if breakdown {
                0.0
            } else {
                (-in_beat * 6.0).exp()
            };
            let off = (t / beat * 2.0) % 1.0;
            let hat = if off > 0.5 {
                0.35 * (-(off - 0.5) * 12.0).exp()
            } else {
                0.05
            };
            let mid =
                0.12 + 0.1 * (t * 0.7).sin().abs() + 0.15 * (-((t / beat + 0.5) % 1.0) * 5.0).exp();
            let b = |v: f64| (v.clamp(0.0, 1.0).sqrt() * 255.0) as u8;
            let (lo, mi, hi) = (
                kick * 0.95,
                mid * if breakdown { 1.2 } else { 0.8 },
                hat * 0.7,
            );
            let pk = lo.max(mi).max(hi);
            [
                b(lo),
                b(mi),
                b(hi),
                b(pk),
                b(lo * 0.7),
                b(mi * 0.7),
                b(hi * 0.6),
                b(pk * 0.7),
            ]
        })
        .collect();
    let mut t = opendj_engine::Track::streamed("preview", "1", "Preview", "Night Drive");
    t.bpm = TEMPO;
    t.first_beat = 0.0;
    t.duration = seconds;
    t.waveform = Arc::new(Waveform::from_finest(WAVEFORM_RATE, bins));
    t
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "clip-preview.png".into());
    let mut set = demo_set();
    let mut clip = Clip::new("House loop", 32.0, vec![]);
    clip.audio = Some(AudioClip {
        path: "house-loop.wav".into(),
        data: Some(Arc::new(loop_audio())),
        stream: None,
        warp: Vec::new(),
        start: 0.0,
        gain: 1.0,
        vinyl: false,
        pitch: 0.0,
        begin: None,
        once: false,
    });
    let mut slots = vec![None; SCENES];
    slots[0] = Some(clip);
    set.push(Track::new("Loop", Sound::Audio, slots));
    let (mut s, r) = Studio::new(&set, RATE, TEMPO);
    let colors = [0xff8a65, 0x4fc3f7, 0xb69cff, 0xf48fb1, 0x8ee07a];
    let c = Controls::new(&set, &colors, r.commands, r.monitor.clone());
    let loop_track = set.len() - 1;
    c.launch_scene(3);
    c.launch(loop_track, 0);
    let mut renderer = display::Renderer::new().expect("off-screen renderer");

    // Deck 1 plays a track 64 beats in.
    let loaded: opendj_engine::LoadedTracks = Default::default();
    loaded.write().unwrap()[0] = Some(Arc::new(deck_track()));
    let visual = Arc::new(opendj_engine::VisualPositions::default());
    let deck_start = Instant::now();
    visual.publish(0, 64.0 * 60.0 / TEMPO, 1.0, deck_start);
    // Deck 2 plays an instrument (a hardware synth, say).
    let instruments: opendj_push::DeckInstruments = Default::default();
    let synth = Arc::new(opendj_engine::InstrumentView::default());
    instruments.write().unwrap()[1] = Some(opendj_push::DeckInstrument {
        view: synth.clone(),
        name: "MicroFreak · Pad 12".into(),
    });
    renderer.decks = Some(opendj_push::Decks {
        loaded,
        visual: visual.clone(),
        instruments,
    });
    let mut surface = Surface::new();
    // `large`: Push 2's stock-sized type in place of the dense default.
    surface.larger_text = std::env::args().nth(2).as_deref() == Some("large");
    let mut out = vec![[0.0; 2]; 800];
    let mut frames = Vec::new();
    let mut times = Vec::new();
    // Plays the set on in real time while the screen draws at 60 fps.
    let mut run = |surface: &Surface, ms: u64, renderer: &mut display::Renderer| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(ms) {
            s.process(&mut out);
            visual.publish(
                0,
                64.0 * 60.0 / TEMPO + deck_start.elapsed().as_secs_f64(),
                1.0,
                Instant::now(),
            );
            let t = Instant::now();
            renderer.update(&c, surface);
            renderer.draw();
            let bytes = renderer.frame().encode();
            std::hint::black_box(bytes);
            times.push(t.elapsed());
            std::thread::sleep(Duration::from_millis(16));
        }
        renderer.frame().rgb()
    };
    c.select_track(1);
    c.set_mix(1, Mix::Pan, 0.35);
    c.set_mix(2, Mix::Volume, 0.8);
    for mode in [
        Mode::Device,
        Mode::Mix(Mix::Volume),
        Mode::Mix(Mix::Pan),
        Mode::Scales,
    ] {
        surface.mode = mode;
        frames.push(run(&surface, 1200, &mut renderer));
    }
    surface.mode = Mode::Clip;
    let shots: [(usize, Style, usize, u64); 6] = [
        (loop_track, Style::Wave, 3, 1500),
        (loop_track, Style::Wave, 5, 1200),
        (3, Style::Wave, 3, 6000),
        (2, Style::Wave, 3, 6000),
        (3, Style::Split, 3, 1000),
        (3, Style::Scope, 2, 1000),
    ];
    for (track, style, zoom, ms) in shots {
        c.select_track(track);
        surface.clip.style = style;
        if style == Style::Scope {
            surface.clip.scope_zoom = zoom;
        } else {
            surface.clip.zoom = zoom;
        }
        frames.push(run(&surface, ms, &mut renderer));
    }
    // Deck 1 over the Session's loop, then over the played lead.
    surface.has_decks = true;
    surface.clip.style = Style::Wave;
    surface.clip.zoom = 3;
    surface.clip.deck = Some(0);
    for track in [loop_track, 3] {
        c.select_track(track);
        frames.push(run(&surface, 2500, &mut renderer));
    }
    // Deck 2's synth over the lead: a plucked saw chord, fed in real
    // time as its audio thread would.
    let feeder = std::thread::spawn(move || {
        let mut t = 0usize;
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(2600) {
            let buf: Vec<f32> = (0..400)
                .map(|_| {
                    t += 1;
                    let beat = t as f32 / (RATE as f32 * 60.0 / TEMPO as f32);
                    let env = (-(beat.fract()) * 4.0).exp();
                    let saw = |hz: f32| (t as f32 * hz / RATE as f32).fract() - 0.5;
                    env * 0.5 * (saw(110.0) + 0.6 * saw(164.8) + 0.4 * saw(220.0))
                })
                .collect();
            synth.feed(&buf, 1 << 45 | 1 << 52 | 1 << 57, RATE as f32);
            std::thread::sleep(Duration::from_micros(8333));
        }
    });
    surface.clip.deck = Some(1);
    frames.push(run(&surface, 2500, &mut renderer));
    feeder.join().unwrap();
    let _ = Frame::new();
    times.sort();
    let pct = |p: f64| times[((times.len() - 1) as f64 * p) as usize];
    println!(
        "{} frames: median {:?}, 95% {:?}, worst {:?} to draw + encode one frame (Push takes up to 60 a second: 16.7 ms each)",
        times.len(),
        pct(0.5),
        pct(0.95),
        pct(1.0)
    );
    println!("strip alone, last frame: {:?}", renderer.waves.draw_time);
    let gap = 12;
    let height = HEIGHT * frames.len() + gap * (frames.len() - 1);
    let mut rgb = vec![40u8; WIDTH * height * 3];
    for (i, f) in frames.iter().enumerate() {
        let start = i * (HEIGHT + gap) * WIDTH * 3;
        rgb[start..start + f.len()].copy_from_slice(f);
    }
    let file = std::fs::File::create(&path).expect("create the PNG");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), WIDTH as u32, height as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(&rgb))
        .expect("write the PNG");
    println!("wrote {path}");
}
