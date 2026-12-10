// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! oos-plus: the edge-aligned picture of a pulse train whose period is not stable, for the Bandwidth test
//! (`bandwidth::measure_gated`). The period fold (`bandwidth`) sorts every sample by its phase in one period, so a
//! source whose period wanders (a pulse generator, unit 2026-12-09: 71.95 kHz on average, 12.75 to 19.20 us between
//! pulses) puts its edges all over the fold. Here each rising edge is found in the record (its 50 % crossing,
//! interpolated between two samples), and the samples around it are placed by their time from that crossing. The
//! edges land at random phases of the sample clock, so the picture is finer than a sample, as with the period fold.
//! On that unit's 350 ps pulse source a host fold of the record gave the same rise time with the edge times refined
//! against the picture itself (template matching), so the crossing's interpolation does not smear the picture.

use crate::bode::SAMPLE_BATCH;
use crate::bandwidth::Cancelled;

/// Fewer rising edges than this give no picture: too few phases of the sample clock to fill it.
pub const MIN_EDGES: usize = 8;
/// The picture reaches this many samples before and after its edge at most (less when the edges come closer).
const WINDOW_SAMPLES: f64 = 256.0;
/// Samples a bin of the picture gets on average: the bin is `dt * PER_BIN / edges`.
const PER_BIN: f64 = 4.0;
/// The finest bin, as a part of the sample interval.
const FINEST: f64 = 64.0;

/// An edge-aligned picture: the mean of the samples around the rising edges, by their time from each edge, with its
/// edge in the middle.
#[derive(Clone, Debug, PartialEq)]
pub struct Aligned {
    pub picture: Vec<f32>,
    /// the time of a bin (s)
    pub step: f64,
    /// the rising edges folded
    pub edges: usize,
    /// their mean rate (Hz)
    pub rate_hz: f64,
    /// a pulse that falls back within the picture: the time from its rising to its falling 50 % crossing (s). The
    /// picture is then held at the pulse's peak after it, so it is a step from the base to the peak, and its rise
    /// time is the rise to that peak
    pub pulse: Option<f64>,
}

/// More than this spread of the times between rising edges (standard deviation over mean) is a period that wanders:
/// the period fold has no one period for it. A crystal source is millionths; the pulse source of 2026-12-09 was 8 %.
pub const UNSTABLE: f64 = 0.01;

/// The spread of the times between the rising edges of `v` (standard deviation over mean), when it has at least
/// `MIN_EDGES` of them.
pub fn period_spread(
    v: &[f32],
    dt: f64,
    checkpoint: &mut impl FnMut() -> Result<(), Cancelled>,
) -> Result<Option<f64>, Cancelled> {
    let edges = rising_crossings(v, dt, checkpoint)?;
    if edges.len() < MIN_EDGES {
        return Ok(None);
    }
    let gaps: Vec<f64> = edges.windows(2).map(|w| w[1] - w[0]).collect();
    let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
    let var = gaps.iter().map(|g| (g - mean) * (g - mean)).sum::<f64>() / gaps.len() as f64;
    Ok(Some(var.sqrt() / mean))
}

/// The rising edges of `v`: crossings of the middle of its range (interpolated, s from the first sample), each after
/// the signal was below 30 % of the range since the one before, so the noise on an edge counts it once.
fn rising_crossings(
    v: &[f32],
    dt: f64,
    checkpoint: &mut impl FnMut() -> Result<(), Cancelled>,
) -> Result<Vec<f64>, Cancelled> {
    let (mut min, mut max) = (f32::INFINITY, f32::NEG_INFINITY);
    for samples in v.chunks(SAMPLE_BATCH) {
        checkpoint()?;
        for &x in samples.iter().filter(|x| x.is_finite()) {
            (min, max) = (min.min(x), max.max(x));
        }
    }
    let mut out = Vec::new();
    if !(max > min) {
        return Ok(out);
    }
    let range = max - min;
    let (low, mid) = (min + 0.3 * range, min + 0.5 * range);
    let mut armed = false;
    for (batch, samples) in v.chunks(SAMPLE_BATCH).enumerate() {
        checkpoint()?;
        let start = batch * SAMPLE_BATCH;
        for (i, &x) in samples.iter().enumerate() {
            let k = start + i;
            if !x.is_finite() {
                armed = false;
                continue;
            }
            if x < low {
                armed = true;
            } else if armed && x >= mid && k > 0 && v[k - 1] < mid && v[k - 1].is_finite() {
                let f = ((mid - v[k - 1]) / (x - v[k - 1])) as f64;
                out.push((k as f64 - 1.0 + f) * dt);
                armed = false;
            }
        }
    }
    Ok(out)
}

/// The edge-aligned picture of `v` (sampled every `dt`), or None: fewer than `MIN_EDGES` rising edges, or a picture
/// whose bins are mostly empty. The picture reaches a quarter of the shortest time between two edges on each side of
/// its edge, at most `WINDOW_SAMPLES` samples; its bins hold `PER_BIN` samples on average, at most `max_bins` of them.
pub fn fold_on_edges(
    v: &[f32],
    dt: f64,
    max_bins: usize,
    checkpoint: &mut impl FnMut() -> Result<(), Cancelled>,
) -> Result<Option<Aligned>, Cancelled> {
    if !(dt > 0.0) {
        return Ok(None);
    }
    let edges = rising_crossings(v, dt, checkpoint)?;
    if edges.len() < MIN_EDGES {
        return Ok(None);
    }
    let shortest = edges.windows(2).map(|w| w[1] - w[0]).fold(f64::INFINITY, f64::min);
    let half = (shortest / 4.0).min(WINDOW_SAMPLES * dt);
    let mut step = (dt * PER_BIN / edges.len() as f64).max(dt / FINEST);
    let mut bins = (2.0 * half / step).ceil() as usize;
    if bins > max_bins {
        bins = max_bins;
        step = 2.0 * half / bins as f64;
    }
    if bins < 16 {
        return Ok(None);
    }
    let (mut sum, mut cnt) = (vec![0.0f64; bins], vec![0u32; bins]);
    for (n, &e) in edges.iter().enumerate() {
        if n % 64 == 0 {
            checkpoint()?;
        }
        let k0 = ((e - half) / dt).ceil().max(0.0) as usize;
        let k1 = (((e + half) / dt).floor() as usize).min(v.len().saturating_sub(1));
        for k in k0..=k1 {
            let x = v[k];
            if !x.is_finite() {
                continue;
            }
            let b = ((k as f64 * dt - e + half) / step) as usize;
            if b < bins {
                sum[b] += x as f64;
                cnt[b] += 1;
            }
        }
    }
    checkpoint()?;
    let filled: Vec<usize> = (0..bins).filter(|&b| cnt[b] > 0).collect();
    if filled.len() < bins / 2 {
        return Ok(None);
    }
    let mut picture = vec![0.0f32; bins];
    for &b in &filled {
        picture[b] = (sum[b] / cnt[b] as f64) as f32;
    }
    // empty bins: linear between the filled ones around them, the ends held at the nearest filled bin (the picture is
    // not one period: it does not wrap)
    let (first, last) = (filled[0], filled[filled.len() - 1]);
    for b in 0..first {
        picture[b] = picture[first];
    }
    for b in last + 1..bins {
        picture[b] = picture[last];
    }
    for w in filled.windows(2) {
        let (a, c) = (w[0], w[1]);
        for j in a + 1..c {
            let t = (j - a) as f32 / (c - a) as f32;
            picture[j] = picture[a] * (1.0 - t) + picture[c] * t;
        }
    }
    let pulse = hold_the_peak(&mut picture, ((half / step) as usize).min(bins - 1)).map(|bins| bins as f64 * step);
    let rate_hz = (edges.len() - 1) as f64 / (edges[edges.len() - 1] - edges[0]);
    Ok(Some(Aligned { picture, step, edges: edges.len(), rate_hz, pulse }))
}

/// A pulse narrower than the picture after its edge (at bin `edge`) falls back below the middle of the picture's
/// range: the bins after its peak take the peak's value, so the step response (`bandwidth::step_response`) sees a step
/// to the peak and not a pulse, whose derivative has no DC and no -3 dB point. Returns the bins from the edge to the
/// fall, None when the picture stays up.
fn hold_the_peak(picture: &mut [f32], edge: usize) -> Option<usize> {
    let (min, max) = picture.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &x| (a.min(x), b.max(x)));
    let mid = (min + max) / 2.0;
    let fall = (edge + 1..picture.len()).find(|&i| picture[i] < mid)?;
    let peak = (edge..fall).max_by(|&a, &b| picture[a].total_cmp(&picture[b]))?;
    let top = picture[peak];
    picture[peak + 1..].iter_mut().for_each(|x| *x = top);
    Some(fall - edge)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Pulses of height 1 whose edges rise through a single pole of corner `fc` and fall the same way `width` later,
    /// at the times `at` (s), sampled every `dt` for `n` samples, with a small deterministic noise.
    pub(crate) fn pulses(n: usize, dt: f64, at: &[f64], width: f64, fc: f64) -> Vec<f32> {
        let tau = 1.0 / (2.0 * std::f64::consts::PI * fc);
        let rise = |t: f64| if t <= 0.0 { 0.0 } else { 1.0 - (-t / tau).exp() };
        (0..n)
            .map(|k| {
                let t = k as f64 * dt;
                // the pulses near t (they are far apart): the last one that started before t
                let i = at.partition_point(|&a| a <= t);
                let y = if i == 0 { 0.0 } else { rise(t - at[i - 1]) - rise(t - at[i - 1] - width) };
                let noise = ((k as f64 * 12.9898).sin() * 43758.5453).fract() - 0.5;
                (y + noise * 0.004) as f32
            })
            .collect()
    }

    /// The mean rate of the pulses at `at` that start within `span` (s).
    pub(crate) fn rate_within(at: &[f64], span: f64) -> f64 {
        let inside: Vec<f64> = at.iter().copied().filter(|&t| t < span).collect();
        (inside.len() - 1) as f64 / (inside[inside.len() - 1] - inside[0])
    }

    /// Pulse times about `period` apart, each moved by up to `wander` of it (deterministic), from `t0`.
    pub(crate) fn wandering(count: usize, period: f64, wander: f64, t0: f64) -> Vec<f64> {
        let mut t = t0;
        (0..count)
            .map(|i| {
                let r = ((i as f64 * 78.233).sin() * 12345.678).fract();
                let at = t;
                t += period * (1.0 + wander * (2.0 * r - 1.0));
                at
            })
            .collect()
    }

    #[test]
    fn the_edges_of_a_wandering_pulse_train_line_up() {
        let dt = 0.8e-9;
        let at = wandering(60, 13.9e-6, 0.08, 3.3e-6);
        let v = pulses(1_000_000, dt, &at, 20e-9, 350e6);
        let a = fold_on_edges(&v, dt, 50_000, &mut || Ok(())).unwrap().expect("a picture");
        let inside = at.iter().filter(|&&t| t < 1e6 * dt).count();
        assert_eq!(a.edges, inside, "every pulse in the record");
        let rate = rate_within(&at, 1e6 * dt);
        assert!((a.rate_hz / rate - 1.0).abs() < 1e-3, "{} Hz against {rate}", a.rate_hz);
        // the edge in the middle: below the middle before it, held at the pulse's peak after it
        let n = a.picture.len();
        assert!(a.picture[n / 2 - n / 8] < 0.5 && a.picture[n / 2 + n / 8] > 0.95, "{:?}", a.picture[n / 2 + n / 8]);
        assert!(a.step < dt / 8.0, "step {}", a.step);
        assert!(a.pulse.is_some_and(|w| (w - 20e-9).abs() < 1e-9), "width {:?}", a.pulse);
        // a square wave (its high part longer than the picture after the edge) is no pulse. Its edges are band-limited
        // like a real one's: an ideal step between two samples always crosses the middle half way, so every edge
        // would seem to come at the same phase of the sample clock and the picture would stay mostly empty
        let period = 1.600_314_159e-6;
        let at: Vec<f64> = (0..100).map(|i| 0.1e-6 + i as f64 * period).collect();
        let square = pulses(200_000, dt, &at, period / 2.0, 350e6);
        let s = fold_on_edges(&square, dt, 50_000, &mut || Ok(())).unwrap().expect("a picture");
        assert_eq!(s.pulse, None);
    }

    #[test]
    fn too_few_edges_or_none_give_no_picture() {
        let dt = 0.8e-9;
        let v = pulses(200_000, dt, &wandering(5, 13.9e-6, 0.08, 3.3e-6), 20e-9, 350e6);
        assert_eq!(fold_on_edges(&v, dt, 50_000, &mut || Ok(())), Ok(None));
        assert_eq!(fold_on_edges(&[0.0; 10_000], dt, 50_000, &mut || Ok(())), Ok(None));
        assert_eq!(fold_on_edges(&v, dt, 50_000, &mut || Err(Cancelled)), Err(Cancelled));
    }
}
