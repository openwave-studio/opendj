//! Other ways to find where phrases start, to compare with openDJ's own
//! (a fit of piecewise-constant band levels with an 8/16-bar length
//! prior). All work on the same bars ([`BarFeatures`]) and hand their cuts
//! to the same labelling ([`phrases::from_cuts`]), so only the cuts differ.
//!
//! - `fixed-N`: a cut every N bars from the first bar line, the grid
//!   arithmetic phrase counters use.
//! - `foote`: Foote's checkerboard novelty on a self-similarity matrix of
//!   all bar features (bands, kick, chroma), peaks picked at least 8 bars
//!   apart (Foote 2000; MSAF "foote").
//! - `dp-full`: openDJ's fit, but over all bar features at once (chroma and
//!   kick as dimensions of the fit, not as a bonus on cuts).
//! - `scluster`: Laplacian spectral clustering of a bar recurrence graph
//!   (McFee & Ellis 2014; MSAF "scluster"): bars that sound alike, near or
//!   far, share a cluster; a cut where the cluster changes.
//! - `sf`: Serra et al.'s structural features on 16-step bar vectors
//!   (MSAF "sf"): recurrence plot, circular time-lag matrix, Gaussian
//!   smoothing, then peaks of the column-difference novelty.
//! - `cbm`: Correlation Block-Matching (Marmoret et al. 2023; MSAF "cbm"):
//!   dynamic programming over barwise self-similarity homogeneity with a
//!   modulo-8/modulo-4 length penalty.
//! - `label-cluster`: constrained clustering of state histograms into
//!   segment labels with a minimum duration, then cuts where the label
//!   changes (MSAF "cc"): a label-clustering segmentation.

use opendj_engine::phrases::{self, BarFeatures, Params, Phrase};

/// Each bar as one vector: weighted bands, kick, then chroma scaled by
/// `chroma_weight` (zeros without chroma).
fn vectors(f: &BarFeatures, chroma_weight: f32) -> Vec<Vec<f32>> {
    phrases::feature_vectors(f, chroma_weight)
}

fn bar_seconds(f: &BarFeatures) -> f64 {
    let mut spans: Vec<f64> = f
        .starts
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|s| s.is_finite() && *s > 1e-3)
        .collect();
    if spans.is_empty() {
        return 1.0;
    }
    spans.sort_by(f64::total_cmp);
    spans[spans.len() / 2]
}

fn dist2(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

pub fn fixed(f: &BarFeatures, every: usize) -> Vec<Phrase> {
    let cuts: Vec<usize> = (0..f.levels.len()).step_by(every).collect();
    phrases::from_cuts(f, &cuts, false)
}

/// Foote novelty on a Gaussian-similarity SSM, kernel `half` bars each way.
pub fn foote(f: &BarFeatures, snap: bool) -> Vec<Phrase> {
    let v = vectors(f, 0.6);
    let n = v.len();
    let half = 8usize;
    // Similarity scale: the median squared distance between neighbours,
    // so the kernel adapts to how much the track moves.
    let mut near: Vec<f32> = (1..n).map(|i| dist2(&v[i - 1], &v[i])).collect();
    near.sort_by(f32::total_cmp);
    let mut all: Vec<f32> = Vec::new();
    for i in 0..n {
        for j in (i + 1..n).step_by(3) {
            all.push(dist2(&v[i], &v[j]));
        }
    }
    all.sort_by(f32::total_cmp);
    let scale = all.get(all.len() / 2).copied().unwrap_or(1.0).max(1e-4);
    let sim = |i: usize, j: usize| (-dist2(&v[i], &v[j]) / scale).exp();
    let mut nov = vec![0f32; n];
    for (c, o) in nov.iter_mut().enumerate().take(n).skip(1) {
        let mut s = 0.0;
        let mut wsum = 0.0;
        for a in c.saturating_sub(half)..(c + half).min(n) {
            for b in c.saturating_sub(half)..(c + half).min(n) {
                let (da, db) = (a as f32 + 0.5 - c as f32, b as f32 + 0.5 - c as f32);
                let g = (-(da * da + db * db) / (2.0 * (half as f32 / 2.0).powi(2))).exp();
                let sign = if (a < c) == (b < c) { 1.0 } else { -1.0 };
                s += sign * g * sim(a, b);
                wsum += g;
            }
        }
        *o = (s / wsum.max(1e-6)).max(0.0);
    }
    let mean = nov.iter().sum::<f32>() / n as f32;
    let sd = (nov.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n as f32).sqrt();
    let thresh = mean + 0.3 * sd;
    // Local maxima over ±4 bars above the threshold, strongest first,
    // kept at least 8 bars apart (4 from the ends).
    let mut peaks: Vec<usize> = (4..n.saturating_sub(4))
        .filter(|&i| {
            nov[i] > thresh && (i.saturating_sub(4)..(i + 5).min(n)).all(|j| nov[j] <= nov[i])
        })
        .collect();
    peaks.sort_by(|a, b| nov[*b].total_cmp(&nov[*a]));
    let mut cuts: Vec<usize> = vec![0];
    for p in peaks {
        if cuts
            .iter()
            .all(|&c| c.abs_diff(p) >= 8 || (c == 0 && p >= 4))
        {
            cuts.push(p);
        }
    }
    cuts.sort();
    phrases::from_cuts(f, &cuts, snap)
}

/// openDJ's DP over all bar features.
pub fn dp_full(f: &BarFeatures, per_section: f32, chroma_weight: f32) -> Vec<Phrase> {
    let v = vectors(f, chroma_weight);
    let n = v.len();
    let d = v[0].len();
    let mut s1 = vec![vec![0f32; d]; n + 1];
    let mut s2 = vec![0f32; n + 1];
    for i in 0..n {
        for k in 0..d {
            s1[i + 1][k] = s1[i][k] + v[i][k];
        }
        s2[i + 1] = s2[i] + v[i].iter().map(|x| x * x).sum::<f32>();
    }
    let sse = |a: usize, b: usize| {
        let len = (b - a) as f32;
        s2[b] - s2[a] - (0..d).map(|k| (s1[b][k] - s1[a][k]).powi(2)).sum::<f32>() / len
    };
    let price = |len: usize, edge: bool| -> Option<f32> {
        if len > 32 || len < if edge { 4 } else { 8 } {
            return None;
        }
        if !len.is_multiple_of(4) {
            return edge.then_some(1.2);
        }
        Some(if len.is_multiple_of(8) { 0.0 } else { 0.4 })
    };
    let mut best = vec![f32::INFINITY; n + 1];
    let mut from = vec![0usize; n + 1];
    best[0] = 0.0;
    for j in 1..=n {
        for i in j.saturating_sub(32)..j {
            if !best[i].is_finite() {
                continue;
            }
            let Some(p) = price(j - i, i == 0 || j == n) else {
                continue;
            };
            let c = best[i] + sse(i, j) + per_section + p;
            if c < best[j] {
                best[j] = c;
                from[j] = i;
            }
        }
    }
    if !best[n].is_finite() {
        return Vec::new();
    }
    let mut cuts = Vec::new();
    let mut j = n;
    while j > 0 {
        j = from[j];
        cuts.push(j);
    }
    cuts.reverse();
    phrases::from_cuts(f, &cuts, true)
}

#[allow(clippy::needless_range_loop)]
/// Eigenvalues and eigenvectors (columns) of a symmetric matrix, by cyclic
/// Jacobi rotations; ascending.
fn eigen(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0f64; n]; n];
    (0..n).for_each(|i| v[i][i] = 1.0);
    for _sweep in 0..50 {
        let off: f64 = (0..n)
            .flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| a[i][j] * a[i][j])
            .sum();
        if off < 1e-18 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() < 1e-14 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum().max(0.0).mul_add(2.0, -1.0)
                    / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (akp, akq) = (a[k][p], a[k][q]);
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p][k], a[q][k]);
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let (vkp, vkq) = (v[k][p], v[k][q]);
                    v[k][p] = c * vkp - s * vkq;
                    v[k][q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&x, &y| a[x][x].total_cmp(&a[y][y]));
    let vals = order.iter().map(|&i| a[i][i]).collect();
    let vecs = (0..n)
        .map(|r| order.iter().map(|&c| v[r][c]).collect())
        .collect();
    (vals, vecs)
}

/// k-means on rows, k-means++ seeding from a fixed seed, best of 5.
fn kmeans(x: &[Vec<f64>], k: usize) -> Vec<usize> {
    let n = x.len();
    let d2 = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| (p - q) * (p - q)).sum::<f64>();
    let mut seed = 0x9e3779b97f4a7c15u64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut best: (f64, Vec<usize>) = (f64::INFINITY, vec![0; n]);
    for _ in 0..5 {
        let mut cent: Vec<Vec<f64>> = vec![x[(rnd() * n as f64) as usize % n].clone()];
        while cent.len() < k {
            let w: Vec<f64> = x
                .iter()
                .map(|p| cent.iter().map(|c| d2(p, c)).fold(f64::INFINITY, f64::min))
                .collect();
            let total: f64 = w.iter().sum();
            let mut r = rnd() * total;
            let mut pick = n - 1;
            for (i, wi) in w.iter().enumerate() {
                r -= wi;
                if r <= 0.0 {
                    pick = i;
                    break;
                }
            }
            cent.push(x[pick].clone());
        }
        let mut lab = vec![0usize; n];
        for _ in 0..50 {
            for i in 0..n {
                lab[i] = (0..k)
                    .min_by(|&a, &b| d2(&x[i], &cent[a]).total_cmp(&d2(&x[i], &cent[b])))
                    .unwrap();
            }
            for (c, cv) in cent.iter_mut().enumerate() {
                let members: Vec<&Vec<f64>> =
                    (0..n).filter(|&i| lab[i] == c).map(|i| &x[i]).collect();
                if members.is_empty() {
                    continue;
                }
                for (dim, val) in cv.iter_mut().enumerate() {
                    *val = members.iter().map(|m| m[dim]).sum::<f64>() / members.len() as f64;
                }
            }
        }
        let cost: f64 = (0..n).map(|i| d2(&x[i], &cent[lab[i]])).sum();
        if cost < best.0 {
            best = (cost, lab);
        }
    }
    best.1
}

/// McFee & Ellis' Laplacian segmentation on bars, `k` cluster types.
pub fn scluster(f: &BarFeatures, k: usize, snap: bool) -> Vec<Phrase> {
    let v = vectors(f, 0.6);
    let n = v.len();
    // Stack each bar with the next (time-delay embedding), as librosa does.
    let st: Vec<Vec<f32>> = (0..n)
        .map(|i| {
            let mut s = v[i].clone();
            s.extend(&v[(i + 1).min(n - 1)]);
            s
        })
        .collect();
    let knn = 1 + (2.0 * (n as f64).log2()).ceil() as usize;
    // Mutual k-nearest-neighbour recurrence, away from the diagonal.
    let near: Vec<Vec<usize>> = (0..n)
        .map(|i| {
            let mut o: Vec<usize> = (0..n).filter(|&j| j.abs_diff(i) > 1).collect();
            o.sort_by(|&a, &b| dist2(&st[i], &st[a]).total_cmp(&dist2(&st[i], &st[b])));
            o.truncate(knn);
            o
        })
        .collect();
    let mut rec = vec![vec![0f64; n]; n];
    for i in 0..n {
        for &j in &near[i] {
            if near[j].contains(&i) {
                rec[i][j] = 1.0;
            }
        }
    }
    // Path: neighbours by how alike they sound.
    let steps: Vec<f32> = (1..n).map(|i| dist2(&v[i - 1], &v[i])).collect();
    let mut sorted = steps.clone();
    sorted.sort_by(f32::total_cmp);
    let sigma = sorted[sorted.len() / 2].max(1e-4) as f64;
    let mut path = vec![vec![0f64; n]; n];
    for i in 1..n {
        let w = (-(steps[i - 1] as f64) / sigma).exp();
        path[i - 1][i] = w;
        path[i][i - 1] = w;
    }
    // Balance the two so a random walk is as likely to follow either.
    let deg = |m: &Vec<Vec<f64>>| -> Vec<f64> { m.iter().map(|r| r.iter().sum()).collect() };
    let (dr, dp) = (deg(&rec), deg(&path));
    let num: f64 = dp.iter().zip(&dr).map(|(p, r)| p * (p + r)).sum();
    let den: f64 = dp.iter().zip(&dr).map(|(p, r)| (p + r) * (p + r)).sum();
    let mu = if den > 0.0 { num / den } else { 0.5 };
    let a: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| mu * rec[i][j] + (1.0 - mu) * path[i][j])
                .collect()
        })
        .collect();
    let d: Vec<f64> = deg(&a).iter().map(|x| x.max(1e-9).sqrt().recip()).collect();
    let lap: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| f64::from(u8::from(i == j)) - d[i] * a[i][j] * d[j])
                .collect()
        })
        .collect();
    let (_, vecs) = eigen(lap);
    let rows: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            let r: Vec<f64> = vecs[i][..k].to_vec();
            let len = r.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-9);
            r.iter().map(|x| x / len).collect()
        })
        .collect();
    let lab = kmeans(&rows, k);
    // Runs shorter than 4 bars join the run before.
    let mut cuts = vec![0usize];
    for i in 1..n {
        if lab[i] != lab[i - 1] && i - cuts.last().unwrap() >= 4 && n - i >= 4 {
            cuts.push(i);
        }
    }
    phrases::from_cuts(f, &cuts, snap)
}

/// Structural features novelty on 16-step bar vectors, at MSAF's fixed
/// frame hop (one step per frame): recurrence plot, circular time-lag
/// matrix, Gaussian smoothing, then peaks above 0.05 within about 6 s.
pub fn sf(f: &BarFeatures, snap: bool) -> Vec<Phrase> {
    let n = f.levels.len();
    let steps = phrases::SUBBAR_STEPS;
    let mut frames = Vec::with_capacity(n * steps);
    for i in 0..n {
        let fallback = [[f.levels[i][0], f.levels[i][1], f.levels[i][2]]; phrases::SUBBAR_STEPS];
        let bar = f.steps.get(i).unwrap_or(&fallback);
        for step in bar {
            let mut v = vec![1.5 * step[0], step[1], 0.7 * step[2]];
            match &f.chroma {
                Some(c) => v.extend(c[i].iter().map(|x| x * 0.6)),
                None => v.extend([0.0; 12]),
            }
            frames.push(v);
        }
    }
    let frame_s = bar_seconds(f) / steps as f64;
    let novelty = phrases::structural_novelty(&frames, frame_s);
    let half = ((3.0 / frame_s).round() as usize).max(1);
    let mut cuts = vec![0usize];
    for i in 1..novelty.len() {
        if novelty[i] <= 0.05 {
            continue;
        }
        let lo = i.saturating_sub(half).max(1);
        let hi = (i + half + 1).min(novelty.len());
        if (lo..hi).all(|j| novelty[j] <= novelty[i]) {
            let bar = (i as f64 / steps as f64).round() as usize;
            if bar > 0 && bar < n && cuts.last().is_none_or(|&c| c < bar) {
                cuts.push(bar);
            }
        }
    }
    phrases::from_cuts(f, &cuts, snap)
}

fn l2_rows(vectors: &[Vec<f32>]) -> Vec<Vec<f64>> {
    vectors
        .iter()
        .map(|v| {
            let norm = v
                .iter()
                .map(|x| (*x as f64).powi(2))
                .sum::<f64>()
                .sqrt()
                .max(1e-9);
            v.iter().map(|x| *x as f64 / norm).collect()
        })
        .collect()
}

fn block_score(ssm: &[Vec<f64>], start: usize, len: usize, bands: usize) -> f64 {
    let mut sum = 0.0f64;
    for a in 0..len {
        for b in 0..len {
            if a == b {
                continue;
            }
            if len < bands || a.abs_diff(b) <= bands {
                sum += ssm[start + a][start + b];
            }
        }
    }
    sum / (len * len) as f64
}

fn cbm_penalty(len: usize) -> f64 {
    if len == 8 {
        0.0
    } else if len.is_multiple_of(4) {
        0.25
    } else if len.is_multiple_of(2) {
        0.5
    } else {
        1.0
    }
}

/// Correlation Block-Matching on barwise RBF self-similarity, with a
/// modulo-8/modulo-4 length penalty and bands of 15 bars.
pub fn cbm(f: &BarFeatures, snap: bool) -> Vec<Phrase> {
    let rows = l2_rows(&phrases::subbar_vectors(f, 0.6));
    let n = rows.len();
    if n < 2 {
        return Vec::new();
    }
    let mut distances = vec![vec![0.0f64; n]; n];
    let mut values = Vec::with_capacity(n * n / 2);
    for i in 0..n {
        for j in i + 1..n {
            let d = rows[i]
                .iter()
                .zip(&rows[j])
                .map(|(x, y)| (x - y) * (x - y))
                .sum::<f64>()
                .sqrt();
            distances[i][j] = d;
            distances[j][i] = d;
            values.push(d);
        }
    }
    let mean = values.iter().sum::<f64>() / values.len().max(1) as f64;
    let variance =
        values.iter().map(|d| (d - mean) * (d - mean)).sum::<f64>() / values.len().max(1) as f64;
    let std = variance.sqrt().max(1e-6);
    let gamma = 1.0 / (2.0 * std);
    let mut ssm = vec![vec![0.0f64; n]; n];
    for i in 0..n {
        for j in 0..n {
            ssm[i][j] = (-gamma * distances[i][j] * distances[i][j]).exp();
        }
    }
    let bands = 15usize;
    let max_size = 32usize.min(n);
    let eight = 8usize.min(n);
    let mut max_conv_eight = 0.0f64;
    for start in 0..=n.saturating_sub(eight) {
        if eight > 0 {
            max_conv_eight = max_conv_eight.max(block_score(&ssm, start, eight, bands));
        }
    }
    max_conv_eight = max_conv_eight.max(1e-6);
    let mut best = vec![f64::NEG_INFINITY; n + 1];
    let mut from = vec![0usize; n + 1];
    best[0] = 0.0;
    for j in 1..=n {
        for i in j.saturating_sub(max_size)..j {
            if !best[i].is_finite() {
                continue;
            }
            let len = j - i;
            let conv = block_score(&ssm, i, len, bands);
            let score = best[i] + conv * len as f64 - cbm_penalty(len) * max_conv_eight;
            if score > best[j] {
                best[j] = score;
                from[j] = i;
            }
        }
    }
    let mut cuts = Vec::new();
    let mut j = n;
    while j > 0 {
        let i = from[j];
        cuts.push(i);
        if i >= j {
            break;
        }
        j = i;
    }
    cuts.reverse();
    phrases::from_cuts(f, &cuts, snap)
}

fn standardise(rows: &[Vec<f32>]) -> Vec<Vec<f64>> {
    if rows.is_empty() {
        return Vec::new();
    }
    let dims = rows[0].len();
    let n = rows.len() as f64;
    let mut out: Vec<Vec<f64>> = rows
        .iter()
        .map(|r| r.iter().map(|x| *x as f64).collect())
        .collect();
    for d in 0..dims {
        let mean = out.iter().map(|r| r[d]).sum::<f64>() / n;
        let var = out.iter().map(|r| (r[d] - mean).powi(2)).sum::<f64>() / n;
        let std = var.sqrt().max(1e-6);
        for r in &mut out {
            r[d] = (r[d] - mean) / std;
        }
    }
    out
}

fn min_duration_labels(cost: &[Vec<f64>], min_dur: usize, penalty: f64) -> Vec<usize> {
    let t_len = cost.len();
    if t_len == 0 {
        return Vec::new();
    }
    let types = cost[0].len().max(1);
    let m = min_dur.clamp(1, t_len);
    let mut acc = vec![vec![f64::INFINITY; m]; types];
    for (k, row) in acc.iter_mut().enumerate() {
        row[0] = cost[0][k];
    }
    let mut back = vec![vec![vec![(0usize, 0usize); m]; types]; t_len];
    for t in 1..t_len {
        let mut next = vec![vec![f64::INFINITY; m]; types];
        for k in 0..types {
            for d in 1..m {
                if acc[k][d - 1] < next[k][d] {
                    next[k][d] = acc[k][d - 1];
                    back[t][k][d] = (k, d - 1);
                }
            }
            if acc[k][m - 1] < next[k][m - 1] {
                next[k][m - 1] = acc[k][m - 1];
                back[t][k][m - 1] = (k, m - 1);
            }
            let other = (0..types)
                .filter(|&j| j != k)
                .map(|j| (acc[j][m - 1] + penalty, j))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((value, from)) = other {
                if value < next[k][0] {
                    next[k][0] = value;
                    back[t][k][0] = (from, m - 1);
                }
            }
            for value in &mut next[k] {
                *value += cost[t][k];
            }
        }
        acc = next;
    }
    let mut best = (0usize, 0usize, f64::INFINITY);
    for (k, row) in acc.iter().enumerate() {
        for (d, &value) in row.iter().enumerate() {
            if value < best.2 {
                best = (k, d, value);
            }
        }
    }
    let mut labels = vec![0usize; t_len];
    let (mut k, mut d) = (best.0, best.1);
    for t in (0..t_len).rev() {
        labels[t] = k;
        let (pk, pd) = back[t][k][d];
        k = pk;
        d = pd;
    }
    labels
}

/// Constrained clustering of bar state histograms into segment types, with
/// a minimum duration of 4 bars and a change penalty; a cut where the type
/// changes.
pub fn label_cluster(f: &BarFeatures, snap: bool) -> Vec<Phrase> {
    let rows = standardise(&phrases::subbar_vectors(f, 0.6));
    let n = rows.len();
    if n < 4 {
        return Vec::new();
    }
    let states = kmeans(&rows, 12.min(n));
    let window = 5usize;
    let half = window / 2;
    let hist: Vec<Vec<f64>> = (0..n)
        .map(|t| {
            let lo = t.saturating_sub(half);
            let hi = (t + window - half).min(n);
            let mut h = vec![0.0f64; 12.min(n)];
            for &state in &states[lo..hi] {
                h[state] += 1.0;
            }
            let total: f64 = h.iter().sum();
            h.iter_mut().for_each(|x| *x /= total.max(1.0));
            h
        })
        .collect();
    let types = 5.min(n);
    let mut labels = kmeans(&hist, types);
    let eps = 1e-9f64;
    for _ in 0..20 {
        let mut centroids = vec![vec![0.0f64; hist[0].len()]; types];
        for (t, &label) in labels.iter().enumerate() {
            for (c, value) in centroids[label].iter_mut().enumerate() {
                *value += hist[t][c];
            }
        }
        for (k, centroid) in centroids.iter_mut().enumerate() {
            let count = labels.iter().filter(|&&l| l == k).count().max(1) as f64;
            centroid.iter_mut().for_each(|x| *x /= count);
        }
        let cost: Vec<Vec<f64>> = hist
            .iter()
            .map(|h| {
                (0..types)
                    .map(|k| {
                        h.iter()
                            .zip(&centroids[k])
                            .map(|(&v, &c)| v * ((v + eps) / (c + eps)).ln())
                            .sum()
                    })
                    .collect()
            })
            .collect();
        let next = min_duration_labels(&cost, 4, 1.0);
        if next == labels {
            break;
        }
        labels = next;
    }
    let mut cuts = vec![0usize];
    for i in 1..n {
        if labels[i] != labels[i - 1] {
            cuts.push(i);
        }
    }
    phrases::from_cuts(f, &cuts, snap)
}

/// The named methods, each from a track's bar features to its phrases.
pub type Method = (&'static str, Box<dyn Fn(&BarFeatures) -> Vec<Phrase>>);

pub fn all(phase: Option<usize>) -> Vec<Method> {
    let current = |p: Params| {
        let p = Params { phase, ..p };
        move |f: &BarFeatures| detect_bars(f, &p)
    };
    vec![
        ("current", Box::new(current(Params::default()))),
        (
            "current-no-snap",
            Box::new(current(Params {
                snap: false,
                ..Params::default()
            })),
        ),
        (
            "current-no-chroma",
            Box::new(move |f: &BarFeatures| {
                let mut g = f.clone();
                g.chroma = None;
                detect_bars(
                    &g,
                    &Params {
                        phase,
                        ..Params::default()
                    },
                )
            }),
        ),
        ("fixed-16", Box::new(|f: &BarFeatures| fixed(f, 16))),
        ("fixed-8", Box::new(|f: &BarFeatures| fixed(f, 8))),
        ("foote", Box::new(|f: &BarFeatures| foote(f, true))),
        ("dp-full", Box::new(|f: &BarFeatures| dp_full(f, 1.2, 0.6))),
        ("scluster", Box::new(|f: &BarFeatures| scluster(f, 5, true))),
        ("sf", Box::new(|f: &BarFeatures| sf(f, true))),
        ("cbm", Box::new(|f: &BarFeatures| cbm(f, true))),
        (
            "label-cluster",
            Box::new(|f: &BarFeatures| label_cluster(f, true)),
        ),
        (
            "current-gate",
            Box::new(current(Params {
                boundary_gate: 0.05,
                ..Params::default()
            })),
        ),
        (
            "current-16step",
            Box::new(current(Params {
                subbar_weight: 1.0,
                ..Params::default()
            })),
        ),
        (
            "current-recurrence",
            Box::new(current(Params {
                recurrence_weight: 1.0,
                ..Params::default()
            })),
        ),
    ]
}

/// openDJ's detector on bars already measured.
pub fn detect_bars(f: &BarFeatures, p: &Params) -> Vec<Phrase> {
    phrases::detect_bars(f, p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic() -> BarFeatures {
        let n = 64;
        let mut levels = vec![[0.3, 0.3, 0.3]; n];
        let mut kicks = vec![0.0; n];
        let mut steps = vec![[[0.3, 0.3, 0.3]; phrases::SUBBAR_STEPS]; n];
        for section in 0..4 {
            let (level, kick, pattern) = if section % 2 == 0 {
                (
                    [0.8, 0.4, 0.2],
                    1.0,
                    [[0.8, 0.4, 0.2]; phrases::SUBBAR_STEPS],
                )
            } else {
                (
                    [0.2, 0.8, 0.6],
                    0.2,
                    [[0.2, 0.8, 0.6]; phrases::SUBBAR_STEPS],
                )
            };
            for i in section * 16..(section + 1) * 16 {
                levels[i] = level;
                kicks[i] = kick;
                steps[i] = pattern;
            }
        }
        BarFeatures {
            starts: (0..n).map(|i| i as f64).collect(),
            levels,
            kicks,
            chroma: None,
            steps,
        }
    }

    fn assert_valid_cuts(bars: &BarFeatures, phrases: &[Phrase], name: &str) {
        assert!(phrases.len() >= 2, "{name}: {phrases:?}");
        let mut last = 0;
        for p in phrases.iter().skip(1) {
            let bar = p.start.round() as usize;
            assert!(bar > last && bar < bars.levels.len(), "{name}: {phrases:?}");
            last = bar;
        }
    }

    #[test]
    fn new_comparison_methods_cut_on_bar_lines() {
        let f = synthetic();
        for (name, phrases) in [
            ("sf", sf(&f, true)),
            ("cbm", cbm(&f, true)),
            ("label-cluster", label_cluster(&f, true)),
        ] {
            assert_valid_cuts(&f, &phrases, name);
        }
        assert_eq!(cbm_penalty(8), 0.0);
        assert_eq!(cbm_penalty(4), 0.25);
        assert_eq!(cbm_penalty(16), 0.25);
        assert_eq!(cbm_penalty(6), 0.5);
        assert_eq!(cbm_penalty(7), 1.0);
    }
}
