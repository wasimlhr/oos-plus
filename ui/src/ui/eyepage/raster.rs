// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! The eye's picture at the size it is drawn. The eye keeps its hits as levels of the heat scale (`Page::img`), built
//! for the largest plot that shows it (the panel's or a monitor's, `Ui::eye_raster`). A plot of another size gets the
//! levels resampled, never stretched pixel by pixel: a smaller plot takes the highest level under each of its pixels,
//! so a thin path stays; a larger one (the column slid away, a monitor before its first frame) interpolates them, so a
//! path keeps smooth edges instead of steps. The coloured picture is kept per size, a frame only copies it.

use super::*;

/// Sizes kept at once: the panel's plot and a monitor's.
const KEPT: usize = 2;

/// The largest eye raster. Folding a record costs in proportion to the width: a monitor's whole plot (about 1850 px
/// on 1920 × 1080) took three times the panel's time per record, 1024 about twice; a wider plot interpolates.
pub(super) const RASTER_MAX: (i32, i32) = (1024, 1024);

/// How long a monitor's plot size holds after its last frame, s.
pub(super) const VIEW_HOLD: f64 = 2.0;

/// The eye's levels into `r`, through `Canvas::image` (0 is transparent), so a recording canvas (GPU drawing) gets
/// them too.
pub(super) fn blit_eye(cv: &mut Canvas, r: Rect, p: &Page) {
    let iw = p.img_w;
    if iw == 0 || r.w <= 0 || r.h <= 0 || p.img.len() < iw {
        return;
    }
    let size = (r.w, r.h);
    let mut kept = p.shown.borrow_mut();
    let k = match kept.iter().position(|(s, _)| *s == size) {
        Some(k) => k,
        None => {
            if kept.len() >= KEPT {
                kept.remove(0);
            }
            let pal = heat_palette();
            let lv = resample(&p.img, iw, r.w as usize, r.h as usize);
            kept.push((size, lv.iter().map(|&l| if l == 0 { 0 } else { pal[l as usize] }).collect()));
            kept.len() - 1
        }
    };
    cv.image(r, &kept[k].1, true);
}

/// The levels `img` (rows of `iw`) at `w` × `h`. Each axis shrinks by the highest level of the block under a pixel or
/// grows by linear interpolation of its two neighbours; an empty neighbour adds no level, only less cover, and a pixel
/// under half covered stays empty.
pub(super) fn resample(img: &[u8], iw: usize, w: usize, h: usize) -> Vec<u8> {
    let ih = img.len() / iw.max(1);
    if iw == 0 || ih == 0 || w == 0 || h == 0 {
        return vec![0; w * h];
    }
    if iw == w && ih == h {
        return img[..w * h].to_vec();
    }
    // (level × cover, cover) per pixel: first along the rows to w × ih, then down the columns to w × h
    let lit = |l: u8| if l == 0 { (0.0, 0.0) } else { (l as f32, 1.0) };
    let mut mid = vec![(0.0f32, 0.0f32); w * ih];
    for y in 0..ih {
        let src = &img[y * iw..(y + 1) * iw];
        let row = &mut mid[y * w..(y + 1) * w];
        axis(iw, w, |x, take| row[x] = take.fold((0.0, 0.0), |a, (i, f)| mix(a, lit(src[i]), f)));
    }
    let mut out = vec![0u8; w * h];
    for x in 0..w {
        axis(ih, h, |y, take| {
            let (lc, c) = take.fold((0.0, 0.0), |a, (i, f)| mix(a, mid[i * w + x], f));
            out[y * w + x] = if c >= 0.5 { (lc / c).round().clamp(1.0, 255.0) as u8 } else { 0 };
        });
    }
    out
}

/// One axis of `n` places onto `m`: calls `put` with each new place and the old places it takes with their weight,
/// a weight of `None` meaning "the highest" (shrinking) and `Some(f)` a share `f` (growing).
fn axis(n: usize, m: usize, mut put: impl FnMut(usize, &mut dyn Iterator<Item = (usize, Option<f32>)>)) {
    for j in 0..m {
        if n >= m {
            let (a, b) = (j * n / m, ((j + 1) * n / m).max(j * n / m + 1).min(n));
            put(j, &mut (a..b).map(|i| (i, None)));
        } else {
            let x = ((j as f32 + 0.5) * n as f32 / m as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            let (i0, f) = (x as usize, x.fract());
            let i1 = (i0 + 1).min(n - 1);
            put(j, &mut [(i0, Some(1.0 - f)), (i1, Some(f))].into_iter());
        }
    }
}

/// Adds the pixel `p` (level × cover, cover) to the sum `a`: by its share, or kept when it has the higher level.
fn mix(a: (f32, f32), p: (f32, f32), f: Option<f32>) -> (f32, f32) {
    match f {
        Some(f) => (a.0 + f * p.0, a.1 + f * p.1),
        None => {
            let level = |q: (f32, f32)| if q.1 > 0.0 { q.0 / q.1 } else { 0.0 };
            let top = level(a).max(level(p));
            let cover = a.1.max(p.1);
            (top * cover, cover)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_size_is_copied() {
        let img: Vec<u8> = (0..12).map(|k| (k * 20) as u8).collect();
        assert_eq!(resample(&img, 4, 4, 3), img);
    }

    /// A path one pixel wide stays in a plot a third of the size, at its own level.
    #[test]
    fn a_thin_path_stays_when_shrinking() {
        let (iw, ih) = (90, 30);
        let mut img = vec![0u8; iw * ih];
        for x in 0..iw {
            img[17 * iw + x] = 200;
        }
        img[3 * iw + 41] = 30;
        let out = resample(&img, iw, 30, 10);
        assert!(out[5 * 30..6 * 30].iter().all(|&l| l == 200), "{:?}", &out[5 * 30..6 * 30]);
        assert_eq!(out[30 + 13], 30);
        assert_eq!(out.iter().filter(|&&l| l > 0).count(), 31);
    }

    /// A diagonal path three times as large has no steps of three pixels: each row starts further along than the one
    /// two rows above it, where a stretched picture repeats the same row three times.
    #[test]
    fn a_path_grows_without_steps() {
        let n = 20;
        let mut img = vec![0u8; n * n];
        for k in 0..n {
            img[k * n + k] = 120;
        }
        let m = 3 * n;
        let out = resample(&img, n, m, m);
        let first: Vec<usize> =
            (3..m - 3).map(|y| out[y * m..(y + 1) * m].iter().position(|&l| l > 0).expect("a lit pixel")).collect();
        assert!(first.windows(3).all(|w| w[2] > w[0]), "{:?}", first);
        assert!(out.iter().all(|&l| l == 0 || l == 120), "the level is the path's");
        // the path stays about one source pixel wide
        let lit = out[30 * m..31 * m].iter().filter(|&&l| l > 0).count();
        assert!((2..=4).contains(&lit), "{}", lit);
    }

    /// Wider and lower at once: the columns grow, the rows shrink.
    #[test]
    fn each_axis_goes_its_own_way() {
        let (iw, ih) = (10, 40);
        let mut img = vec![0u8; iw * ih];
        img[21 * iw + 4] = 90;
        let out = resample(&img, iw, 30, 10);
        assert!(out[5 * 30..6 * 30].contains(&90));
        assert!(out.iter().enumerate().all(|(i, &l)| l == 0 || i / 30 == 5));
    }
}
