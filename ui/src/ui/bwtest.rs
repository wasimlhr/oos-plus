// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! Bandwidth test page (Analysers > Bandwidth, docs/bandwidth-test.md): the front end's step response from a fast
//! square wave (pulse generator) on one channel. The record is folded over the signal period (equivalent time, also
//! above Nyquist with a frequency hint), then `oos_dsp::bandwidth::measure` gives the 10-90 % rise time, the
//! overshoot and |H(f)| with its -3 dB point. In oos-plus `measure_gated` (the same with the fork's gates): a fold
//! without exactly one rising edge per period, or with an edge under three picture steps, gives no numbers, and the
//! page says what to change. Left: the edge, right: the magnitude response. Updated at most twice a
//! second. The record is measured on the `bandwidth` thread, through the cancellable entry point, for the page and for
//! `:BANDwidth:ITEM?` (bwtest_fold.rs); the newest record goes out when the thread is free, also when no record
//! follows (STOP, end of Single), and the page shows the last result, marked `updating` while a newer record's fold is
//! out or waits.

use super::menu_text::on_off;
use super::*;
use oos_dsp::bandwidth;

#[path = "bwtest_fold.rs"]
mod fold;
pub(in crate::ui) use fold::{Background, Key};

/// Frequency hints: 0 = Auto (the signal is below Nyquist, its tone is taken as it is).
pub(super) const HINTS: [f64; 16] =
    [0.0, 1e6, 2e6, 5e6, 10e6, 20e6, 50e6, 100e6, 150e6, 200e6, 250e6, 300e6, 400e6, 500e6, 750e6, 1e9];
/// Bins per period of the folded picture. Up to 50000: a slow pulse rate with a fast edge needs them (71 kHz: 5000 bins
/// are 2.8 ns, coarser than a 1 ns edge; unit 2026-12-09).
pub(super) const BINS: [usize; 8] = [250, 500, 1000, 2000, 5000, 10_000, 20_000, 50_000];

/// The line under the results: how the picture was made. A period fold names the signal's frequency; an
/// edge-aligned one (oos-plus, `oos_dsp::edge_fold`: a source whose period wanders) says so with its edges, their
/// mean rate and, of pulses, their width, since its rise is then the rise to the pulse's peak.
pub(super) fn fold_info(r: &bandwidth::Measurement, dt: f64, n: usize) -> String {
    let rate = si(r.frequency_hz, "Hz");
    let at = format!(
        "{}, {} points, picture step {}",
        si_short(1.0 / dt, "Sa/s"),
        fmt_count(n as f64),
        si(r.picture_step, "s")
    );
    match (r.edges, r.pulse) {
        (0, _) => format!("{rate} at {at}"),
        (e, Some(w)) => format!("{e} pulses ({}) on their edges, {rate} average, {at}", si(w, "s")),
        (e, None) => format!("{e} edges lined up, {rate} average, {at}"),
    }
}

/// oos-plus: the two lines the page shows for a fold without numbers (`bandwidth::measure_gated`): what is wrong, what
/// to change.
pub(super) fn fail_message(fail: bandwidth::Fail, c: usize) -> String {
    use bandwidth::Fail as BwFail;
    let ch = c + 1;
    match fail {
        BwFail::NoTone => format!(
            "CH{ch}: no periodic edge found
Feed a fast square wave from a pulse generator"
        ),
        BwFail::Locked(f) => format!(
            "CH{ch}: {} is locked to the sample clock
Detune the generator by a few kHz",
            si(f, "Hz")
        ),
        BwFail::Short(n, bins) => format!(
            "CH{ch}: {} points for {bins} bins per period
Lower Bins / period or use a longer record",
            fmt_count(n as f64)
        ),
        BwFail::Edges(f, n) => format!(
            "CH{ch}: folding at {} gives {n} edges per period, not one
Set Signal freq to the generator frequency",
            si(f, "Hz")
        ),
        BwFail::Sharp(rise, step) => format!(
            "CH{ch}: edge of {} is under 3 picture steps ({})
Raise Bins / period or check Signal freq",
            si(rise, "s"),
            si(step, "s")
        ),
        BwFail::NoEdge => format!(
            "CH{ch}: no clean rising edge in the fold
Check Signal freq"
        ),
    }
}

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
        self.bw_settings_changed();
        true
    }

    /// Bandwidth folds the captured raw samples, not a window read later for drawing in STOP.
    fn bw_capture<'a>(m: &Model, history: &records::History, stop: &'a acquire::Stop) -> Option<&'a Record> {
        stop.raw.as_ref().filter(|r| {
            m.run == RunState::Stop && history.pos.is_none() && r.raw.as_ref().is_some_and(|raw| !raw.frame.envelope)
        })
    }

    /// The record whose frame a fold may still be of: the retained capture, else the one shown. Takes the fields apart,
    /// so its callers can change the folds while they hold it.
    fn bw_held<'a>(
        m: &Model,
        history: &records::History,
        stop: &'a acquire::Stop,
        shown: &'a Option<Record>,
    ) -> Option<&'a Record> {
        Self::bw_capture(m, history, stop).or(shown.as_ref())
    }

    fn bw_record<'a>(&'a self, rec: &'a Record) -> &'a Record {
        Self::bw_capture(&self.m, &self.history, &self.stop).unwrap_or(rec)
    }

    /// Where the samples the test folds for channel `c` lie in the record's hardware frame (first, end): the whole frame
    /// when there is one (the longer, the finer the folding), else the window the measurements take; None for the
    /// screen record.
    fn bw_range(&self, rec: &Record, c: usize) -> Option<(usize, usize)> {
        let r = rec.raw.as_ref()?;
        if !r.frame.ch[c].is_empty() && r.frame.dt > 0.0 {
            return Some((0, r.frame.ch[c].len()));
        }
        self.meas_frame(rec, c).map(|(_, i0, i1)| (i0, i1))
    }

    /// The samples the test folds for channel `c`, borrowed from the record (`bw_range`).
    pub(super) fn bw_wave<'a>(&'a self, rec: &'a Record, c: usize) -> (&'a [f32], f64) {
        let rec = self.bw_record(rec);
        match (self.bw_range(rec, c), &rec.raw) {
            (Some((i0, i1)), Some(r)) => (&r.frame.ch[c][i0..i1], r.frame.dt),
            _ => (&rec.ch[c], rec.dt),
        }
    }

    /// The whole stopped record was just installed as the record shown (`stop_replay`): the page takes it as its newest
    /// now (`bw_update`, which sends it when the worker is free). The per-frame check alone did not fold it on the unit
    /// (2026-12-01: 9.46k points after every STOP), so the page is told where the record comes in (oos-plus).
    pub(super) fn bw_installed(&mut self) {
        if self.m.view == AView::Step && !self.analyser_tabbed_out() {
            self.analyzer_update();
        }
    }

    /// A step took a record, `hold` when pair records are held (acquire.rs): keep the last raw record, which the
    /// bandwidth query folds instead of the pairs shown (`bw_channel_record`): a deep record's raw window taken by this
    /// step, or a raw record of the live compression shown, after a pair record or of a view it compresses (more than
    /// `CHECKED_POINTS_MAX`, at most `MAX_DEPTH` points): also the first raw record of a RUN, before any pair record
    /// (review of dekajoule/oos#1090). Not every record of a view without pairs is copied (oos-plus).
    pub(super) fn bw_keep_raw(&mut self, hold: bool) {
        let was_held = std::mem::replace(&mut self.azr.bw_pairs_held, hold);
        if !hold {
            use crate::board::policy::compress::{CHECKED_POINTS_MAX, MAX_DEPTH};
            let live = |n: usize| {
                crate::board::policy::compress::enabled()
                    && self.m.run == RunState::Run
                    && n > CHECKED_POINTS_MAX as usize
                    && n <= MAX_DEPTH as usize
            };
            let raw =
                |r: &&Record| r.raw.as_ref().is_some_and(|r| !r.frame.envelope && (was_held || live(r.frame.acq.1)));
            if let Some(r) = self.last[0].as_ref().filter(raw) {
                self.azr.bw_raw = Some(r.clone());
            }
        }
    }

    /// What the page says while it has no step response to show.
    pub(super) fn bw_message(&self) -> &str {
        // a failure shown stays while the next record's fold is out: it is the last answer of these settings, and the
        // two texts in turn flashed at every record (unit 2026-12-09)
        let failure = self.azr.bw_bg.shown && !self.azr.bw_info.is_empty();
        if self.azr.bw_bg.busy() && !failure {
            "Folding the record"
        } else if self.azr.bw_info.is_empty() {
            "Waiting for a record"
        } else {
            self.azr.bw_info.as_str()
        }
    }

    pub(super) fn draw_bw(&self, cv: &mut Canvas) {
        let a = self.plot.area;
        let f = self.fonts();
        let col = CH_COLORS[self.m.bw_src.min(NCH - 1)];
        let Some(r) = &self.azr.bw else {
            let msg = self.bw_message();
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
        let title = "Step response";
        cv.text(&f.s, l, a.y + 18, title, DIM);
        // the next fold is out: what is shown is of an earlier record (as the Eye page's caption says it)
        if self.azr.bw_bg.busy() {
            cv.text(&f.s, l + f.s.width(title) + 12, a.y + 18, "updating", DIM);
        }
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
            let x3 = x_of(f3).clamp(rx, rx + rw);
            cv.vline(x3, t, b, ACCENT);
            // the reading where the curve crosses the -3 dB line: a dot and its frequency, on the side with room
            let y3 = db_y(-3.0);
            cv.circle(x3, y3, 4, ACCENT);
            let label = format!("-3 dB  {}", si(f3, "Hz"));
            let lw = f.s.width(&label) + 12;
            let lx = if x3 + 8 + lw <= rx + rw { x3 + 8 } else { (x3 - 8 - lw).max(rx) };
            let ly = (y3 - 28).max(t);
            cv.round(Rect::new(lx, ly, lw, 22), 5, BAR, 235);
            cv.text(&f.s, lx + 6, ly + 16, &label, ACCENT);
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

    /// Not offered in the start menu: its numbers are the generator's unless a fast pulse source is on the input.
    fn listed(&self) -> bool {
        false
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
        ui.bw_settle();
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
        assert_eq!(ui.m.bw_bins, 50_000);
        assert_eq!(ui.options(Item::BwSrc).len(), n_ch());
    }

    /// Break it catches (unit 2026-12-09): a 350 ps pulse source whose period wandered by 8 % gave no numbers ("83
    /// edges per period"). Lined up on its edges it gives a result, and the line under it says how it was made: so a
    /// rise to a pulse's peak is not read as a step's.
    #[test]
    fn a_wandering_pulse_train_is_measured_on_its_edges_and_says_so() {
        let dt = 0.8e-9;
        let tau = 1.0 / (2.0 * std::f64::consts::PI * 350e6);
        let rise = |t: f64| if t <= 0.0 { 0.0 } else { 1.0 - (-t / tau).exp() };
        // pulses of 20 ns, 12.9 to 15.0 us apart
        let at: Vec<f64> = (0..60).map(|i| 1e-6 + i as f64 * 13.9e-6 + (i as f64 * 1.7).sin() * 1.1e-6).collect();
        let v: Vec<f32> = (0..1_000_000)
            .map(|k| {
                let t = k as f64 * dt;
                let i = at.partition_point(|&a| a <= t);
                let y = if i == 0 { 0.0 } else { rise(t - at[i - 1]) - rise(t - at[i - 1] - 20e-9) };
                (y + (((k as f64 * 12.9898).sin() * 43758.5453).fract() - 0.5) * 0.004) as f32
            })
            .collect();
        let m = bandwidth::measure_gated(&v, dt, 0.0, 2000, || false).unwrap().expect("lined up on its edges");
        let info = fold_info(&m, dt, v.len());
        assert!((m.pulse.unwrap() - 20e-9).abs() < 1e-9, "{:?}", m.pulse);
        let pulses = format!("{} pulses ({}) on their edges, ", m.edges, si(m.pulse.unwrap(), "s"));
        assert!(info.starts_with(&pulses), "{info}");
        assert!(info.contains(&format!("average, {}, {} points", si_short(1.25e9, "Sa/s"), fmt_count(1e6))), "{info}");
        // a period fold names the frequency as before
        let square = soft_square(200_000, 37.3, 1.5);
        let m = bandwidth::measure_gated(&square, 1e-9, 0.0, 500, || false).unwrap().expect("a period fold");
        assert!(fold_info(&m, 1e-9, square.len()).starts_with(&si(m.frequency_hz, "Hz")));
    }

    /// A square wave of `period` samples with soft edges (a logistic of width `w` samples), 20 periods of it a record.
    fn soft_square(n: usize, period: f64, w: f64) -> Vec<f32> {
        let edge = |x: f64| 1.0 / (1.0 + (-x / w).exp());
        (0..n)
            .map(|k| {
                let ph = (k as f64 / period).fract();
                // up at 0, down at 0.5, the up edge also seen from the end of the previous period
                let up = edge(ph * period - 4.0 * w) + edge((ph - 1.0) * period - 4.0 * w);
                let down = edge((ph - 0.5) * period - 4.0 * w);
                (up - down).clamp(0.0, 1.0) as f32
            })
            .collect()
    }

    /// The unit, 2026-11-30: the built-in generator at 10 MHz runs from the ADC clock (125 samples a period at 1.25
    /// GSa/s), so the samples fall on 125 phases only and the fold is empty in between. The page says so, and the
    /// same record a little off the ratio gives a step response.
    #[test]
    fn a_signal_locked_to_the_sample_clock_says_so_and_a_detuned_one_folds() {
        let dt = 0.8e-9;
        let fit = |v: &[f32]| bandwidth::measure_gated(v, dt, 0.0, 2000, || false).unwrap();
        match fit(&soft_square(200_000, 125.0, 6.0)) {
            Err(bandwidth::Fail::Locked(f)) => assert!((f - 10e6).abs() < 1e3, "{f}"),
            Err(e) => panic!("another failure: {e:?}"),
            Ok(_) => panic!("a fold of 125 phases is not a picture of 2000 bins"),
        }
        let msg = fail_message(bandwidth::Fail::Locked(10e6), 0);
        assert!(msg.contains("CH1") && msg.contains("locked to the sample clock") && msg.contains("Detune"), "{msg}");
        let m = fit(&soft_square(200_000, 123.4567, 6.0)).expect("a detuned fold");
        let f = m.frequency_hz;
        assert!(m.response.rise > 0.0 && (f - 1.0 / (123.4567 * dt)).abs() < 2e3, "{} {}", f, m.response.rise);
    }

    /// A square wave of `n` points, period `period` points, edges about two points wide.
    pub(super) fn square(n: usize, period: f64) -> Vec<f32> {
        (0..n).map(|k| (4.0 * (std::f64::consts::TAU * k as f64 / period).sin()).tanh() as f32).collect()
    }

    pub(super) fn record(screen: Vec<f32>, dt: f64, frame: Option<(Vec<f32>, f64)>) -> Record {
        Record {
            t0: 0.0,
            dt,
            ch: [screen, Vec::new(), Vec::new(), Vec::new()],
            triggered: true,
            partial: false,
            la: None,
            raw: frame.map(|(v, fdt)| crate::wave::Raw {
                i1: v.len(),
                frame: std::sync::Arc::new(crate::board::Frame {
                    dt: fdt,
                    ch: [v, Vec::new(), Vec::new(), Vec::new()],
                    ..Default::default()
                }),
                i0: 0,
                t0: 0.0,
                conditioned: true,
            }),
            pairs: false,
            peak: false,
            point_sampled: false,
            input: Default::default(),
        }
    }

    /// What the page and the facts give for `rec`: (rise, overshoot, 0.35 / rise, -3 dB point, edge index) of the page,
    /// its info line, RISE, BW and OVER of CH1 and of R1. The numbers as bits.
    fn observe(ui: &mut Ui, rec: Option<Record>) -> (Option<[u64; 5]>, String, [u64; 3], [u64; 3]) {
        let facts = |ui: &Ui, id| ["RISE", "BW", "OVER"].map(|k| ui.fact_bandwidth(k, &[id]).unwrap().to_bits());
        // each input on its own, as after a setting of the page (no cadence from the last one)
        ui.bw_settings_changed();
        ui.azr.bw_info.clear();
        if let Some(rec) = &rec {
            ui.bw_update(rec);
            ui.bw_settle();
        }
        let page = ui.azr.bw.as_ref().map(|r| {
            let f3db = r.f3db.unwrap_or(f64::NAN);
            [r.rise.to_bits(), r.overshoot.to_bits(), r.bw_from_rise.to_bits(), f3db.to_bits(), r.edge_at as u64]
        });
        ui.last[0] = rec;
        (page, ui.azr.bw_info.clone(), facts(ui, WaveId::Ch(0)), facts(ui, WaveId::Ref(0)))
    }

    /// Page and facts of raw, fallback, reference, empty, short and invalid-interval inputs, each number to the bit as
    /// the code gave it when it still copied the samples.
    /// oos-plus: the messages are the fork's, with the advice on a line of its own.
    #[test]
    fn bandwidth_matches_the_copying_baseline() {
        const N: u64 = 0x7ff8_0000_0000_0000;
        type Row = (&'static str, Option<[u64; 5]>, &'static str, [u64; 3], [u64; 3]);
        const BASELINE: [Row; 11] = [
            (
                "raw",
                Some([0x3e29e97e37fccae4, 0x400625a74e1cc9a5, 0x419ba9ab5ee48889, 0x4197b71b47e220e8, 125]),
                "26.8 MHz at 1 GSa/s, 8.19k points, picture step 74.6 ps",
                [0x3e29e97e37fccae4, 0x419ba9ab5ee48889, 0x400625a74e1cc9a5],
                [0x3e44d58646a686e9, 0x418133dc808886e3, 0x4006045cee684422],
            ),
            (
                "fallback",
                Some([0x3e31293e091428cd, 0x400610a759b51ba1, 0x4194e26a92e8c072, 0x4191b64b0b4b830c, 125]),
                "19.7 MHz at 1 GSa/s, 2.00k points, picture step 101 ps",
                [0x3e31293e091428cd, 0x4194e26a92e8c072, 0x400610a759b51ba1],
                [0x3e44d58646a686e9, 0x418133dc808886e3, 0x4006045cee684422],
            ),
            (
                "empty frame",
                Some([0x3e31293e091428cd, 0x400610a759b51ba1, 0x4194e26a92e8c072, 0x4191b64b0b4b830c, 125]),
                "19.7 MHz at 1 GSa/s, 2.00k points, picture step 101 ps",
                [0x3e31293e091428cd, 0x4194e26a92e8c072, 0x400610a759b51ba1],
                [0x3e44d58646a686e9, 0x418133dc808886e3, 0x4006045cee684422],
            ),
            (
                "frame dt 0",
                None,
                "CH1: no periodic edge found
Feed a fast square wave from a pulse generator",
                [N, N, N],
                [0x3e44d58646a686e9, 0x418133dc808886e3, 0x4006045cee684422],
            ),
            (
                "short",
                None,
                "CH1: record too short (999 points)
Use a longer record",
                [N, N, N],
                [0x3e44d58646a686e9, 0x418133dc808886e3, 0x4006045cee684422],
            ),
            (
                "short frame",
                None,
                "CH1: record too short (999 points)
Use a longer record",
                [N, N, N],
                [0x3e44d58646a686e9, 0x418133dc808886e3, 0x4006045cee684422],
            ),
            (
                "dt 0",
                None,
                "CH1: no periodic edge found
Feed a fast square wave from a pulse generator",
                [N, N, N],
                [0x3e44d58646a686e9, 0x418133dc808886e3, 0x4006045cee684422],
            ),
            ("no record", None, "", [N, N, N], [0x3e44d58646a686e9, 0x418133dc808886e3, 0x4006045cee684422]),
            ("ref dt 0", None, "", [N, N, N], [N, N, N]),
            ("ref short", None, "", [N, N, N], [N, N, N]),
            (
                "hint",
                Some([0x3dd5a657dbd48020, 0x400625a74e1cc9a5, 0x41f08defec2b60c5, 0x41ec625b56eead20, 125]),
                "1.03 GHz at 1 GSa/s, 8.19k points, picture step 1.95 ps",
                [0x3dd5a657dbd48020, 0x41f08defec2b60c5, 0x400625a74e1cc9a5],
                [N, N, N],
            ),
        ];
        let mut ui = crate::ui::testkit::demo_ui();
        (ui.m.bw_src, ui.m.bw_hint, ui.m.bw_bins) = (0, 0.0, 500);
        ui.refs[0] = Some(RefWave::test(square(3000, 61.1), 2e-9, 0.0));
        let frame = square(8192, 37.3);
        let screen = square(2000, 50.7);
        let mut seen = Vec::new();
        for (name, rec) in [
            ("raw", Some(record(screen.clone(), 1e-9, Some((frame.clone(), 1e-9))))),
            ("fallback", Some(record(screen.clone(), 1e-9, None))),
            ("empty frame", Some(record(screen.clone(), 1e-9, Some((Vec::new(), 1e-9))))),
            ("frame dt 0", Some(record(screen.clone(), 1e-9, Some((frame.clone(), 0.0))))),
            ("short", Some(record(square(999, 50.7), 1e-9, None))),
            ("short frame", Some(record(screen.clone(), 1e-9, Some((square(999, 37.3), 1e-9))))),
            ("dt 0", Some(record(screen.clone(), 0.0, None))),
            ("no record", None),
        ] {
            seen.push((name, observe(&mut ui, rec)));
        }
        ui.refs[0] = Some(RefWave::test(square(3000, 61.1), 0.0, 0.0));
        seen.push(("ref dt 0", observe(&mut ui, None)));
        ui.refs[0] = Some(RefWave::test(square(999, 61.1), 2e-9, 0.0));
        seen.push(("ref short", observe(&mut ui, None)));
        ui.refs[0] = None;
        ui.m.bw_hint = 1.02e9;
        seen.push(("hint", observe(&mut ui, Some(record(screen, 1e-9, Some((frame, 1e-9)))))));
        assert_eq!(seen.len(), BASELINE.len());
        for ((name, (page, info, ch, re)), want) in seen.iter().zip(BASELINE) {
            assert_eq!((*name, *page, info.as_str(), *ch, *re), want, "{name}");
        }
        assert_eq!(ui.fact_bandwidth("BAND", &[]), Err(()));
        assert_eq!(ui.fact_bandwidth("RISE", &[WaveId::Ch(0), WaveId::Ch(1)]), Err(()));
    }

    /// Both consumers fold the samples where the record and the ref slot keep them.
    #[test]
    fn bandwidth_borrows_the_retained_samples() {
        use std::ptr::eq;

        let mut ui = crate::ui::testkit::demo_ui();
        ui.refs[0] = Some(RefWave::test(square(3000, 61.1), 2e-9, 0.0));
        let (v, _) = ui.bw_samples(WaveId::Ref(0)).unwrap();
        assert!(eq(v, ui.refs[0].as_ref().unwrap().v.as_slice()));

        let raw = record(square(2000, 50.7), 1e-9, Some((square(8192, 37.3), 1e-9)));
        let (v, dt) = ui.bw_wave(&raw, 0);
        assert!(eq(v, raw.raw.as_ref().unwrap().frame.ch[0].as_slice()) && dt == 1e-9);
        let screen = record(square(2000, 50.7), 1e-9, None);
        assert!(eq(ui.bw_wave(&screen, 0).0, screen.ch[0].as_slice()));

        ui.last[0] = Some(raw);
        let (v, _) = ui.bw_samples(WaveId::Ch(0)).unwrap();
        let rec = ui.last[0].as_ref().unwrap();
        assert!(eq(v, rec.raw.as_ref().unwrap().frame.ch[0].as_slice()));
        ui.last[0] = None;
        assert!(ui.bw_samples(WaveId::Ch(0)).is_none());
        assert!(ui.bw_samples(WaveId::Ref(1)).is_none());
    }
}
