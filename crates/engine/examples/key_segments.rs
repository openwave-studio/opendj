//! Finds where a track's key changes:
//! `cargo run --release -p opendj-engine --example key_segments -- FILE...`
//!
//! Scores every key in short windows with both detectors, then picks one key
//! per window with a Viterbi pass that charges for each change, so a key only
//! changes when the music stays in the new one for a while.

use std::path::Path;

use opendj_engine::{analysis, decode, key::Key, keynet};

/// qm-dsp's profiles folded to 12 pitch classes, C first.
const MAJOR: [f64; 12] = [
    0.1271, 0.0373, 0.1241, 0.0333, 0.1266, 0.0875, 0.0566, 0.1257, 0.0377, 0.1068, 0.0366, 0.1006,
];
const MINOR: [f64; 12] = [
    0.1356, 0.0350, 0.1096, 0.1057, 0.0528, 0.1083, 0.0417, 0.1324, 0.0735, 0.0637, 0.0825, 0.0591,
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let win: f64 = flag(&args, "--window").unwrap_or(8.0);
    let penalty: f64 = flag(&args, "--penalty").unwrap_or(6.0);
    for path in args
        .iter()
        .filter(|a| !a.starts_with("--") && a.parse::<f64>().is_err())
    {
        let audio = match decode::decode(Path::new(path)) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("{e}");
                continue;
            }
        };
        let a = analysis::analyse(&audio, None);
        let bar = 240.0 / a.bpm.max(1.0);
        println!(
            "{path}\n  {:.1} s, {:.2} BPM, whole-track key {}",
            audio.duration(),
            a.bpm,
            a.key.map(|k| k.name()).unwrap_or_default()
        );
        let bar_of = |t: f64| ((t - a.first_beat) / bar).floor() as i64 + 1;

        // Standard: the chroma timeline the analysis keeps, windowed.
        let chroma = &a.waveform.chroma;
        let step = 1.0 / chroma.per_second;
        let per_win = (win / step).round().max(1.0) as usize;
        let mut std_scores = Vec::new();
        let mut t = 0usize;
        while t < chroma.steps.len() {
            let end = (t + per_win).min(chroma.steps.len());
            let mut sum = [0.0f64; 12];
            for s in &chroma.steps[t..end] {
                for (c, v) in sum.iter_mut().zip(s) {
                    *c += *v as f64;
                }
            }
            std_scores.push((t as f64 * step, correlations(&sum)));
            t += per_win;
        }

        // Neural: KeyNet on the matching stretch of its spectrogram.
        let sr = audio.sample_rate as f64;
        let mut spec = keynet::Spectrogram::new(sr);
        for f in audio.decoded_chunks().flatten() {
            spec.push((f[0] + f[1]) * 0.5);
        }
        let frames = spec.frames();
        let fps = 5.0;
        let per = (win * fps).round() as usize;
        let mut nn_scores = Vec::new();
        let mut i = 0;
        while i < frames.len() {
            // Each window sees a little context either side.
            let lo = i.saturating_sub(per / 2);
            let hi = (i + per + per / 2).min(frames.len());
            if let Some(s) = keynet::scores_of(&frames[lo..hi]) {
                let mut by_key = [0.0f64; 24];
                for (c, v) in s.iter().enumerate() {
                    by_key[key_index(keynet::class_key(c))] = *v as f64;
                }
                nn_scores.push((i as f64 / fps, by_key));
            }
            i += per;
        }

        // Bar by bar: KeyNet on each bar with a bar of context either side,
        // relative major/minor folded into one key signature, at least
        // `min_bars` per segment.
        let min_bars = flag(&args, "--min-bars").unwrap_or(4.0) as usize;
        let mut bars = Vec::new();
        let mut b = a.first_beat.max(0.0);
        while b < audio.duration() {
            let lo = (((b - bar) * fps).max(0.0)) as usize;
            let hi = (((b + 2.0 * bar) * fps) as usize).min(frames.len());
            if lo < hi {
                if let Some(s) = keynet::scores_of(&frames[lo..hi]) {
                    let mut by_key = [0.0f64; 24];
                    for (c, v) in s.iter().enumerate() {
                        by_key[key_index(keynet::class_key(c))] = *v as f64;
                    }
                    bars.push((b, by_key));
                }
            }
            b += bar;
        }
        let sigs = signatures(&bars, min_bars, penalty);
        println!("  Bar by bar, key signatures, min {min_bars} bars (penalty {penalty}):");
        let mut start = 0;
        for j in 1..=sigs.len() {
            if j == sigs.len() || sigs[j] != sigs[start] {
                // The mode the segment leans to.
                let (mut maj, mut min) = (0.0, 0.0);
                for (_, s) in &bars[start..j] {
                    maj += s[sigs[start]];
                    min += s[(sigs[start] + 9) % 12 + 12];
                }
                let k = if min > maj {
                    (sigs[start] + 9) % 12 + 12
                } else {
                    sigs[start]
                };
                let t0 = bars[start].0;
                let t1 = bars.get(j).map(|s| s.0).unwrap_or(audio.duration());
                let shift = if start > 0 {
                    let d = (sigs[start] as i32 - sigs[start - 1] as i32).rem_euclid(12);
                    let d = if d > 6 { d - 12 } else { d };
                    format!("  ({d:+} semitones)")
                } else {
                    String::new()
                };
                println!(
                    "    {:>6} - {:>6}  bars {:>3}-{:<3}  {:<4} {}{shift}",
                    clock(t0),
                    clock(t1),
                    start + 1,
                    j,
                    index_key(k).name(),
                    index_key(k).camelot()
                );
                start = j;
            }
        }

        for (name, scores, scale) in [("Standard", &std_scores, 20.0), ("Neural", &nn_scores, 1.0)]
        {
            println!("  {name} ({win} s windows), raw:");
            let raw: Vec<String> = scores
                .iter()
                .map(|(_, s)| short(index_key(argmax(s))))
                .collect();
            println!("    {}", raw.join(" "));
            let path = viterbi(scores, penalty, scale);
            println!("  {name} smoothed (penalty {penalty}):");
            let mut start = 0;
            for j in 1..=path.len() {
                if j == path.len() || path[j] != path[start] {
                    let t0 = scores[start].0;
                    let t1 = scores.get(j).map(|s| s.0).unwrap_or(audio.duration());
                    println!(
                        "    {:>6} - {:>6}  bars {:>3}-{:<3}  {:<4} {}",
                        clock(t0),
                        clock(t1),
                        bar_of(t0),
                        bar_of(t1) - 1,
                        index_key(path[start]).name(),
                        index_key(path[start]).camelot()
                    );
                    start = j;
                }
            }
        }
    }
}

fn flag(args: &[String], name: &str) -> Option<f64> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1)?.parse().ok()
}

fn correlations(chroma: &[f64; 12]) -> [f64; 24] {
    let centre = |v: &[f64; 12]| {
        let m = v.iter().sum::<f64>() / 12.0;
        v.map(|x| x - m)
    };
    let d = centre(chroma);
    let (ma, mi) = (centre(&MAJOR), centre(&MINOR));
    let mut out = [0.0; 24];
    for tonic in 0..12 {
        for (p, minor) in [(&ma, false), (&mi, true)] {
            let (mut n, mut a, mut b) = (0.0, 0.0, 0.0);
            for (i, x) in d.iter().enumerate() {
                let y = p[(i + 12 - tonic) % 12];
                n += x * y;
                a += x * x;
                b += y * y;
            }
            out[tonic + if minor { 12 } else { 0 }] = n / (a * b).sqrt().max(1e-12);
        }
    }
    out
}

fn key_index(k: Key) -> usize {
    k.tonic as usize + if k.minor { 12 } else { 0 }
}

fn index_key(i: usize) -> Key {
    Key {
        tonic: (i % 12) as u8,
        minor: i >= 12,
    }
}

fn argmax(s: &[f64; 24]) -> usize {
    (0..24).fold(0, |b, i| if s[i] > s[b] { i } else { b })
}

fn short(k: Key) -> String {
    k.camelot()
}

/// One key per window: the best total score, less `penalty` per change.
/// Scores are multiplied by `scale` first so both detectors share a penalty.
fn viterbi(scores: &[(f64, [f64; 24])], penalty: f64, scale: f64) -> Vec<usize> {
    if scores.is_empty() {
        return Vec::new();
    }
    let mut best: Vec<f64> = scores[0].1.iter().map(|s| s * scale).collect();
    let mut back = vec![[0usize; 24]; scores.len()];
    for (t, (_, s)) in scores.iter().enumerate().skip(1) {
        let (top, top_i) =
            (0..24).fold(
                (f64::MIN, 0),
                |b, i| if best[i] > b.0 { (best[i], i) } else { b },
            );
        let mut next = vec![0.0; 24];
        for k in 0..24 {
            let (stay, switch) = (best[k], top - penalty);
            let (v, from) = if stay >= switch {
                (stay, k)
            } else {
                (switch, top_i)
            };
            next[k] = v + s[k] * scale;
            back[t][k] = from;
        }
        best = next;
    }
    let mut k = (0..24).fold(0, |b, i| if best[i] > best[b] { i } else { b });
    let mut path = vec![0; scores.len()];
    for t in (0..scores.len()).rev() {
        path[t] = k;
        k = back[t][k];
    }
    path
}

fn clock(t: f64) -> String {
    format!("{}:{:04.1}", (t / 60.0) as u32, t % 60.0)
}

/// One major key per bar standing for its key signature (it and its relative
/// minor score together), changing at most once per `min_bars` bars.
fn signatures(bars: &[(f64, [f64; 24])], min_bars: usize, penalty: f64) -> Vec<usize> {
    let n = bars.len();
    if n == 0 {
        return Vec::new();
    }
    let sig = |s: &[f64; 24], k: usize| s[k] + s[(k + 9) % 12 + 12];
    // State: (signature, bars spent in it, capped at min_bars).
    let m = min_bars.max(1);
    let idx = |k: usize, d: usize| k * m + d - 1;
    let mut best = vec![f64::MIN; 12 * m];
    for k in 0..12 {
        best[idx(k, 1)] = sig(&bars[0].1, k);
    }
    let mut back = vec![vec![0usize; 12 * m]; n];
    for t in 1..n {
        let mut next = vec![f64::MIN; 12 * m];
        // Best state that may change key: one that has lasted min_bars.
        let (top, top_i) = (0..12).fold((f64::MIN, 0), |b, k| {
            let v = best[idx(k, m)];
            if v > b.0 {
                (v, idx(k, m))
            } else {
                b
            }
        });
        for k in 0..12 {
            let s = sig(&bars[t].1, k);
            for d in 1..=m {
                let (v, from) = if d == 1 {
                    // A change, from the best other signature.
                    let (mut v, mut f) = (top - penalty, top_i);
                    if f / m == k {
                        // The best is this key itself: take the best other.
                        let alt = (0..12).filter(|&o| o != k).fold((f64::MIN, 0), |b, o| {
                            let v = best[idx(o, m)];
                            if v > b.0 {
                                (v, idx(o, m))
                            } else {
                                b
                            }
                        });
                        v = alt.0 - penalty;
                        f = alt.1;
                    }
                    (v, f)
                } else if d < m {
                    (best[idx(k, d - 1)], idx(k, d - 1))
                } else {
                    let (a, b) = (best[idx(k, m - 1)], best[idx(k, m)]);
                    if a >= b {
                        (a, idx(k, m - 1))
                    } else {
                        (b, idx(k, m))
                    }
                };
                if v > f64::MIN / 2.0 {
                    next[idx(k, d)] = v + s;
                    back[t][idx(k, d)] = from;
                }
            }
        }
        best = next;
    }
    let mut state = (0..12 * m).fold(0, |b, i| if best[i] > best[b] { i } else { b });
    let mut out = vec![0; n];
    for t in (0..n).rev() {
        out[t] = state / m;
        state = back[t][state];
    }
    out
}
