// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! The second pane under the plot: the frame of the spectrum (also the full view) with its peak list, the results table
//! and the trend charts. Everything that takes time happens per record or per trend point, the drawing only reads it.
//! A pane is as high as its content; what is left over goes to the plot.

use super::*;
use oos_dsp::spectrum;
use std::collections::VecDeque;

/// Lines in the peak list and on the trace.
pub(super) const PEAKS_MAX: usize = 8;
pub(super) const DB_PER_DIV: f32 = 10.0;

/// Peak list width; left axis; title line and frequency labels of the spectrum.
const PEAK_W: i32 = 212;
/// Height of the fixed header row of the peaks list.
pub(super) const PEAK_HEAD: i32 = 18;
/// Below this width the spectrum has no column of peaks beside the plot.
pub(super) const SPEC_NARROW_W: i32 = 480;
const AXIS_W: i32 = 34;
const TITLE_H: i32 = 20;
const XLABEL_H: i32 = 16;
/// Height of a pane with only a line of text.
const HINT_H: i32 = 60;
/// Band above the results table, as high as the close button.
const BAND_H: i32 = 40;
/// Row heights of the results table.
const ROW_MIN: i32 = 19;
const ROW_WANT: i32 = 26;
/// Width of the side column of the Results pane.
const SIDE_W: i32 = 300;
/// Time a shorter list of events waits before the pane shrinks (s): the plot should not jump with every record.
const SHRINK_AFTER: f64 = 3.0;

pub(super) fn harm_names() -> Vec<String> {
    PANE_HARMS.iter().map(|&h| if h == 0 { "All".to_string() } else { h.to_string() }).collect()
}

/// Columns and rows per column for `n` events in a height: one column while they are few (Default's Events pane).
pub(super) fn event_grid(n: usize, h: i32) -> (usize, usize) {
    let fit = (h / 20).max(1) as usize;
    let cols = if n <= 4 { 1 } else { 2 };
    (cols, n.div_ceil(cols).clamp(1, fit))
}

/// What the second pane keeps between frames.
#[derive(Default)]
pub struct PaneState {
    /// first row of the results table
    pub top: usize,
    /// the rows of the Events pane, refreshed a few times a second (`decrows.rs`)
    pub rows: Vec<super::decrows::MsgRow>,
    /// Default's Events pane (upstream's): the decoder events, a row per field, refreshed a few times a second
    pub events: Vec<tables::EventRow>,
    events_t: f64,
    /// the first row the Events pane shows, and the row chosen by a tap
    pub ev_top: usize,
    /// when the list of the Events pane was last scrolled: its bar shows for a moment after that, else it is not drawn
    pub ev_bar_t: Option<f64>,
    pub ev_sel: Option<super::decrows::EvSel>,
    /// rows the Events pane is high enough for, and when the list last needed them
    event_rows: usize,
    event_seen: f64,
    /// the Bus view: the views of the protocol modules, refreshed like the events
    pub views: Vec<(String, crate::protocols::View)>,
    /// per decoder: what its module keeps between records, and the view of the record last looked at
    pub view_slots: [super::busview::ViewSlot; DECODERS],
    /// past values of each measurement row, for the trend charts
    pub trend: Vec<Trend>,
}

/// Where the spectrum's parts go.
pub(super) struct SpecBox {
    pub title: Rect,
    pub plot: Rect,
    /// the sort button, and the list under it
    pub sort: Rect,
    pub list: Rect,
}

/// Where the rows and the facts of the peak list go (`Ui::peak_list`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PeakList {
    /// rows kept free, and the height of one
    pub rows: i32,
    pub pitch: i32,
    /// facts shown, the base line of the first and the distance between two
    pub facts: i32,
    pub first: i32,
    pub step: i32,
}

/// The nearest "round" step at or above `x`.
fn round_step(x: f64) -> f64 {
    if !(x > 0.0) || !x.is_finite() {
        return 1.0;
    }
    let d = 10f64.powf(x.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|k| k * d).find(|&s| s >= x * (1.0 - 1e-9)).unwrap_or(10.0 * d)
}

/// Grid of a chart: `nx` by `ny` divisions.
fn chart_grid(cv: &mut Canvas, g: Rect, nx: i32, ny: i32) {
    for i in 1..nx {
        cv.vline(g.x + i * (g.w - 1) / nx, g.y, g.y + g.h - 1, GRID_LINE);
    }
    for j in 1..ny {
        cv.hline(g.x, g.x + g.w - 1, g.y + j * (g.h - 1) / ny, GRID_LINE);
    }
    cv.rect(g, GRID_AXIS);
}

/// The largest of `fonts` in which every text is at most `w` wide.
fn fit_font<'a>(fonts: &[&'a Font], w: i32, texts: impl Iterator<Item = &'a str> + Clone) -> &'a Font {
    let fits = |f: &Font| texts.clone().all(|t| f.width(t) <= w);
    fonts.iter().copied().find(|f| fits(f)).unwrap_or(fonts[fonts.len() - 1])
}

// ---------------------------------------------------------------------------------------------------------------
// spectrum

impl Ui {
    /// Height of the waterfall under the spectrum.
    pub(super) fn spec_wf_h(&self, a: Rect, pane: bool) -> i32 {
        if self.m.spec_wf && !pane {
            a.h * 2 / 5
        } else {
            0
        }
    }

    /// Layout of the spectrum in `a`. In the full view the list starts under the overflow button, in the pane the close
    /// button sits beside the sort button.
    pub(super) fn spec_box(&self, a: Rect, pane: bool) -> SpecBox {
        // a narrow view keeps the width for the plot: the list of peaks is behind the overflow button's menu
        if a.w < SPEC_NARROW_W {
            let title = Rect::new(a.x + AXIS_W, a.y, (a.w - AXIS_W - 8).max(1), TITLE_H);
            let plot = Rect::new(title.x, a.y + TITLE_H, title.w, a.h - self.spec_wf_h(a, pane) - TITLE_H - XLABEL_H);
            return SpecBox { title, plot, sort: Rect::new(a.right(), a.y, 0, 0), list: Rect::new(a.right(), a.y, 0, 0) };
        }
        let col_x = a.x + a.w - PEAK_W;
        let title = Rect::new(a.x + AXIS_W, a.y, a.w - AXIS_W - PEAK_W - 8, TITLE_H);
        let plot = Rect::new(title.x, a.y + TITLE_H, title.w, a.h - self.spec_wf_h(a, pane) - TITLE_H - XLABEL_H);
        // the full view: under the full-screen and zoom buttons, where they sit at the top of this column. In
        // Studio the spectrum can be a view of its own beside the waveform, and those buttons are the waveform's:
        // with the spectrum docked over the waveform the list was put under buttons that lie below the whole view,
        // so the column stayed empty and the plot looked cut short (the owner, from the web remote of the unit)
        let zoom = self.zoom_btn().1;
        let mine = zoom.y >= a.y && zoom.bottom() <= a.bottom() && zoom.x >= a.x && zoom.right() <= a.right();
        let below = if mine { (zoom.bottom() + 2).max(a.y + 46) } else { a.y + 46 };
        // without those buttons the overflow button is alone at the top of the column: the sort button goes on its
        // line, left of it (the owner: both on one line)
        let more = self.view_btn();
        let beside = !mine && more.y >= a.y && more.bottom() <= a.y + 46 && more.x > col_x && more.right() <= a.right();
        let sort = if pane {
            Rect::new(col_x, a.y + 2, PEAK_W - 50, 36)
        } else if beside {
            Rect::new(col_x, more.y, more.x - 6 - col_x, more.h)
        } else {
            Rect::new(col_x, below, PEAK_W - 6, 36)
        };
        // a fixed header row of its own (Frequency / Level) between the button and the first line
        let y = sort.y + sort.h + 2 + PEAK_HEAD;
        SpecBox { title, plot, sort, list: Rect::new(col_x, y, PEAK_W - 6, a.y + a.h - y) }
    }

    /// What is drawn of the sort button `sort`: 26 px high, in the middle of its touch area.
    pub(super) fn spec_sort_chip(sort: Rect) -> Rect {
        let h = sort.h.min(26);
        Rect::new(sort.x, sort.y + (sort.h - h) / 2, sort.w, h)
    }

    /// Rows of the list as far as there is room: those the tracker keeps free (`Tracker::kept`), filled or not, so the
    /// facts under them stay where they are while lines come and go. The trace shows the lines of these rows: the
    /// numbers must match.
    fn peaks_shown(&self, b: &SpecBox) -> usize {
        self.azr.peak_rows.kept().min((b.list.h / 18).max(0) as usize)
    }

    /// Where the rows and `all` facts of the list go: from the rows kept free and the facts, not from the lines listed
    /// now.
    pub(super) fn peak_list(&self, b: &SpecBox, all: usize, pane: bool) -> PeakList {
        let (r, all) = (b.list, all as i32);
        let n = self.peaks_shown(b) as i32;
        let facts = all.min((r.h - n * 20) / 17).max(0);
        // a line gets up to two text rows, the facts the rest
        let pitch = if n > 0 { ((r.h - facts * 17) / n).min(if facts < all { r.h } else { 46 }) } else { 0 };
        let y0 = r.y + n * pitch + if n == 0 { 20 } else { 0 };
        let step = if facts > 0 { ((r.y + r.h - y0) / facts).min(if pane { 40 } else { 24 }) } else { 0 };
        PeakList { rows: n, pitch, facts, first: y0 + (step + 9) / 2, step }
    }

    fn sort_name(&self) -> &'static str {
        if self.m.spec_sort == 0 {
            "Peaks by frequency"
        } else {
            "Peaks by level"
        }
    }

    pub(super) fn sort_toggle(&mut self) {
        self.m.spec_sort = 1 - self.m.spec_sort.min(1);
        self.peaks_sort();
    }

    /// Title, grid and axis labels.
    pub(super) fn draw_spec_frame(&self, cv: &mut Canvas, b: &SpecBox, sp: &spectrum::Spectrum, pane: bool) {
        let f = self.fonts();
        let g = b.plot;
        let src = self.m.spec_src;
        let name = match src {
            WaveId::Ch(c) => self.ch_name(c),
            WaveId::Ref(i) => format!("R{}", i + 1),
        };
        let x = cv.text(&f.sb, b.title.x, b.title.y + 14, &name, self.wave_color(src));
        let mut t = format!(
            "{:.0} dB/div  \u{b7}  Ref {:.0} dBV  \u{b7}  RBW {}",
            DB_PER_DIV,
            self.m.spec_ref,
            si_short(sp.rbw, "Hz")
        );
        if self.azr.limit.is_some() {
            t.push_str(&format!("  \u{b7}  Limit: {} of {} over", self.azr.limit_over, self.azr.limit_n));
        }
        cv.text(&f.s, x + 10, b.title.y + 14, &t, LABEL);
        chart_grid(cv, g, HDIV as i32, VDIV as i32);
        // every division while the labels have room
        let every = if g.h as f32 / VDIV < (f.s.size + 2) as f32 { 2 } else { 1 };
        for j in (0..=VDIV as i32).step_by(every) {
            let s = format!("{:.0}", self.m.spec_ref - j as f32 * DB_PER_DIV);
            let y = (g.y + j * (g.h - 1) / VDIV as i32 + 4).clamp(g.y + 9, g.y + g.h);
            cv.text(&f.s, g.x - 5 - f.s.width(&s), y, &s, AXIS_TEXT);
        }
        let (f0, f1) = (sp.f0, sp.freq(sp.dbv.len().saturating_sub(1)));
        // from the right, so the end of the band always has its label; one that would touch the last is left out
        // and none under the grip of a dock divider (on a unit, 2026-11-20, "200 MHz" lay under it)
        let grips = self.dock_handles_over(if pane { dock::VKind::Pane } else { dock::VKind::View });
        let mut free = g.x + g.w;
        for i in (0..=HDIV as i32).rev() {
            let s = si_short(f0 + (f1 - f0) * i as f64 / HDIV as f64, "Hz");
            let w = f.s.width(&s);
            let x = (g.x + i * (g.w - 1) / HDIV as i32 - w / 2).clamp(g.x - AXIS_W + 2, (g.x + g.w - w).max(g.x - AXIS_W + 2));
            let under = grips.iter().any(|h| overlaps(*h, Rect::new(x, g.y + g.h + 1, w, 14)));
            if (x + w + 10 <= free || i == HDIV as i32) && !under {
                cv.text(&f.s, x, g.y + g.h + 13, &s, AXIS_TEXT);
                free = x;
            }
        }
    }

    /// Numbered tags on the trace, the same numbers as in the list. Tags that would collide move up.
    pub(super) fn draw_spec_marks(&self, cv: &mut Canvas, b: &SpecBox, sp: &spectrum::Spectrum, top: f32) {
        let f = self.fonts();
        let g = b.plot;
        let span = sp.df * (sp.dbv.len().max(2) - 1) as f64;
        if !(span > 0.0) {
            return;
        }
        cv.set_clip(Rect::new(g.x, g.y, g.w + 8, g.h));
        let mut placed: Vec<Rect> = Vec::new();
        for row in self.azr.peak_rows.rows().take(self.peaks_shown(b)) {
            let (m, color) = (row.m, row.ink(ACCENT));
            let x = g.x + ((m.f - sp.f0) / span * (g.w - 1) as f64).round() as i32;
            let y = (g.y as f32 + (top - m.dbv as f32) / DB_PER_DIV * (g.h as f32 / VDIV)) as i32;
            let mut r = Rect::new(x - 7, (y - 20).max(g.y + 1), 15, 14);
            while placed.iter().any(|p| overlaps(*p, r)) {
                r.y += 15;
            }
            placed.push(r);
            cv.vline(x, r.y + r.h, y.max(r.y + r.h), color);
            cv.round(r, 3, color, 255);
            cv.text_in(&f.sb, r, 1, &format!("{}", row.n), DARK_TEXT);
        }
        cv.no_clip();
    }

    /// Facts beside the peaks in the list: first what the view would otherwise not say. Which facts there are follows the
    /// settings only: a value not known yet is a dash, so the rows under it do not move when it comes.
    pub(super) fn spec_facts(&self, sp: &spectrum::Spectrum, pane: bool) -> Vec<(String, String)> {
        let db = |x: f64, u: &str| format!("{:.1} {}", x, u);
        let mut v = Vec::new();
        if self.azr.limit.is_some() {
            v.push(("Limit".to_string(), format!("{} of {} over", self.azr.limit_over, self.azr.limit_n)));
            let worst =
                self.azr.limit_worst.map_or("-".into(), |(hz, over)| format!("+{:.1} dB {}", over, si_short(hz, "Hz")));
            v.push(("Worst".to_string(), worst));
        }
        let dist = self.m.spec_dist && !pane;
        if let Some(d) = self.azr.dist.as_ref().filter(|_| dist) {
            v.push(("f1".to_string(), format!("{} {}", si(d.f1, "Hz"), db(d.a1_dbv, "dBV"))));
            v.push(("THD".to_string(), format!("{} ({:.3} %)", db(d.thd_db, "dB"), d.thd_pct)));
            v.push(("THD+N".to_string(), db(d.thdn_db, "dB")));
            v.push(("SNR".to_string(), db(d.snr_db, "dB")));
            v.push(("SINAD".to_string(), db(d.sinad_db, "dB")));
            v.push(("SFDR".to_string(), db(d.sfdr_dbc, "dBc")));
            v.push(("ENOB".to_string(), format!("{:.2} bit", d.enob)));
        } else if dist {
            v.extend(["f1", "THD", "THD+N", "SNR", "SINAD", "SFDR", "ENOB"].map(|l| (l.to_string(), "-".to_string())));
        }
        let ac = spectrum::acpr(sp, self.m.spec_acpr_w, self.m.spec_acpr_s);
        let dbn = |x: f64| if x.is_finite() { format!("{:.1} dB", x) } else { "-".into() };
        v.push(("ACPR".to_string(), if ac.ratio.is_finite() { format!("{:.3}", ac.ratio) } else { "-".into() }));
        v.push(("ACPR lo".to_string(), dbn(ac.lower_db)));
        v.push(("ACPR hi".to_string(), dbn(ac.upper_db)));
        v.push(("Noise floor".to_string(), db(sp.floor_dbv, "dBV")));
        let stop = sp.freq(sp.dbv.len().saturating_sub(1));
        v.push(("Band".to_string(), format!("{} to {}", si_short(sp.f0, "Hz"), si_short(stop, "Hz"))));
        v.push(("Window".to_string(), self.m.spec_win.name().to_string()));
        v.push((
            "Trace".to_string(),
            ["Normal", "Average", "Max hold", "Min hold"][self.m.spec_trace.min(3)].to_string(),
        ));
        v
    }

    /// The list: sort button, one row per line with a bar for its height over the noise, facts in what is left. The rows
    /// the tracker keeps free stay when their lines go, so the facts stay put while lines come and go; a held line is
    /// dim, with its last values.
    pub(super) fn draw_peaks(&self, cv: &mut Canvas, b: &SpecBox, sp: &spectrum::Spectrum, pane: bool) {
        let f = self.fonts();
        if b.sort.w == 0 { return; }
        // the button is drawn 26 px high in its touch area of 36, with the text of the list's size: at the height
        // of the touch area and in the menu font it was the largest text of the view (the owner, from the unit)
        let chip = Self::spec_sort_chip(b.sort);
        btn(cv, chip, BTN, BTN_BORDER);
        cv.text_in(super::fit_font(&[&f.sb, &f.s], chip.w - 8, self.sort_name()), chip, 1, self.sort_name(), TEXT);
        let r = b.list;
        // the header row: above the list, never over a line of it
        let head = Rect::new(r.x, r.y - PEAK_HEAD, r.w, PEAK_HEAD);
        cv.fill(head, ROW_ALT);
        cv.text(&f.s, head.x + 22, head.y + head.h - 5, "Frequency", DIM);
        let lv = "Level";
        cv.text(&f.s, head.right() - 4 - f.s.width(lv), head.y + head.h - 5, lv, DIM);
        let facts = self.spec_facts(sp, pane);
        let at = self.peak_list(b, facts.len(), pane);
        let (n, pitch) = (at.rows, at.pitch);
        let top = self.azr.peak_rows.rows().take(n as usize).map(|p| p.m.dbv).fold(f64::MIN, f64::max);
        let strongest = self.azr.peak_rows.rows().map(|p| p.m.dbv).fold(f64::MIN, f64::max);
        for (k, p) in self.azr.peak_rows.rows().take(n as usize).enumerate() {
            let (m, color) = (p.m, p.ink(ACCENT));
            let y = r.y + k as i32 * pitch;
            let row = Rect::new(r.x, y, r.w, pitch);
            if k % 2 == 1 {
                cv.fill(row, ROW_ALT);
            }
            let tag = Rect::new(r.x + 2, y + (pitch.min(20) - 14) / 2, 15, 14);
            cv.round(tag, 3, color, 255);
            cv.text_in(&f.sb, tag, 1, &format!("{}", p.n), DARK_TEXT);
            let ty = tag.y + 12;
            cv.text(&f.sb, r.x + 22, ty, &si_digits(m.f, "Hz", 5), p.ink(TEXT));
            let s = format!("{:.1} dBV", m.dbv);
            cv.text(&f.s, r.x + r.w - 4 - f.s.width(&s), ty, &s, p.ink(LABEL));
            // height over the noise on the scale of the list
            let span = (top - sp.floor_dbv).max(1.0);
            let w = (((m.dbv - sp.floor_dbv) / span).clamp(0.0, 1.0) * (r.w - 26) as f64) as i32;
            if pitch >= 36 {
                let s =
                    if m.dbv == strongest { "strongest".to_string() } else { format!("{:.1} dBc", m.dbv - strongest) };
                cv.text(&f.s, r.x + 22, ty + 15, &s, DIM);
            }
            cv.fill(Rect::new(r.x + 22, y + pitch - 3, w, 2), scale(color, 150));
        }
        if self.azr.peak_rows.rows().next().is_none() {
            cv.text(&f.s, r.x + 4, r.y + 14, "No lines above the noise", DIM);
        }
        // a list that does not fit pages: a tap on it shows the next facts
        let nf = at.facts;
        let first = if nf > 0 && facts.len() > nf as usize { self.studio.facts_first.min(facts.len() - 1) } else { 0 };
        if nf > 0 && facts.len() > nf as usize {
            cv.text(&f.s, r.x + r.w - 12, r.y + r.h - 2, "\u{b7}\u{b7}\u{b7}", DIM);
        }
        cv.set_clip(r);
        for (k, (l, v)) in facts.iter().skip(first).take(nf as usize).enumerate() {
            let y = at.first + k as i32 * at.step;
            cv.text(&f.s, r.x + 4, y, l, DIM);
            cv.text(&f.s, r.x + r.w - 4 - f.s.width(v), y, v, LABEL);
        }
        cv.no_clip();
    }

    /// How many facts fit under the peaks of a list `r` (the same count `draw_peaks` uses).
    pub(super) fn spec_facts_fit(&self, b: &SpecBox) -> usize {
        let n = self.peaks_shown(b) as i32;
        ((b.list.h - n * 20) / 17).max(0) as usize
    }

    /// A tap on the list of a spectrum (`pane`: the one in the pane) that has more facts than room: the next ones.
    pub(super) fn spec_facts_page(&mut self, b: &SpecBox, pane: bool, x: i32, y: i32) -> bool {
        if !b.list.contains(x, y) { return false; }
        let Some(sp) = self.azr.spec.clone() else { return false };
        let total = self.spec_facts(&sp, pane).len();
        let fit = self.spec_facts_fit(b).max(1);
        if total <= fit { return false; }
        let next = self.studio.facts_first + fit;
        self.studio.facts_first = if next >= total { 0 } else { next };
        true
    }
}

// ---------------------------------------------------------------------------------------------------------------
// results

/// Columns of the results table: heading, relative width.
const RESULT_COLS: [(&str, i32); 8] = [
    ("Source", 54),
    ("Measurement", 136),
    ("Now", 88),
    ("Mean", 88),
    ("Min", 88),
    ("Max", 88),
    ("\u{3c3}", 80),
    ("Count", 60),
];

/// Left edges of the columns in a table `w` wide, and the end.
fn result_cols(w: i32) -> Vec<i32> {
    let sum: i32 = RESULT_COLS.iter().map(|c| c.1).sum();
    let mut x = 0;
    let mut v = vec![0];
    for c in &RESULT_COLS {
        x += c.1 * w / sum;
        v.push(x);
    }
    v
}

#[cfg(test)]
pub(super) fn tests_result_cols(w: i32) -> Vec<i32> {
    result_cols(w)
}

/// The cells of a results row.
pub(super) struct ResultRow {
    ch: WaveId,
    pub(super) cells: [String; 8],
}

impl Ui {
    /// Rows of the side column of the Results pane: cursors, peak list.
    fn results_side_rows(&self) -> i32 {
        let cur = match self.m.cursor {
            CursorMode::Off => 0,
            CursorMode::Time | CursorMode::Volt => 3,
            _ => 4,
        };
        cur + if self.wave_ready(self.m.spec_src) { 5 } else { 0 }
    }

    /// Height the current pane wants.
    pub(super) fn pane_want(&self) -> i32 {
        let n = (self.m.meas.len() + self.m.meas2.len()) as i32;
        match self.m.pane {
            tables::PANE_RESULTS => {
                let side = self.results_side_rows();
                if n == 0 && side == 0 {
                    return HINT_H;
                }
                (BAND_H + n.max(1) * ROW_WANT).max(BAND_H + side * 18)
            }
            // Default's pane is upstream's: rows of 24 pixels, the hint while there are none
            tables::PANE_EVENTS if self.m.layout == Layout::Default && self.pn.event_rows > 0 => {
                self.pn.event_rows as i32 * 24
            }
            tables::PANE_EVENTS if self.m.layout == Layout::Default => HINT_H,
            tables::PANE_EVENTS => super::decrows::want_h(self.pn.event_rows),
            tables::PANE_BUS if self.pn.views.is_empty() => HINT_H,
            tables::PANE_BUS => self.bus_view_h(),
            tables::PANE_TREND if n == 0 => HINT_H,
            tables::PANE_FILTER if !self.filter_pane_ready() => HINT_H,
            tables::PANE_SPECTRUM if !self.wave_ready(self.m.spec_src) => HINT_H,
            _ => i32::MAX / 2,
        }
    }

    /// Per frame: the slow content of the pane, a few times a second.
    pub(super) fn pane_tick(&mut self) {
        if !matches!(self.m.pane, tables::PANE_EVENTS | tables::PANE_BUS) || (self.now - self.pn.events_t).abs() < 0.25
        {
            return;
        }
        self.pn.events_t = self.now;
        if self.m.pane == tables::PANE_BUS {
            self.pn.views = self.bus_views();
            return;
        }
        let want = if self.m.layout == Layout::Default {
            // upstream's pane: the events in one column while they are few, else two
            self.pn.events = self.decode_events();
            let n = self.pn.events.len();
            n.div_ceil(if n <= 4 { 1 } else { 2 })
        } else {
            self.pn.rows = self.decode_rows();
            self.events_count()
        };
        if want >= self.pn.event_rows {
            (self.pn.event_rows, self.pn.event_seen) = (want, self.now);
        } else if self.now - self.pn.event_seen > SHRINK_AFTER {
            self.pn.event_rows = want;
        }
    }

    pub(super) fn result_rows(&self) -> Vec<ResultRow> {
        self.meas_rows()
            .iter()
            .enumerate()
            .filter(|(_, r)| !self.meas_row_hidden(r))
            .map(|(i, r)| {
                let st = self.results.rows.get(i).copied().unwrap_or_default();
                let n = st.n.max(1) as f64;
                let mean = st.sum / n;
                let sd = (st.sumsq / n - mean * mean).max(0.0).sqrt();
                let val = |v: f64| if st.n == 0 { "----".to_string() } else { r.fmt4(v) };
                // a pair names both channels
                let src = self.m.meas2.get(i.wrapping_sub(self.m.meas.len())).map_or(self.wave_name(r.src), |p| format!("{}-{}", self.wave_name(p.1), self.wave_name(p.2)));
                let show = self.m.meas_show;
                let keep = |i: usize, s: String| if show[i] { s } else { String::new() };
                ResultRow { ch: r.src, cells: [src, r.name.clone(), r.fmt4(r.v), val(mean), keep(1, val(st.min)), keep(2, val(st.max)), keep(0, val(sd)), fmt_count(st.n as f64)] }
            })
            .collect()
    }

    /// Band, table rectangle, side column of the pane in `r`.
    fn results_box(&self, r: Rect) -> (Rect, Option<Rect>) {
        let side = self.results_side_rows() > 0;
        let w = if side { r.w - SIDE_W - 8 } else { r.w };
        (
            Rect::new(r.x, r.y, w, r.h),
            side.then(|| Rect::new(r.x + r.w - SIDE_W, r.y + BAND_H, SIDE_W - 6, r.h - BAND_H)),
        )
    }

    /// Rows that fit, and their pitch: the rows share the height of the pane.
    pub(super) fn results_fit(r: Rect, n: usize) -> (usize, i32) {
        let room = r.h - BAND_H;
        let fit = ((room / ROW_MIN).max(1) as usize).min(n.max(1));
        (fit, room / fit as i32)
    }

    /// The scroll bar of the Results pane and its rows, while the pane shows them.
    pub(super) fn results_bar(&self) -> Option<(scroll::Bar, Rect)> {
        if self.pane_h() == 0 || self.m.pane != tables::PANE_RESULTS {
            return None;
        }
        let r = self.pane_rect();
        let n = self.meas_shown_count();
        let (fit, pitch) = Self::results_fit(r, n);
        let (t, _) = self.results_box(r);
        let rows = Rect::new(t.x, t.y + BAND_H, t.w, fit as i32 * pitch);
        let track = Rect::new(t.x + t.w - scroll::BAR_W, rows.y, scroll::BAR_W, rows.h);
        Some((scroll::Bar { track, total: n as i32, shown: fit as i32, pos: self.pn.top as i32 }, rows))
    }

    /// Height of a row of the Results pane.
    pub(super) fn results_row_pitch(&self) -> i32 {
        Self::results_fit(self.pane_rect(), self.meas_shown_count()).1
    }

    fn draw_results_pane(&self, cv: &mut Canvas, r: Rect) {
        let f = self.fonts();
        let rows = self.result_rows();
        let (t, side) = self.results_box(r);
        if rows.is_empty() {
            cv.text(&f.sb, t.x + 12, t.y + (r.h + 9) / 2, "No measurements: tap Measure", DIM);
        } else {
            self.draw_result_table(cv, r, t, &rows);
        }
        if let Some(s) = side {
            cv.vline(s.x - 5, r.y + 4, r.y + r.h - 5, LINE);
            self.draw_results_side(cv, s);
        }
    }

    fn draw_result_table(&self, cv: &mut Canvas, r: Rect, t: Rect, rows: &[ResultRow]) {
        let f = self.fonts();
        let (fit, pitch) = Self::results_fit(r, rows.len());
        // a longer list keeps its scroll bar at the right of the rows
        let bar = (rows.len() > fit).then(|| scroll::Bar {
            track: Rect::new(t.x + t.w - scroll::BAR_W, t.y + BAND_H, scroll::BAR_W, fit as i32 * pitch),
            total: rows.len() as i32,
            shown: fit as i32,
            pos: self.pn.top as i32,
        });
        let t = if bar.is_some() { Rect::new(t.x, t.y, t.w - scroll::BAR_W - 4, t.h) } else { t };
        let top = self.pn.top.min(rows.len() - fit);
        let band = format!("Measurements  \u{b7}  {}", rows.len());
        let bx = cv.text(&f.sb, t.x + 12, t.y + 16, &band, TEXT);
        if rows.len() > fit {
            let s = format!("rows {} to {}", top + 1, top + fit);
            cv.text(&f.s, (t.x + 150).max(bx + 14), t.y + 16, &s, DIM);
        }
        let x = result_cols(t.w - 16);
        let x0 = t.x + 12;
        let head_y = t.y + BAND_H - 6;
        for (k, c) in RESULT_COLS.iter().enumerate().take(x.len() - 1) {
            if (4..=6).contains(&k) && !self.m.meas_show[[1, 2, 0][k - 4]] { continue; }
            // words on the left, numbers on the right of their column
            let tx = if k < 2 { x0 + x[k] } else { x0 + x[k + 1] - 8 - f.s.width(c.0) };
            cv.text(&f.s, tx, head_y, c.0, DIM);
        }
        cv.hline(t.x + 6, t.x + t.w - 6, t.y + BAND_H - 1, LINE);
        // the largest font every cell of a column fits in
        let col_w = (2..7).map(|k| x[k + 1] - x[k] - 6).min().unwrap_or(40);
        let shown = &rows[top..top + fit];
        // the normal size last: the larger text sizes fall back to it where a column is too narrow
        let n = crate::font::Fonts::get(0);
        let fonts: &[&Font] = if pitch >= 40 {
            &[&f.lb, &f.mb, &f.sb, &n.sb]
        } else if pitch >= 24 {
            &[&f.mb, &f.sb, &n.sb]
        } else {
            &[&f.sb, &n.sb]
        };
        let vf = fit_font(fonts, col_w, shown.iter().map(|w| w.cells[2].as_str()));
        let stats: &[&Font] = if pitch >= 24 { &[&f.m, &f.s, &n.s] } else { &[&f.s, &n.s] };
        let plain = fit_font(stats, col_w, shown.iter().flat_map(|w| w.cells[3..7].iter().map(|s| s.as_str())));
        for (i, w) in shown.iter().enumerate() {
            let y = t.y + BAND_H + i as i32 * pitch;
            let row = Rect::new(t.x, y, t.w, pitch);
            if i % 2 == 1 {
                cv.fill(row, ROW_ALT);
            }
            let col = self.wave_color(w.ch);
            cv.fill(Rect::new(t.x + 2, y + 1, 3, pitch - 2), col);
            let ty = y + (pitch + vf.size * 3 / 4) / 2;
            cv.text(&f.sb, x0 + x[0], ty, &w.cells[0], col);
            // the name in the figures' font, or the smallest of the text size it fits in
            let room = x[2] - x[1] - 6;
            let name_font = if plain.width(&w.cells[1]) <= room && plain.size >= f.s.size {
                plain
            } else {
                fit_font(&[&f.s, &n.s], room, std::iter::once(w.cells[1].as_str()))
            };
            cv.text(name_font, x0 + x[1], ty, &w.cells[1], LABEL);
            for k in 2..8 {
                let (font, c) = match k {
                    2 => (vf, col),
                    7 => (fit_font(&[&f.s, &n.s], x[8] - x[7] - 8, std::iter::once(w.cells[7].as_str())), DIM),
                    _ => (plain, LABEL),
                };
                cv.text(font, x0 + x[k + 1] - 8 - font.width(&w.cells[k]), ty, &w.cells[k], c);
            }
        }
        if let Some(b) = bar {
            b.draw(cv);
        }
    }

    /// Cursor read-out and peak list beside the table; their rows share the height.
    fn draw_results_side(&self, cv: &mut Canvas, s: Rect) {
        let f = self.fonts();
        let cur = self.cursor_values();
        let peaks: Option<Vec<_>> = self.azr.spec.as_ref().map(|_| self.azr.peak_rows.rows().collect());
        let cur_rows = if cur.is_empty() { 0 } else { 1 + cur.len().div_ceil(2) as i32 };
        // one column of peaks when every row has 24 px (a monitor), else two columns of half the rows; the rows the
        // list keeps free, filled or not, so the cursors above do not move
        let kept = self.azr.peak_rows.kept().max(1);
        let single = peaks.is_some() && s.h >= (cur_rows + 1 + kept as i32) * 24;
        let per = if single { kept } else { kept.div_ceil(2) };
        let peak_rows = peaks.as_ref().map_or(0, |_| 1 + per as i32);
        let rows = cur_rows + peak_rows;
        if rows == 0 {
            return;
        }
        // the rows stand close together from the top, not spread over the whole height; the figures are larger when
        // each has the room for it
        let pitch = (s.h / rows).min(34);
        let (fs, fb) = if pitch >= 28 { (&f.m, &f.mb) } else { (&f.s, &f.sb) };
        let half = if single { s.w } else { s.w / 2 };
        let line = |k: i32| s.y + k * pitch + (pitch + 9) / 2;
        if !cur.is_empty() {
            let mode = match self.m.cursor {
                CursorMode::Volt => "Volt",
                CursorMode::Track => "Track",
                CursorMode::Xy => "XY",
                _ => "Time",
            };
            cv.text(
                &f.sb,
                s.x,
                line(0),
                &format!(
                    "Cursors  \u{b7}  {}  \u{b7}  {}",
                    mode,
                    self.cursor_badge().map_or("No source".into(), |(label, _)| label)
                ),
                TEXT,
            );
            for (i, (l, v)) in cur.iter().enumerate() {
                let (x, y) = (s.x + (i as i32 % 2) * half, line(1 + i as i32 / 2));
                cv.text(fs, x, y, l, DIM);
                cv.text(fb, x + s.w / 2 - 8 - fb.width(v), y, v, TEXT);
            }
        }
        let Some(p) = peaks else { return };
        let y0 = cur_rows;
        let spec = match self.m.spec_src {
            WaveId::Ch(c) => self.ch_name(c),
            WaveId::Ref(i) => format!("R{}", i + 1),
        };
        cv.text(fb, s.x, line(y0), &format!("Peaks  \u{b7}  {}  \u{b7}  dBV", spec), TEXT);
        if p.is_empty() {
            cv.text(fs, s.x, line(y0 + 1), "No lines above the noise", DIM);
        }
        let th = fb.size.max(14);
        for (i, row) in p.iter().enumerate() {
            let (x, y) = (s.x + (i / per) as i32 * half, line(y0 + 1 + (i % per) as i32));
            let tag = Rect::new(x, y - th + 3, th + 1, th);
            cv.round(tag, 3, row.ink(ACCENT), 255);
            cv.text_in(fb, tag, 1, &format!("{}", row.n), DARK_TEXT);
            cv.text(fs, x + th + 5, y, &si_digits(row.m.f, "Hz", 4), row.ink(LABEL));
            let v = format!("{:.1}", row.m.dbv);
            cv.text(fb, x + half - 8 - fb.width(&v), y, &v, row.ink(TEXT));
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// trend

/// Points of a trend, and the time one covers at the start: when it is full, neighbours merge and the time doubles, so a
/// trend reaches back as far as the scope has run.
const TREND_PTS: usize = 480;
const TREND_STEP: f64 = 0.1;
/// Values of a chart's scale: the fraction cut off at each end (a stray record must not set the scale), the margin, the
/// smallest span relative to the value (the last digits are no signal), the hold before it tightens (points).
const SCALE_CUT: f64 = 0.02;
const SCALE_MARGIN: f64 = 0.15;
const SCALE_MIN_REL: f64 = 1e-3;
const SCALE_HOLD: u32 = 30;
/// Time axes of a chart, s: fifths of them are round numbers.
const TREND_WINDOWS: [f64; 16] =
    [10.0, 15.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 75.0, 100.0, 150.0, 200.0, 300.0, 600.0, 1200.0, 3600.0];
/// Width of the value card and of the y labels of a chart.
const CARD_W: i32 = 128;
const YLABEL_W: i32 = 68;
/// Narrower than this the plot leaves the card out and shows the values on a line under the title.
const PLOT_MIN_W: i32 = 220;
const SUMMARY_H: i32 = 22;
/// Two charts go one over the other when side by side each would be narrower than this.
const CHART_MIN_W: i32 = 420;
const CHART_MIN_H: i32 = 150;

/// How long ago, as an axis label: whole seconds, minutes or hours where they are whole.
fn trend_ago(s: f64) -> String {
    let n = |v: f64| if (v - v.round()).abs() < 1e-6 { format!("{v:.0}") } else { format!("{v:.1}") };
    if s >= 3600.0 && (s / 3600.0).fract() == 0.0 { format!("-{} h", n(s / 3600.0)) }
    else if s >= 120.0 { format!("-{} min", n(s / 60.0)) }
    else { format!("-{} s", n(s)) }
}

/// The time labels under a trend plot `w` wide, as (x from the plot's left, text): as many divisions as fit with a gap
/// between the labels, the last one "now".
pub(super) fn trend_time_labels(window: f64, w: i32, width: impl Fn(&str) -> i32) -> Vec<(i32, String)> {
    for n in [5, 4, 2, 1] {
        let texts: Vec<String> = (0..=n).map(|i| if i == n { "now".to_string() } else { trend_ago(window * (n - i) as f64 / n as f64) }).collect();
        let widest = texts.iter().map(|s| width(s)).max().unwrap_or(0);
        // the end labels sit inside the plot, so a division holds one whole label and half of the next
        if n > 1 && widest * 3 / 2 + 10 > (w - 1) / n { continue; }
        return texts.into_iter().enumerate().map(|(i, s)| {
            let tw = width(&s);
            let x = (i as i32 * (w - 1) / n - tw / 2).clamp(0, (w - tw).max(0));
            (x, s)
        }).collect();
    }
    Vec::new()
}

/// A stretch of time of a trend: its mean, smallest and largest value.
#[derive(Clone, Copy, Debug)]
pub struct TrendPt {
    pub t: f64,
    pub v: f32,
    pub lo: f32,
    pub hi: f32,
}

/// History of one measurement.
#[derive(Clone, Debug)]
pub struct Trend {
    pub pts: VecDeque<TrendPt>,
    step: f64,
    /// open point: start, sum, count, smallest, largest
    open: (f64, f64, u32, f32, f32),
    /// the scale of the chart: bottom, top, tick distance
    pub scale: Option<(f64, f64, f64)>,
    /// points the data has been far inside the scale
    slack: u32,
    /// smallest and largest value of the history
    pub range: Option<(f64, f64)>,
}

impl Default for Trend {
    fn default() -> Trend {
        Trend {
            pts: VecDeque::new(),
            step: TREND_STEP,
            open: (f64::NAN, 0.0, 0, f32::MAX, f32::MIN),
            scale: None,
            slack: 0,
            range: None,
        }
    }
}

impl Trend {
    /// A new value at time `t`.
    pub fn push(&mut self, t: f64, v: f64) {
        if self.open.0.is_nan() {
            self.open.0 = t;
        }
        if t - self.open.0 >= self.step {
            self.close();
            self.open.0 = t;
        }
        if v.is_finite() {
            let o = &mut self.open;
            (o.1, o.2, o.3, o.4) = (o.1 + v, o.2 + 1, o.3.min(v as f32), o.4.max(v as f32));
        }
    }

    /// The open point goes into the history (a stretch without a value is a gap), the scale follows.
    fn close(&mut self) {
        let (t, sum, n, lo, hi) = self.open;
        let p = if n > 0 {
            TrendPt { t, v: (sum / n as f64) as f32, lo, hi }
        } else {
            TrendPt { t, v: f32::NAN, lo: f32::NAN, hi: f32::NAN }
        };
        self.pts.push_back(p);
        self.open = (t, 0.0, 0, f32::MAX, f32::MIN);
        if self.pts.len() >= TREND_PTS {
            self.merge();
        }
        self.rescale();
    }

    fn merge(&mut self) {
        let old = std::mem::take(&mut self.pts);
        let mut it = old.into_iter();
        while let Some(a) = it.next() {
            let p = match it.next() {
                Some(b) if a.v.is_nan() => b,
                Some(b) if b.v.is_nan() => a,
                Some(b) => TrendPt { t: a.t, v: (a.v + b.v) / 2.0, lo: a.lo.min(b.lo), hi: a.hi.max(b.hi) },
                None => a,
            };
            self.pts.push_back(p);
        }
        self.step *= 2.0;
    }

    /// Scale of the chart: the data without its extremes and a margin, on round ticks. It widens at once, and tightens
    /// only when the data has used less than half of it for a while, so noise does not make it jump.
    fn rescale(&mut self) {
        let mut v: Vec<f32> = self.pts.iter().map(|p| p.v).filter(|x| x.is_finite()).collect();
        if v.is_empty() {
            return;
        }
        self.range = self.pts.iter().filter(|p| p.lo.is_finite()).fold(None, |r: Option<(f64, f64)>, p| {
            Some(r.map_or((p.lo as f64, p.hi as f64), |(a, b)| (a.min(p.lo as f64), b.max(p.hi as f64))))
        });
        // where the data is now: the middle of the last three, a single stray point is not that
        let mut end: Vec<f32> = v[v.len().saturating_sub(3)..].to_vec();
        end.sort_by(f32::total_cmp);
        let last = end[end.len() / 2] as f64;
        v.sort_by(f32::total_cmp);
        let cut = (v.len() as f64 * SCALE_CUT) as usize;
        let (lo, hi) = ((v[cut] as f64).min(last), (v[v.len() - 1 - cut] as f64).max(last));
        let mid = (lo + hi) / 2.0;
        let span = (hi - lo).max(mid.abs() * SCALE_MIN_REL).max(1e-12);
        let (lo, hi) = (mid - span * (0.5 + SCALE_MARGIN), mid + span * (0.5 + SCALE_MARGIN));
        let snap = |lo: f64, hi: f64| {
            let tick = round_step((hi - lo) / 4.0);
            ((lo / tick).floor() * tick, (hi / tick).ceil() * tick, tick)
        };
        match self.scale {
            None => self.scale = Some(snap(lo, hi)),
            Some((a, b, _)) if lo < a || hi > b => {
                self.scale = Some(snap(lo.min(a), hi.max(b)));
                self.slack = 0;
            }
            Some((a, b, _)) if hi - lo < 0.5 * (b - a) => {
                self.slack += 1;
                if self.slack >= SCALE_HOLD {
                    self.scale = Some(snap(lo, hi));
                    self.slack = 0;
                }
            }
            _ => self.slack = 0,
        }
    }
}

impl Ui {
    /// New measurement values for the trends; `fresh` means the list changed or was reset.
    pub(super) fn trend_update(&mut self, fresh: bool, rows: &[tools::MeasRow]) {
        if fresh {
            self.pn.trend.clear();
        }
        self.pn.trend.resize(rows.len(), Trend::default());
        for (t, r) in self.pn.trend.iter_mut().zip(rows) {
            t.push(self.now, r.v);
        }
    }

    /// Choices of a chart: by the list, off, the measurements.
    pub(super) fn trend_options(&self) -> Vec<String> {
        let mut v = vec!["Auto".to_string(), "Off".to_string()];
        // a pair says its channels in its name
        let single = self.m.meas.len();
        v.extend(self.meas_rows().iter().enumerate().map(|(i, r)| {
            if i < single {
                format!("{} {}", self.wave_name(r.src), r.name)
            } else {
                r.name.clone()
            }
        }));
        v
    }

    /// Rows the charts show, in chart order: (chart, row).
    pub(super) fn trend_charts(&self) -> Vec<(usize, usize)> {
        let n = self.meas_rows().len();
        (0..2)
            .filter_map(|k| match self.m.trend_sel[k] {
                1 => None,
                s if s >= 2 && s - 2 < n => Some((k, s - 2)),
                _ => (k < n).then_some((k, k)),
            })
            .collect()
    }

    /// The charts side by side, or one over the other where the pane is too narrow for two plots next to each other.
    pub(super) fn chart_rects(r: Rect, n: usize) -> Vec<Rect> {
        let gaps = 8 * (n as i32 - 1).max(0);
        if n > 1 && (r.w - gaps) / (n as i32) < CHART_MIN_W && (r.h - gaps) / (n as i32) >= CHART_MIN_H {
            let h = (r.h - gaps) / n as i32;
            return (0..n as i32).map(|i| Rect::new(r.x, r.y + i * (h + 8), r.w, h)).collect();
        }
        let w = (r.w - gaps) / (n as i32).max(1);
        (0..n as i32).map(|i| Rect::new(r.x + i * (w + 8), r.y, w, r.h)).collect()
    }

    /// The plot of a chart and, when the value card fits at its right, the card. Without the card the values are a
    /// line under the title.
    pub(super) fn chart_parts(c: Rect) -> (Rect, Option<Rect>) {
        if c.w - YLABEL_W - CARD_W - 8 >= PLOT_MIN_W {
            let g = Rect::new(c.x + YLABEL_W, c.y + TITLE_H, c.w - YLABEL_W - CARD_W - 8, c.h - TITLE_H - XLABEL_H);
            return (g, Some(Rect::new(c.x + c.w - CARD_W - 2, c.y + 2, CARD_W, c.h - 4)));
        }
        let top = TITLE_H + SUMMARY_H;
        (Rect::new(c.x + YLABEL_W, c.y + top, c.w - YLABEL_W - 10, c.h - top - XLABEL_H), None)
    }

    fn draw_trends(&self, cv: &mut Canvas, r: Rect) {
        let f = self.fonts();
        let rows = self.meas_rows();
        let charts = self.trend_charts();
        if rows.is_empty() || charts.is_empty() {
            let s = if rows.is_empty() {
                "No measurements: tap Measure"
            } else {
                "Both charts off: Display > Trend chart 1, 2"
            };
            cv.text(&f.sb, r.x + 12, r.y + (r.h + 9) / 2, s, DIM);
            return;
        }
        for (c, &(_, row)) in Self::chart_rects(r, charts.len()).into_iter().zip(&charts) {
            self.draw_chart(cv, c, &rows[row], self.pn.trend.get(row));
        }
    }

    /// One chart: title and plot on the left, a card with the value on the right.
    fn draw_chart(&self, cv: &mut Canvas, c: Rect, row: &tools::MeasRow, t: Option<&Trend>) {
        let f = self.fonts();
        let col = self.wave_color(row.src);
        let x = cv.text(&f.sb, c.x + 8, c.y + 15, &self.wave_name(row.src), col);
        cv.text(&f.sb, x + 8, c.y + 15, &row.name, TEXT);
        let (g, card) = Self::chart_parts(c);
        match card {
            Some(card) => self.draw_trend_card(cv, card, row, t),
            None => self.draw_trend_summary(cv, Rect::new(c.x + 8, c.y + TITLE_H, c.w - 16, SUMMARY_H), row, t),
        }
        let Some((t, (lo, hi, tick))) = t.and_then(|t| t.scale.map(|s| (t, s))) else {
            chart_grid(cv, g, 5, 4);
            cv.text_in(&f.s, g, 1, "collecting values", DIM);
            return;
        };
        let now = t.pts.back().map_or(0.0, |p| p.t);
        let age = now - t.pts.front().map_or(now, |p| p.t);
        let window = TREND_WINDOWS.iter().copied().find(|&w| w >= age).unwrap_or((age / 3600.0).ceil() * 3600.0);
        chart_grid(cv, g, 5, 1);
        let y_of = |v: f64| g.y + g.h - 1 - ((v - lo) / (hi - lo) * (g.h - 1) as f64).round() as i32;
        let big = lo.abs().max(hi.abs()) as f32;
        let mut v = (lo / tick).ceil() * tick;
        while v <= hi + tick * 1e-6 {
            let y = y_of(v);
            cv.hline(g.x + 1, g.x + g.w - 2, y, GRID_LINE);
            let s = axis_label(v as f32, tick as f32, 0.0, big, row.unit);
            cv.text(&f.s, g.x - 5 - f.s.width(&s), (y + 4).clamp(g.y + 9, g.y + g.h), &s, AXIS_TEXT);
            v += tick;
        }
        for (x, s) in trend_time_labels(window, g.w, |s| f.s.width(s)) {
            cv.text(&f.s, g.x + x, g.y + g.h + 13, &s, AXIS_TEXT);
        }
        cv.set_clip(Rect::new(g.x + 1, g.y + 1, g.w - 2, g.h - 2));
        let x_of = |tp: f64| g.x + g.w - 1 - ((now - tp) / window * (g.w - 1) as f64).round() as i32;
        let band = mix(BG, col, 80);
        let mut prev: Option<(i32, i32)> = None;
        for p in &t.pts {
            if !p.v.is_finite() {
                prev = None;
                continue;
            }
            let x = x_of(p.t);
            cv.vline(x, y_of(p.hi as f64), y_of(p.lo as f64), band);
            let q = (x, y_of(p.v as f64));
            if let Some(o) = prev {
                cv.line(o.0, o.1, q.0, q.1, col);
            }
            prev = Some(q);
        }
        cv.no_clip();
    }

    /// The value large, under it largest and smallest of the history; the rows share the card.
    fn draw_trend_card(&self, cv: &mut Canvas, r: Rect, row: &tools::MeasRow, t: Option<&Trend>) {
        let f = self.fonts();
        cv.round(r, 5, BAR, 255);
        // the close button may be over the top right corner of the card
        cv.text(&f.s, r.x + 8, r.y + 18, "Now", DIM);
        let now = row.fmt4(row.v);
        let font = fit_font(&[&f.xl, &f.lb, &f.mb], r.w - 12, std::iter::once(now.as_str()));
        let body = r.h - 40;
        let col = self.wave_color(row.src);
        cv.text(font, r.x + r.w - 6 - font.width(&now), r.y + 40 + body / 3 - 4, &now, col);
        let (lo, hi) = t
            .and_then(|t| t.range)
            .map_or(("----".to_string(), "----".to_string()), |(a, b)| (row.fmt4(a), row.fmt4(b)));
        for (k, (l, v)) in [("Max", hi), ("Min", lo)].iter().enumerate() {
            let y = r.y + 40 + body / 3 + (k as i32 + 1) * (body * 2 / 3) / 3 + 4;
            cv.text(&f.s, r.x + 8, y, l, DIM);
            cv.text(&f.sb, r.x + r.w - 8 - f.sb.width(v), y, v, LABEL);
        }
    }

    /// The values on one line under the title, for a chart too narrow for the card: the latest value in its colour,
    /// then the largest and smallest of the history while they fit.
    fn draw_trend_summary(&self, cv: &mut Canvas, r: Rect, row: &tools::MeasRow, t: Option<&Trend>) {
        let f = self.fonts();
        let y = r.y + 15;
        let now = row.fmt4(row.v);
        let mut x = cv.text(&f.s, r.x, y, "Now", DIM) + 6;
        x = cv.text(&f.sb, x, y, &now, self.wave_color(row.src)) + 14;
        let (lo, hi) = t.and_then(|t| t.range).map_or(("----".to_string(), "----".to_string()), |(a, b)| (row.fmt4(a), row.fmt4(b)));
        for (l, v) in [("Max", hi), ("Min", lo)] {
            if x + f.s.width(l) + 6 + f.sb.width(&v) > r.x + r.w { break; }
            x = cv.text(&f.s, x, y, l, DIM) + 6;
            x = cv.text(&f.sb, x, y, &v, LABEL) + 14;
        }
    }

    /// A tap on a chart: its next measurement.
    fn trend_tap(&mut self, x: i32, y: i32) {
        let n = self.meas_rows().len();
        let charts = self.trend_charts();
        if n == 0 {
            return;
        }
        for (c, &(k, row)) in Self::chart_rects(self.pane_rect(), charts.len()).iter().zip(&charts) {
            if c.contains(x, y) {
                self.m.trend_sel[k] = (row + 1) % n + 2;
            }
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // the pane as a whole

    /// The content of the pane.
    pub(super) fn draw_pane(&self, cv: &mut Canvas) {
        let r = self.pane_rect();
        cv.fill(r, BG);
        cv.hline(r.x, r.x + r.w - 1, r.y, LINE);
        match self.m.pane {
            tables::PANE_SPECTRUM => self.draw_spectrum(cv, r, true),
            _ => {
                cv.set_clip(r);
                match self.m.pane {
                    tables::PANE_RESULTS => self.draw_results_pane(cv, r),
                    tables::PANE_EVENTS if self.m.layout == Layout::Default => self.draw_pane_events_default(cv, r),
                    tables::PANE_EVENTS => self.draw_pane_events(cv, r),
                    tables::PANE_TREND => self.draw_trends(cv, r),
                    tables::PANE_BUS => self.draw_pane_bus(cv, r),
                    tables::PANE_FILTER => self.draw_pane_filter(cv, r),
                    _ => {}
                }
                cv.no_clip();
            }
        }
    }

    /// A tap on the pane, or on the sort button of the full view; true when it was used.
    pub(super) fn pane_tap(&mut self, x: i32, y: i32) -> bool {
        if self.m.view == AView::Spectrum && !self.xy_over() && self.azr.spec.is_some() {
            let b = self.spec_box(self.view_tile_rect().unwrap_or(self.plot.area), false);
            if b.sort.contains(x, y) {
                self.sort_toggle();
                return true;
            }
        }
        if self.pane_h() == 0 {
            return false;
        }
        let r = self.pane_rect();
        if !self.dock_on() && Self::pane_close(r).contains(x, y) {
            self.m.pane = 0;
            self.m.split_pane = 0;
            self.relayout();
            return true;
        }
        if !r.contains(x, y) {
            return false;
        }
        match self.m.pane {
            tables::PANE_SPECTRUM => {
                let b = self.spec_box(r, true);
                if b.sort.contains(x, y) {
                    self.sort_toggle();
                } else if self.spec_facts_page(&b, true, x, y) {
                } else if b.title.contains(x, y) {
                    self.toggle_menu(MenuId::Spectrum);
                }
            }
            tables::PANE_TREND => self.trend_tap(x, y),
            // Default's pane is upstream's list: a tap on it does nothing
            tables::PANE_EVENTS if self.m.layout != Layout::Default => self.events_tap(x, y),
            _ => {}
        }
        true
    }
}
