// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! Bandwidth test page (Analysers > Bandwidth, docs/bandwidth-test.md): the front end's step response from a fast
//! square wave (pulse generator) on one channel. The record is folded over the signal period (equivalent time, also
//! above Nyquist with a frequency hint), then `oos_dsp::bandwidth::step_response` gives the 10-90 % rise time, the
//! overshoot and |H(f)| with its -3 dB point. Left: the edge, right: the magnitude response. Updated twice a second.

use super::menu_text::on_off;
use super::*;
use oos_dsp::bandwidth;

/// Frequency hints: 0 = Auto (the signal is below Nyquist, its tone is taken as it is).
pub(super) const HINTS: [f64; 16] =
    [0.0, 1e6, 2e6, 5e6, 10e6, 20e6, 50e6, 100e6, 150e6, 200e6, 250e6, 300e6, 400e6, 500e6, 750e6, 1e9];
/// Bins per period of the folded picture.
pub(super) const BINS: [usize; 5] = [250, 500, 1000, 2000, 5000];

impl Ui {
    pub(super) fn bw_items(&self) -> Vec<Item> {
        vec![Item::BwOn, Item::BwSrc, Item::BwHint, Item::BwBins]
    }

    pub(super) fn bw_kind(it: Item) -> Option<Kind> {
        Some(match it {
            Item::BwOn | Item::BwSrc | Item::BwHint | Item::BwBins => Kind::Choice,
            _ => return None,
        })
    }

    pub(super) fn bw_label(it: Item) -> Option<&'static str> {
        Some(match it {
            Item::Open(MenuId::BwTest) => "Bandwidth",
            Item::BwOn => "View",
            Item::BwSrc => "Source",
            Item::BwHint => "Signal freq",
            Item::BwBins => "Bins / period",
            _ => return None,
        })
    }

    fn hint_name(h: f64) -> String {
        if h == 0.0 {
            "Auto".into()
        } else {
            si_short(h, "Hz")
        }
    }

    pub(super) fn bw_value(&self, it: Item) -> Option<String> {
        let m = &self.m;
        Some(match it {
            Item::BwOn => on_off(m.view == AView::Step),
            Item::BwSrc => format!("CH{}", m.bw_src + 1),
            Item::BwHint => Self::hint_name(m.bw_hint),
            Item::BwBins => m.bw_bins.to_string(),
            _ => return None,
        })
    }

    pub(super) fn bw_options(&self, it: Item) -> Option<Vec<String>> {
        Some(match it {
            Item::BwOn => vec!["Off".into(), "On".into()],
            Item::BwSrc => ch_names(),
            Item::BwHint => HINTS.iter().map(|&h| Self::hint_name(h)).collect(),
            Item::BwBins => BINS.iter().map(|b| b.to_string()).collect(),
            _ => return None,
        })
    }

    pub(super) fn bw_adjust(&mut self, it: Item, d: i32) -> bool {
        let m = &mut self.m;
        match it {
            Item::BwOn => super::analysers::toggle_view(m, AView::Step),
            Item::BwSrc => m.bw_src = src_step(m.bw_src, NCH, d),
            Item::BwHint => {
                let i = HINTS.iter().position(|&h| h >= m.bw_hint * 0.999).unwrap_or(0);
                m.bw_hint = HINTS[step_index(i, HINTS.len(), d)];
            }
            Item::BwBins => {
                let i = BINS.iter().position(|&b| b >= m.bw_bins).unwrap_or(BINS.len() - 1);
                m.bw_bins = BINS[step_index(i, BINS.len(), d)];
            }
            _ => return false,
        }
        self.azr.bw = None;
        true
    }

    /// Per record (analyzer_update), at most twice a second: fold the whole record of the source, step response.
    /// A fold that does not show exactly one edge per period, or an edge sharper than the picture can resolve, is
    /// reported as such instead of numbers: those come from a wrong period, not from the front end.
    pub(super) fn bw_update(&mut self, rec: &Record) {
        if self.now - self.azr.bw_t < 0.5 && self.azr.bw.is_some() {
            return;
        }
        self.azr.bw_t = self.now;
        let c = self.m.bw_src.min(NCH - 1);
        // the whole hardware frame when there is one (the longer, the finer the folding), else the record
        let (v, dt) = match &rec.raw {
            Some(r) if !r.frame.ch[c].is_empty() && r.frame.dt > 0.0 => (r.frame.ch[c].clone(), r.frame.dt),
            _ => self.meas_wave(rec, c),
        };
        self.azr.bw = None;
        if v.len() < 1000 {
            self.azr.bw_info = format!("CH{}: record too short ({} points)\nUse a longer record", c + 1, v.len());
            return;
        }
        let fs = 1.0 / dt;
        let folded = bandwidth::tone(&v, dt).and_then(|fa| {
            let f = if self.m.bw_hint > 0.0 { bandwidth::unalias(fa, fs, self.m.bw_hint) } else { fa };
            let (w, step) = bandwidth::fold(&v, dt, 1.0 / f, self.m.bw_bins)?;
            Some((f, w, step))
        });
        let Some((f, w, step)) = folded else {
            self.azr.bw_info =
                format!("CH{}: no periodic edge found\nFeed a fast square wave from a pulse generator", c + 1);
            return;
        };
        let edges = bandwidth::rising_edges(&w);
        if edges != 1 {
            self.azr.bw_info = format!(
                "CH{}: folding at {} gives {} edges per period, not one\nSet Signal freq to the generator frequency",
                c + 1,
                si(f, "Hz"),
                edges
            );
            return;
        }
        match bandwidth::step_response(&w, step) {
            Some(r) if r.rise >= 3.0 * step => {
                self.azr.bw_info = format!(
                    "{} at {}, {} points, picture step {}",
                    si(f, "Hz"),
                    si_short(fs, "Sa/s"),
                    fmt_count(v.len() as f64),
                    si(step, "s")
                );
                self.azr.bw = Some(r);
            }
            Some(r) => {
                self.azr.bw_info = format!(
                    "CH{}: edge of {} is under 3 picture steps ({})\nRaise Bins / period or check Signal freq",
                    c + 1,
                    si(r.rise, "s"),
                    si(step, "s")
                );
            }
            None => {
                self.azr.bw_info = format!("CH{}: no clean rising edge in the fold\nCheck Signal freq", c + 1);
            }
        }
    }

    pub(super) fn draw_bw(&self, cv: &mut Canvas) {
        let a = self.plot.area;
        let f = self.fonts();
        let col = CH_COLORS[self.m.bw_src.min(NCH - 1)];
        let Some(r) = &self.azr.bw else {
            let msg = if self.azr.bw_info.is_empty() { "Waiting for a record" } else { self.azr.bw_info.as_str() };
            let lines: Vec<&str> = msg.lines().collect();
            let lh = 26;
            let top = a.y + (a.h - lines.len() as i32 * lh) / 2;
            for (i, s) in lines.iter().enumerate() {
                let row = Rect::new(a.x + 8, top + i as i32 * lh, a.w - 16, lh);
                cv.text_in(if i == 0 { &f.m } else { &f.s }, row, 1, s, if i == 0 { TEXT } else { DIM });
            }
            return;
        };
        // results strip across the bottom, the two plots above it
        let row_h = 18;
        let strip_h = 2 * row_h + 12;
        let strip = Rect::new(a.x + 8, a.y + a.h - strip_h - 4, a.w - 16, strip_h);
        let half = a.w / 2;
        let (t, b) = (a.y + 34, strip.y - 26);
        // ---- left: the edge, 10 / 50 / 90 % lines
        let (l, w) = (a.x + 8, half - 16);
        let (lo, hi) = r.levels;
        let span = (hi - lo).max(1e-12);
        let (vmin, vmax) = (lo - 0.15 * span, hi + 0.25 * span);
        let y_of = |v: f64| (b - (((v - vmin) / (vmax - vmin)) * (b - t) as f64).round() as i32).clamp(t, b);
        let pct_w = f.s.width("90 %") + 6;
        for (p, name) in [(0.1, "10 %"), (0.5, "50 %"), (0.9, "90 %")] {
            let y = y_of(lo + p * span);
            cv.hline(l + pct_w, l + w, y, LINE);
            cv.text(&f.s, l, y + 4, name, DIM);
        }
        // around the edge, the edge at a third of the width (the plateaus far away carry no information)
        let n = r.edge.len();
        let (i0, i1) = (r.edge_at.saturating_sub(n / 16), (r.edge_at + n / 8).min(n));
        let (px0, pw) = (l + pct_w, w - pct_w);
        let mut prev: Option<(i32, i32)> = None;
        for i in i0..i1 {
            let x = px0 + ((i - i0) as f64 / (i1 - i0).max(1) as f64 * pw as f64) as i32;
            let y = y_of(r.edge[i] as f64);
            if let Some((qx, qy)) = prev {
                cv.line(qx, qy, x, y, col);
            }
            prev = Some((x, y));
        }
        cv.text(&f.s, l, a.y + 18, "Step response", DIM);
        // ---- right: |H(f)| in dB on a log axis, 0 .. -20 dB, averaged per pixel column (the raw spectrum of a
        // differentiated edge is noisy far above the corner)
        let db_w = f.s.width("-20 dB") + 6;
        let (rx, rw) = (a.x + half + 8 + db_w, half - 16 - db_w);
        let fmax = r.mag.last().map_or(1e9, |p| p.0);
        let fmin = (fmax / 1000.0).max(r.mag.get(1).map_or(1e6, |p| p.0));
        let x_of = |hz: f64| rx + (((hz.ln() - fmin.ln()) / (fmax.ln() - fmin.ln())) * rw as f64).round() as i32;
        let db_y = |db: f64| t + ((-db).clamp(0.0, 20.0) / 20.0 * (b - t) as f64).round() as i32;
        for db in [0.0, -3.0, -6.0, -10.0, -20.0] {
            let y = db_y(db);
            cv.hline(rx, rx + rw, y, if db == -3.0 { mix(BG, ACCENT, 120) } else { LINE });
            let s = format!("{:.0} dB", db);
            cv.text(&f.s, rx - 6 - f.s.width(&s), y + 4, &s, DIM);
        }
        let mut d = 10f64.powf(fmin.log10().ceil());
        while d <= fmax {
            let x = x_of(d);
            cv.vline(x, t, b, LINE);
            let s = si_short(d, "Hz");
            let sw = f.s.width(&s);
            let tx = (x - sw / 2).min(rx + rw - sw).max(rx);
            cv.text(&f.s, tx, b + 16, &s, DIM);
            d *= 10.0;
        }
        let cols = rw.max(1) as usize + 1;
        let (mut acc, mut cnt) = (vec![0.0f64; cols], vec![0u32; cols]);
        for &(hz, db) in r.mag.iter().filter(|p| p.0 >= fmin) {
            let i = (x_of(hz) - rx).clamp(0, rw) as usize;
            acc[i] += 10f64.powf(db / 10.0);
            cnt[i] += 1;
        }
        let mut prev: Option<(i32, i32)> = None;
        for i in (0..cols).filter(|&i| cnt[i] > 0) {
            let db = 10.0 * (acc[i] / cnt[i] as f64).max(1e-12).log10();
            let (x, y) = (rx + i as i32, db_y(db));
            if let Some((qx, qy)) = prev {
                cv.line(qx, qy, x, y, col);
            }
            prev = Some((x, y));
        }
        if let Some(f3) = r.f3db {
            cv.vline(x_of(f3).clamp(rx, rx + rw), t, b, ACCENT);
        }
        cv.text(&f.s, a.x + half + 8, a.y + 18, "Magnitude", DIM);
        // ---- results: the headline numbers on the first row, how the picture was made on the second
        cv.round(strip, 5, BAR, 230);
        let head = format!(
            "-3 dB  {}     Rise 10-90 %  {}  (0.35 / rise = {})     Overshoot  {:.1} %",
            r.f3db.map_or("beyond the picture".to_string(), |x| si(x, "Hz")),
            si(r.rise, "s"),
            si(r.bw_from_rise, "Hz"),
            r.overshoot
        );
        cv.text_in(&f.s, Rect::new(strip.x + 10, strip.y + 4, strip.w - 20, row_h), 0, &head, ACCENT);
        cv.text_in(&f.s, Rect::new(strip.x + 10, strip.y + 4 + row_h, strip.w - 20, row_h), 0, &self.azr.bw_info, DIM);
    }
}

/// The bandwidth test: the step response of the front end. A procedure: not over SCPI :VIEW, not kept in setups.
pub(super) struct BandwidthPage;

impl super::analysers::Analyser for BandwidthPage {
    fn view(&self) -> AView {
        AView::Step
    }

    fn feature(&self) -> (&'static str, &'static str) {
        ("bwtest", "Bandwidth test")
    }

    fn name(&self) -> &'static str {
        "Bandwidth test"
    }

    fn menu(&self) -> MenuId {
        MenuId::BwTest
    }

    /// Identify (what is connected to the inputs) sits beside it in the start menu.
    fn start(&self) -> Vec<Item> {
        vec![Item::Open(MenuId::BwTest), Item::IdentifyAct]
    }

    fn update(&self, ui: &mut Ui, rec: &Record, _pane: bool) {
        ui.bw_update(rec);
    }

    fn draw(&self, ui: &Ui, cv: &mut Canvas) {
        ui.draw_bw(cv);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_square_gives_a_step_response() {
        let mut ui = crate::ui::testkit::demo_ui();
        ui.activate(Item::Open(MenuId::BwTest));
        ui.adjust(Item::BwOn, 1);
        assert_eq!(ui.m.view, AView::Step);
        for _ in 0..40 {
            ui.step(0.05);
        }
        let mut cv = Canvas::new(PANEL_W, PANEL_H);
        ui.render(&mut cv);
        // the demo CH1 is a 1 kHz square: an edge is found, the rise time is positive and finite
        let r = ui.azr.bw.as_ref().unwrap_or_else(|| panic!("no result: {}", ui.azr.bw_info));
        assert!(r.rise > 0.0 && r.rise.is_finite(), "{:?}", r.rise);
        assert!(ui.azr.bw_info.contains("Hz"), "{}", ui.azr.bw_info);
        // option lists and stepping stay in range
        ui.adjust(Item::BwHint, 3);
        assert_eq!(ui.m.bw_hint, 5e6);
        ui.adjust(Item::BwBins, 10);
        assert_eq!(ui.m.bw_bins, 5000);
        assert_eq!(ui.options(Item::BwSrc).len(), n_ch());
    }
}
