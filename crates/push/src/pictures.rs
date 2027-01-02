//! Device pictures on Push 2's Device page, as Live draws for its own
//! devices: a filter's curve and an envelope's shape, drawn from the knobs
//! the page shows, over the knobs that set them.
//!
//! Knobs are recognised by name (Cutoff, Resonance; Attack, Decay,
//! Sustain, Release), so the pictures appear for the studio's own synths
//! and for plug-ins that use those names alike. Drawn on the CPU into an
//! RGB strip the screen shows as an image.

/// The strip's size: the screen's width, over the compact knobs; its
/// height with the dense type, and under larger text.
pub const W: usize = 960;
pub const H: usize = 72;
pub const H_LARGE: usize = 56;
const COL: usize = 120;

/// One knob as the picture needs it.
pub struct Knob<'a> {
    pub name: &'a str,
    pub value: f32,
}

/// What a page's knobs make a picture of, and the columns it spans.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Picture {
    Filter {
        cutoff: f32,
        resonance: f32,
    },
    Envelope {
        attack: f32,
        decay: f32,
        sustain: f32,
        release: f32,
    },
}

fn find(knobs: &[Knob], names: &[&str]) -> Option<usize> {
    knobs.iter().position(|k| {
        let n = k.name.to_lowercase();
        names
            .iter()
            .any(|w| n == *w || n.starts_with(&format!("{w} ")) || n.contains(&format!(" {w}")))
    })
}

/// The pictures a page's knobs make, each with the first and last column
/// it covers.
fn pictures(knobs: &[Knob]) -> Vec<(Picture, usize, usize)> {
    let mut out = Vec::new();
    if let Some(c) = find(knobs, &["cutoff", "freq", "frequency", "filter"]) {
        let r = find(knobs, &["resonance", "reso", "res", "q"]);
        let cols = [Some(c), r];
        let (lo, hi) = span(&cols);
        out.push((
            Picture::Filter {
                cutoff: knobs[c].value,
                resonance: r.map_or(0.0, |r| knobs[r].value),
            },
            lo,
            hi,
        ));
    }
    let a = find(knobs, &["attack", "att", "amp attack"]);
    let r = find(knobs, &["release", "rel", "amp release"]);
    if let (Some(a), Some(r)) = (a, r) {
        let d = find(knobs, &["decay", "dec"]);
        let s = find(knobs, &["sustain", "sus"]);
        let (lo, hi) = span(&[Some(a), d, s, Some(r)]);
        out.push((
            Picture::Envelope {
                attack: knobs[a].value,
                decay: d.map_or(0.3, |d| knobs[d].value),
                sustain: s.map_or(1.0, |s| knobs[s].value),
                release: knobs[r].value,
            },
            lo,
            hi,
        ));
    }
    // Two pictures over the same columns: keep the first.
    if out.len() == 2 && out[1].1 <= out[0].2 && out[0].1 <= out[1].2 {
        out.truncate(1);
    }
    out
}

/// The columns a picture spans: at least two.
fn span(cols: &[Option<usize>]) -> (usize, usize) {
    let c: Vec<usize> = cols.iter().flatten().copied().collect();
    let lo = c.iter().copied().min().unwrap_or(0);
    let hi = c.iter().copied().max().unwrap_or(0).max(lo + 1).min(7);
    (lo.min(hi - 1), hi)
}

/// Whether the page gets pictures (and its knobs go compact).
pub fn any(knobs: &[Knob]) -> bool {
    !pictures(knobs).is_empty()
}

/// Draws the page's pictures in `rgb` (the track's colour); None when its
/// knobs make none.
pub fn draw(knobs: &[Knob], rgb: u32, h: usize) -> Option<Vec<u8>> {
    let pics = pictures(knobs);
    if pics.is_empty() {
        return None;
    }
    let mut px = Canvas::new(h);
    let color = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
    for (p, lo, hi) in pics {
        let (x0, x1) = (lo * COL + 6, (hi + 1) * COL - 6);
        px.fill(x0, x1, 0, h, [0x13, 0x15, 0x17]);
        match p {
            Picture::Filter { cutoff, resonance } => px.filter(x0, x1, cutoff, resonance, color),
            Picture::Envelope {
                attack,
                decay,
                sustain,
                release,
            } => px.envelope(x0, x1, [attack, decay, sustain, release], color),
        }
    }
    Some(px.pixels)
}

struct Canvas {
    pixels: Vec<u8>,
    h: usize,
}

impl Canvas {
    fn new(h: usize) -> Canvas {
        let mut pixels = vec![0u8; W * h * 3];
        for (i, b) in pixels.iter_mut().enumerate() {
            *b = [0x0b, 0x0c, 0x0d][i % 3];
        }
        Canvas { pixels, h }
    }

    fn put(&mut self, x: usize, y: usize, c: [u8; 3]) {
        if x < W && y < self.h {
            let i = (y * W + x) * 3;
            self.pixels[i..i + 3].copy_from_slice(&c);
        }
    }

    fn fill(&mut self, x0: usize, x1: usize, y0: usize, y1: usize, c: [u8; 3]) {
        for y in y0..y1.min(self.h) {
            for x in x0..x1.min(W) {
                self.put(x, y, c);
            }
        }
    }

    /// A curve through one y per column: the line, and a faint fill under
    /// it.
    fn curve(&mut self, x0: usize, ys: &[f32], c: [u8; 3]) {
        let shade = c.map(|v| (v as f32 * 0.22 + 0x13 as f32 * 0.78) as u8);
        let top = 4.0;
        let bottom = (self.h - 4) as f32;
        let mut last: Option<usize> = None;
        for (i, &y) in ys.iter().enumerate() {
            let y = (top + y.clamp(0.0, 1.0) * (bottom - top)).round() as usize;
            let x = x0 + i;
            for yy in y..self.h - 4 {
                self.put(x, yy, shade);
            }
            let (a, b) = match last {
                Some(l) => (l.min(y), l.max(y)),
                None => (y, y),
            };
            for yy in a..=b {
                self.put(x, yy, c);
                self.put(x, yy + 1, c);
            }
            last = Some(y);
        }
    }

    /// A low-pass filter's response over a log frequency axis: flat, a
    /// peak at the cutoff that grows with resonance, then 24 dB/octave.
    fn filter(&mut self, x0: usize, x1: usize, cutoff: f32, resonance: f32, c: [u8; 3]) {
        let w = (x1 - x0) as f32;
        let ys: Vec<f32> = (0..x1 - x0)
            .map(|i| {
                let f = i as f32 / w; // 0..1 across ~10 octaves
                let octaves = (f - cutoff) * 10.0;
                let peak = resonance * 14.0 * (-(octaves * 2.2).powi(2)).exp();
                let roll = if octaves > 0.0 { -24.0 * octaves } else { 0.0 };
                let db = (roll + peak).max(-48.0);
                // 0 dB at 40% down; +12 dB at the top, -48 at the bottom.
                0.4 - db / 60.0 * if db > 0.0 { 2.6 } else { 1.0 } * 0.6
            })
            .collect();
        self.curve(x0, &ys, c);
        // The cutoff's place.
        let x = x0 + (cutoff * w) as usize;
        for y in (4..self.h - 4).step_by(4) {
            self.put(x, y, c.map(|v| v / 2));
        }
    }

    /// An ADSR shape: attack up, decay to the sustain level, held, then
    /// release. Times share the width by their knob positions.
    fn envelope(&mut self, x0: usize, x1: usize, [a, d, s, r]: [f32; 4], c: [u8; 3]) {
        let w = (x1 - x0) as f32;
        let (a, d, r) = (0.05 + a, 0.05 + d, 0.05 + r);
        let hold = 0.6;
        let total = a + d + hold + r;
        let ys: Vec<f32> = (0..x1 - x0)
            .map(|i| {
                let t = i as f32 / w * total;
                let level = if t < a {
                    t / a
                } else if t < a + d {
                    1.0 - (1.0 - s) * ((t - a) / d)
                } else if t < a + d + hold {
                    s
                } else {
                    s * (1.0 - (t - a - d - hold) / r).max(0.0)
                };
                1.0 - level
            })
            .collect();
        self.curve(x0, &ys, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knobs<'a>(names: &[&'a str]) -> Vec<Knob<'a>> {
        names
            .iter()
            .map(|&name| Knob { name, value: 0.5 })
            .collect()
    }

    #[test]
    fn a_synth_page_gets_a_filter_and_an_envelope() {
        let k = knobs(&[
            "Cutoff",
            "Resonance",
            "Env amount",
            "Sub",
            "Attack",
            "Decay",
            "Sustain",
            "Release",
        ]);
        let p = pictures(&k);
        assert_eq!(p.len(), 2);
        assert!(matches!(p[0], (Picture::Filter { .. }, 0, 1)));
        assert!(matches!(p[1], (Picture::Envelope { .. }, 4, 7)));
        let px = draw(&k, 0x4fc3f7, H).expect("pictures");
        assert_eq!(px.len(), W * H * 3);
    }

    #[test]
    fn other_pages_get_none() {
        assert!(!any(&knobs(&["Volume", "Pan", "Width", "Drive"])));
        // "Resonator" is not a resonance, nor "Decimate" a decay.
        assert!(!any(&knobs(&["Resonator", "Decimate"])));
    }
}
