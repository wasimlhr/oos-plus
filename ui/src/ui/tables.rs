// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! Tables over the plot and in the second pane: decoder events, search events, measurements. A tap on an event moves the
//! view to it while the scope stands.

use super::*;

/// What the table window shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum TableKind {
    /// the decoder events: Default's Event table, upstream's window over the plot (Minimal and Studio list them in the
    /// Events pane)
    Decode,
    Search,
    /// hardware segments: trigger time since the first trigger, step from the previous one
    Segments,
}

/// The table window over the plot (ADR 0062): what it shows (None: no window) and the first row shown.
#[derive(Default)]
pub(super) struct Window {
    pub kind: Option<TableKind>,
    pub top: usize,
    /// the event of the search list that was tapped (or stepped to): its row and its mark on the plot are raised
    pub picked: Option<usize>,
}

#[cfg(test)]
mod reference_search_navigation_tests {
    use super::*;

    #[test]
    fn stopped_reference_table_jumps_to_an_event_outside_the_current_main_window() {
        let mut ui = crate::ui::testkit::demo_ui();
        ui.set_offline(true);
        ui.refs[0] = Some(RefWave {
            label: "Long reference".into(),
            vpd: 0.5,
            ..RefWave::test((0..1600).map(|i| if i % 16 < 8 { -1.0 } else { 1.0 }).collect::<Vec<_>>(), 2e-9, -7e-6)
        });
        ui.m.set_trigger_wave(WaveId::Ref(0), false);
        ui.m.trig_level = 0.0;
        ui.m.slope = Slope::Rise;
        ui.m.tscale = tscales().iter().position(|&time| time >= 1e-9).unwrap();
        ui.m.delay = 0.0;
        ui.set_zoom(true);
        ui.replay.captures = 9;
        ui.results.rows = vec![MStat { n: 7, sum: 14.0, ..MStat::default() }];
        ui.adjust(Item::SearchOn, 1);
        ui.activate(Item::SearchTable);
        assert_eq!(ui.table.kind, Some(TableKind::Search));
        let events = ui.search_events();
        assert_eq!(events.len(), 100);
        let (rect, _) = ui.table_rect(events.len());
        ui.tap(rect.x + 16, rect.y + HEAD_H + 8);
        assert!(
            (ui.m.zdelay as f64 - events[0]).abs() < 1e-12,
            "detail must reach the stored event, not clamp back into the previous ADC window"
        );
        assert!((ui.m.delay as f64 - events[0]).abs() < 1e-12, "overview follows an event outside its former range");
        assert_eq!(ui.m.run, RunState::Stop);
        assert_eq!(ui.replay.captures, 9);
        assert_eq!((ui.results.rows[0].n, ui.results.rows[0].sum), (7, 14.0));
        assert!(ui.last[0].is_none());
        let rows = ui.table_rows(TableKind::Search);
        assert!(rows[0].who.starts_with("R1 #"));
    }

    /// A row of the search list says more than the type: how long after the event before it, and the rate of that
    /// spacing. The first event has no event before it. The Default table is upstream's and says the type alone.
    #[test]
    fn a_search_event_says_how_long_after_the_one_before() {
        assert_eq!(Ui::search_since(&[0.0, 2e-6], 0), None);
        assert_eq!(Ui::search_since(&[0.0, 2e-6], 1), Some(format!("after {}, {}", si(2e-6, "s"), si(5e5, "Hz"))));
        assert_eq!(Ui::search_since(&[1e-6, 1e-6], 1), None, "two events at one time have no rate");
        for layout in [Layout::Minimal, Layout::Default] {
            let mut ui = crate::ui::testkit::demo_ui();
            ui.m.layout = layout;
            ui.set_offline(true);
            ui.refs[0] = Some(RefWave::test((0..1600).map(|i| if i % 16 < 8 { -1.0 } else { 1.0 }).collect::<Vec<_>>(), 2e-9, -7e-6));
            ui.m.set_trigger_wave(WaveId::Ref(0), false);
            ui.m.trig_level = 0.0;
            ui.m.slope = Slope::Rise;
            ui.adjust(Item::SearchOn, 1);
            ui.activate(Item::SearchTable);
            assert!(ui.search_events().len() > 1, "{layout:?}: the reference has edges");
            let mut cv = Canvas::new(ui.scr.w, ui.scr.h);
            cv.au_start();
            ui.render(&mut cv);
            let texts = cv.au.take().unwrap();
            let said = texts.into_iter().any(|e| matches!(e, crate::gfx::Au::Text { s, .. } if s.starts_with("after ")));
            assert_eq!(said, layout != Layout::Default, "{layout:?}");
            // the names of the columns, the number of the event, and the row that was tapped
            let (rect, _) = ui.table_rect(ui.search_events().len());
            assert_eq!(ui.search_list_own(), layout != Layout::Default);
            let mut cv = Canvas::new(ui.scr.w, ui.scr.h);
            cv.au_start();
            ui.render(&mut cv);
            let texts: Vec<String> = cv.au.take().unwrap().into_iter().filter_map(|e| match e { crate::gfx::Au::Text { s, .. } => Some(s), _ => None }).collect();
            let has = |t: &str| texts.iter().any(|s| s == t);
            assert_eq!(has("Time") && has("#") && has("2"), layout != Layout::Default, "{layout:?}: {texts:?}");
            ui.m.run = RunState::Stop;
            ui.tap(rect.x + 16, rect.y + ui.head_h(rect) + ROW_H + 8);
            assert_eq!(ui.table.picked, Some(1), "{layout:?}: the second row was tapped");
            assert_eq!(ui.search_picked(&ui.search_events()), ui.search_events().get(1).copied());
        }
    }
}

/// The panes Split puts under the plot, by their place in `model::PANES`.
pub(super) use crate::model::{PANE_RESULTS, PANE_SPECTRUM};
pub(super) const PANE_EVENTS: usize = 3;
pub(super) const PANE_TREND: usize = 4;
/// what a protocol module makes of its packets (`busview.rs`)
pub(super) const PANE_BUS: usize = 5;
/// the response of the designed filter of the selected math channel (`filterplot.rs`)
pub(super) const PANE_FILTER: usize = 6;

pub(super) const ROW_H: i32 = 26;
/// The line with the names of the columns of the search list.
const COLS_H: i32 = 18;
const HEAD_H: i32 = 40;
/// Below this width a docked table puts its controls under the title.
#[cfg_attr(not(test), allow(dead_code))] // only the tests use it
const TABLE_NARROW_W: i32 = 340;

/// One line of an event table.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct EventRow {
    pub t: f64,
    pub who: String,
    pub text: String,
    pub ok: bool,
    /// the error in words, the text of the Error column of the Events pane (empty for a row without one)
    pub why: String,
}

/// The digits the times of `rows` are written with: three, and more where rows next to each other would read the
/// same (edges 12.5 ns apart, 400 us before the trigger, were all "-400 us").
pub(super) fn table_time_digits(rows: &[EventRow]) -> usize {
    let far = rows.iter().map(|e| e.t.abs()).fold(0.0, f64::max);
    let gap = rows.windows(2).map(|w| (w[1].t - w[0].t).abs()).filter(|g| *g > 0.0).fold(f64::INFINITY, f64::min);
    if !gap.is_finite() || far <= 0.0 {
        return 3;
    }
    ((far / gap).log10().ceil() as i64 + 2).clamp(3, 9) as usize
}

impl Ui {
    /// Everything the decoders found in the record, in time order.
    pub(super) fn decode_events(&self) -> Vec<EventRow> {
        let mut v = Vec::new();
        for k in 0..DECODERS {
            if !self.m.dec_is_on(k) {
                continue;
            }
            let m = self.m.dec_view(k);
            let Ok(p) = self.decode_packets_of(&m) else { continue };
            // a module may give a row per command
            if let Some(rows) = m.dec_proto.module().and_then(|x| x.events(&p, &m.dec_opts())) {
                v.extend(rows.into_iter().map(|(t, text, ok)| EventRow {
                    t,
                    who: format!("D{} {}", k + 1, m.dec_proto.name()),
                    text,
                    ok,
                    why: String::new(),
                }));
                continue;
            }
            // the Error column of the Events pane is the one source of a row's error: what the module says of the
            // field, else of the message it is in (`MsgRow::error_text`); a row with one is not ok
            let module = m.dec_proto.module();
            let mut message = vec![""; p.len()];
            if let Some(module) = module {
                for g in super::decband::messages(&m, &p) {
                    let why = module.message_error(&p[g.clone()]);
                    message[g].fill(why);
                }
            }
            for (i, x) in p.iter().enumerate() {
                let text = packet_tag(&m, x).map_or_else(|| packet_text(&m, x), |t| t.to_string());
                let source = if m.dec_on_la() { String::new() } else { format!(" {}", decode_source_name(m.dec_src)) };
                let why = module.and_then(|module| module.field_error(x)).unwrap_or(message[i]);
                v.push(EventRow {
                    t: x.t0,
                    who: format!("D{} {}{}", k + 1, m.dec_proto.name(), source),
                    text,
                    ok: x.ok && why.is_empty(),
                    why: why.to_string(),
                });
            }
        }
        v.sort_by(|a, b| a.t.total_cmp(&b.t));
        v
    }

    fn search_rows(&self) -> Vec<EventRow> {
        self.search_events().iter().copied().enumerate().map(|(i, t)| self.search_row(i, t)).collect()
    }

    fn search_row(&self, index: usize, t: f64) -> EventRow {
        let (source, what) = self.search_names();
        let what = match self.studio.search() {
            Some(spec) if self.m.layout == Layout::Studio && spec.kind == TrigType::Bus => self.bus_search_what(spec),
            _ => what.to_string(),
        };
        EventRow { t, who: format!("{} #{}", source, index + 1), text: what, ok: true, why: String::new() }
    }

    /// The count in the title of the search table. Studio's own search says how much of the record it looked at
    /// when that is a part ("24000 in 300 us of 800 us") and that it ended at its limit ("100000+").
    fn search_total_text(&self, total: usize) -> String {
        if self.m.layout != Layout::Studio || self.studio.search().is_none() {
            return total.to_string();
        }
        let more = if total >= super::addrail::SEARCH_MAX { "+" } else { "" };
        match self.studio_search_part() {
            Some((searched, record)) => {
                format!("{total}{more} in {} of {}", si_short(searched, "s"), si_short(record, "s"))
            }
            None => format!("{total}{more}"),
        }
    }

    /// What the events of the table are of: the source and the condition. A search of Studio has its own
    /// source and type; the table named the trigger's for it.
    /// What an event of Studio's search is, where the type alone says little: an edge by its direction and its level
    /// ("Rising edge at 98.8 mV"). The other types, and the search of the other layouts, have their name.
    fn search_what(&self) -> String {
        let (_, name) = self.search_names();
        match self.studio.search() {
            Some(spec) if self.m.layout == Layout::Studio && spec.kind == TrigType::Edge => {
                let way = ["Rising edge", "Falling edge", "Edge"][spec.slope.min(2) as usize];
                format!("{} at {}", way, si(spec.level as f64, "V"))
            }
            _ => name.to_string(),
        }
    }

    /// What the list says of event `index` beside its name: how long after the event before it, and the rate that
    /// spacing is ("after 1.99 us, 503 kHz"). The first event has none. Every row said the type alone, the same word
    /// down the list.
    fn search_since(events: &[f64], index: usize) -> Option<String> {
        let dt = events.get(index)? - events.get(index.checked_sub(1)?)?;
        (dt > 0.0).then(|| format!("after {}, {}", si(dt, "s"), si(1.0 / dt, "Hz")))
    }

    /// What an event of a bus search is: the match, with its value where it has one ("ID/Addr 0x123").
    pub(super) fn bus_search_what(&self, spec: super::addrail::SearchSpec) -> String {
        let name = bus_what_name(spec.bus);
        if matches!(spec.bus, BusWhat::Id | BusWhat::Data) { format!("{name} 0x{:X}", spec.val) } else { name.to_string() }
    }

    fn search_names(&self) -> (String, &'static str) {
        match self.studio.search() {
            // (a bus search is of the active decoder, which has its own name in the list of decoders)
            Some(spec) if self.m.layout == Layout::Studio && spec.kind == TrigType::Bus => (self.dec_tag(self.m.dec_sel), spec.kind.name()),
            Some(spec) if self.m.layout == Layout::Studio => (self.wave_name(spec.src), spec.kind.name()),
            _ => (self.trigger_source_label(), self.m.trig_type.name()),
        }
    }

    /// Whether the decoder events are on the screen: the Events pane. They also had a table over the plot, with three
    /// columns, no titles and no views; what opened that table opens the pane.
    pub(crate) fn events_pane_on(&self) -> bool {
        self.m.pane == PANE_EVENTS
    }

    /// Shows the Events pane, or takes the second pane away while it is the one that lists the events.
    pub(crate) fn set_events_pane(&mut self, on: bool) {
        if on {
            self.select_option(Item::PaneSel, PANES[PANE_EVENTS]);
        } else if self.events_pane_on() {
            self.select_option(Item::PaneSel, PANES[0]);
        }
    }

    /// Whether the decoder events are listed (Decode > Event table, `:BUS<n>:EVENt`): in Default upstream's Event
    /// table over the plot, in Minimal and Studio the Events pane.
    pub(crate) fn decode_table_on(&self) -> bool {
        if self.m.layout == Layout::Default {
            self.table.kind == Some(TableKind::Decode)
        } else {
            self.events_pane_on()
        }
    }

    /// Opens or closes the list of decoder events. In Default it is upstream's Event table: a search table stays up
    /// until this opens the decoder one.
    pub(crate) fn set_decode_table(&mut self, on: bool) {
        if self.m.layout != Layout::Default {
            return self.set_events_pane(on);
        }
        if on {
            self.table.kind = Some(TableKind::Decode);
            self.table.top = 0;
        } else if self.table.kind == Some(TableKind::Decode) {
            self.table.kind = None;
        }
    }

    /// Decode > Event table: opens the list of decoder events, or closes it.
    pub(super) fn decode_table_toggle(&mut self) {
        if self.m.layout == Layout::Default {
            return self.table_toggle(TableKind::Decode);
        }
        let on = self.events_pane_on();
        self.set_events_pane(!on);
        self.close_menu();
    }

    /// One row per segment (hardware: read back; software: recorded): time since the first trigger (NaN without a stamp), number, step.
    fn segment_rows(&self) -> Vec<EventRow> {
        let t = &self.seg.times;
        (0..t.len())
            .map(|k| {
                let d = match (t[k], k.checked_sub(1).and_then(|j| t[j])) {
                    (Some(a), Some(b)) => format!("\u{394}t {}", si(a - b, "s")),
                    (Some(_), None) => String::new(),
                    (None, _) => "no stamp".into(),
                };
                EventRow { t: t[k].unwrap_or(f64::NAN), who: format!("{}", k + 1), text: d, ok: t[k].is_some(), why: String::new() }
            })
            .collect()
    }

    /// The decoder events as text, one per line: index (from 1), time, decoder, content (SCPI).
    pub fn events_text(&self) -> String {
        self.decode_events()
            .iter()
            .enumerate()
            .map(|(i, r)| {
                // an error row says why, as the Error column of the Events pane does
                let why = if r.why.is_empty() { String::new() } else { format!(",{}", r.why) };
                format!("{},{:e},{},{},{}{}", i + 1, r.t, r.who, r.text, if r.ok { "ok" } else { "error" }, why)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(super) fn table_rows(&self, k: TableKind) -> Vec<EventRow> {
        match k {
            TableKind::Decode => self.decode_events(),
            TableKind::Search => self.search_rows(),
            TableKind::Segments => self.segment_rows(),
        }
    }

    /// The table window over the plot: rectangle and the rows that fit.
    fn table_rect(&self, n: usize) -> (Rect, usize) {
        if self.dock_on() {
            let r = self.dock_content(super::dock::VKind::Table).unwrap_or(Rect::new(0, 0, 1, 1));
            return (r, ((r.h - self.head_h(r) - 4) / ROW_H).max(1) as usize);
        }
        let a = self.over_area();
        let fit = ((a.h - 16 - HEAD_H) / ROW_H).max(1) as usize;
        let rows = n.clamp(1, fit);
        (Rect::new(a.x + 30, a.y + 8, 420, HEAD_H + rows as i32 * ROW_H + 4), rows)
    }

    pub(super) fn table_toggle(&mut self, k: TableKind) {
        self.table.kind = if self.table.kind == Some(k) { None } else { Some(k) };
        self.table.top = 0;
        self.close_menu();
    }

    /// The close button of the table head. Docked, the title strip of the view closes it: no button of its own.
    pub(super) fn table_close(&self, r: Rect) -> Rect {
        if self.dock_on() { return Rect::new(r.x, r.y, 0, 0); }
        Rect::new(r.x + r.w - 46, r.y + 2, 42, HEAD_H - 4)
    }

    /// The number of rows of the open table.
    fn table_total(&self, k: TableKind) -> usize {
        if k == TableKind::Search {
            self.search_events().len()
        } else {
            self.table_rows(k).len()
        }
    }

    /// The scroll bar of the open table and its rows.
    pub(super) fn table_bar(&self) -> Option<(scroll::Bar, Rect)> {
        let k = self.table.kind?;
        let total = self.table_total(k);
        let (r, fit) = self.table_rect(total);
        let rows = Rect::new(r.x, r.y + self.head_h(r), r.w, fit as i32 * ROW_H);
        let track = Rect::new(r.x + r.w - scroll::BAR_W - 2, rows.y, scroll::BAR_W, rows.h);
        Some((scroll::Bar { track, total: total as i32, shown: fit as i32, pos: self.table.top as i32 }, rows))
    }

    /// A docked table too narrow for the title and the controls on one row.
    #[cfg_attr(not(test), allow(dead_code))] // only the tests use it
    pub(super) fn table_narrow(&self, r: Rect) -> bool { self.dock_on() && r.w < TABLE_NARROW_W }

    /// Height of the head of the table: the title. The rows scroll by the scroll bar, so a narrow view needs no row of
    /// Up / Dn controls under it.
    pub(super) fn head_h(&self, _r: Rect) -> i32 {
        (if self.dock_on() { 6 } else { HEAD_H }) + if self.search_list_own() { COLS_H } else { 0 }
    }

    /// The search list as Minimal and Studio draw it: with the names of its columns, the number of each event, what
    /// the event is and how long after the one before. The Default table is upstream's.
    pub(super) fn search_list_own(&self) -> bool {
        self.table.kind == Some(TableKind::Search) && self.m.layout != Layout::Default
    }

    /// The event of the search list that is raised, where it is one of `events`.
    pub(super) fn search_picked(&self, events: &[f64]) -> Option<f64> {
        self.table.picked.filter(|_| self.table.kind == Some(TableKind::Search)).and_then(|i| events.get(i).copied())
    }

    /// The title of the open table with its count. Docked it is the title of the view, so it costs no row of its own.
    pub(super) fn table_title(&self) -> String {
        let Some(k) = self.table.kind else { return String::new() };
        let total = self.table_total(k);
        match k {
            TableKind::Decode if self.decode_busy() => "Decoder events - Computing".into(),
            TableKind::Decode => format!("Decoder events \u{b7} {}", total),
            TableKind::Search => if self.m.trig_ref.is_some() && self.reference_search_busy() { "Search \u{b7} computing\u{2026}".into() }
                else {
                    // the list of a search of Studio has the name the top bar and the sheet give it, then its source:
                    // "Search CH2" under a sheet called "Search 1" read as another search (owner, 2026-11-20)
                    let which = if self.studio_search_marks().is_some() { format!("{} \u{b7} ", self.studio.search_sel + 1) } else { String::new() };
                    format!("Search {which}{} \u{b7} {}", self.search_names().0, self.search_total_text(total))
                },
            TableKind::Segments => format!("Segments \u{b7} {}", total),
        }
    }

    /// Where the columns of the table start, from its left edge: the time, who, the text. They fit what the rows on
    /// the screen hold, until a divider is dragged; then they stay where they were put, inside a table of width `w`.
    pub(super) fn table_col_x(&self, rows: &[EventRow], w: i32) -> [i32; 3] {
        let f = self.fonts();
        if let Some([b, c]) = self.table_cols {
            let b = b.clamp(40, (w - 80).max(40));
            return [12, b, c.clamp(b + 30, (w - 30).max(b + 30))];
        }
        let digits = table_time_digits(rows);
        let time = rows.iter().map(|e| f.s.width(&si_digits(e.t, "s", digits))).max().unwrap_or(60);
        let who = rows.iter().map(|e| f.s.width(&e.who)).max().unwrap_or(60);
        let b = 12 + time + 18;
        [12, b, (b + who + 18).min((w - 60).max(b + 30))]
    }

    /// The rows of the table that are on the screen, and its rectangle.
    pub(super) fn table_shown(&self) -> Option<(Rect, Vec<EventRow>)> {
        let k = self.table.kind?;
        let total = self.table_total(k);
        let (r, fit) = self.table_rect(total);
        let top = self.table.top.min(total.saturating_sub(fit));
        let rows = if k == TableKind::Search {
            let own = self.search_list_own();
            let row = |(i, t): (usize, f64)| {
                let mut row = self.search_row(i, t);
                // (the list of Minimal and Studio has the number alone in that column)
                if own { row.who = format!("{}", i + 1); }
                row
            };
            self.search_events().iter().copied().enumerate().skip(top).take(fit).map(row).collect()
        } else {
            self.table_rows(k).into_iter().skip(top).take(fit).collect()
        };
        Some((r, rows))
    }

    /// A finger on a divider between two columns (within 12 pixels of it, on the rows): which one.
    pub(super) fn table_col_grip(&self, x: i32, y: i32) -> Option<usize> {
        let (r, rows) = self.table_shown()?;
        if !r.contains(x, y) || y < r.y + self.head_h(r) || x >= r.right() - scroll::BAR_W - 6 { return None; }
        let cols = self.table_col_x(&rows, r.w);
        (1..3).find(|&k| (x - (r.x + cols[k] - 8)).abs() <= 12)
    }

    /// The divider `k` (1: before who, 2: before the text) follows the finger.
    pub(super) fn table_col_set(&mut self, k: usize, x: i32) {
        let Some((r, rows)) = self.table_shown() else { return };
        let now = self.table_col_x(&rows, r.w);
        let mut cols = [now[1], now[2]];
        let at = x - r.x + 8;
        if k == 1 {
            let moved = at.clamp(40, (r.w - 80).max(40));
            // the text column keeps its distance, so the middle column is moved, not squeezed
            cols[1] += moved - cols[0];
            cols[0] = moved;
        } else {
            cols[1] = at.clamp(cols[0] + 30, (r.w - 30).max(cols[0] + 30));
        }
        self.table_cols = Some(cols);
    }

    pub(super) fn draw_table(&self, cv: &mut Canvas) {
        let Some(k) = self.table.kind else { return };
        let f = self.fonts();
        let (total, mut rows) = if k == TableKind::Search {
            (self.search_events().len(), Vec::new())
        } else {
            let rows = self.table_rows(k);
            (rows.len(), rows)
        };
        let (r, fit) = self.table_rect(total);
        let top = self.table.top.min(total.saturating_sub(fit));
        if k == TableKind::Search {
            rows = self
                .search_events()
                .iter()
                .copied()
                .enumerate()
                .skip(top)
                .take(fit)
                .map(|(i, t)| self.search_row(i, t))
                .collect();
        } else {
            rows = rows.into_iter().skip(top).take(fit).collect();
        }
        cv.round(r, 6, CARD_BORDER, 255);
        cv.round(r.inset(1), 5, BAR, 240);
        // docked, the title and its count are in the title strip of the view
        if !self.dock_on() {
            cv.text(&f.sb, r.x + 12, r.y + 25, &self.table_title(), TEXT);
        }
        let close = self.table_close(r);
        if close.w > 0 {
            btn(cv, close, BTN, BTN_BORDER);
            cv.text_in(&f.mb, close, 1, "\u{d7}", TEXT);
        }
        scroll::Bar { track: Rect::new(r.x + r.w - scroll::BAR_W - 2, r.y + self.head_h(r), scroll::BAR_W, fit as i32 * ROW_H), total: total as i32, shown: fit as i32, pos: top as i32 }.draw(cv);
        if rows.is_empty() {
            let empty = if k == TableKind::Search && self.m.trig_ref.is_some() && !self.reference_search_supported() {
                "This condition needs physical hardware channels"
            } else if k == TableKind::Decode && self.decode_busy() { "Decoding the full reference record..." }
            else if k == TableKind::Search && self.reference_search_busy() { "Searching the full reference record…" }
            else { "nothing found in this record" };
            cv.text(&f.s, r.x + 12, r.y + self.head_h(r) + 18, empty, DIM);
        }
        let cols = self.table_col_x(&rows, r.w);
        let digits = table_time_digits(&rows);
        let end = r.right() - scroll::BAR_W - 8;
        // Minimal and Studio say more of a search event than its type (the Default table is upstream's): its
        // number in the column of its own (the source is in the title), and the names of the columns over them
        let search = self.search_list_own().then(|| (self.search_what(), self.search_events()));
        if let Some((what, _)) = &search {
            for (i, e) in rows.iter_mut().enumerate() {
                (e.who, e.text) = (format!("{}", top + i + 1), what.clone());
            }
        }
        let cols = if search.is_some() { self.table_col_x(&rows, r.w) } else { cols };
        if search.is_some() && !rows.is_empty() {
            for (k, name) in ["Time", "#", "Event, and how long after the one before"].into_iter().enumerate() {
                let right = if k < 2 { r.x + cols[k + 1] - 10 } else { end };
                cv.set_clip(Rect::new(r.x + cols[k], r.y, (right - r.x - cols[k]).max(1), self.head_h(r)));
                cv.text(&f.s, r.x + cols[k], r.y + self.head_h(r) - 5, name, DIM);
                cv.no_clip();
            }
        }
        for (i, e) in rows.iter().enumerate() {
            let y = r.y + self.head_h(r) + i as i32 * ROW_H;
            cv.hline(r.x + 8, r.x + r.w - 9, y, LINE);
            // the event that was tapped: its row is raised, as its mark on the plot is
            if search.is_some() && self.table.picked == Some(top + i) {
                cv.round(Rect::new(r.x + 4, y + 1, r.w - scroll::BAR_W - 10, ROW_H - 2), 4, mix(BAR, ACCENT, 60), 255);
            }
            // each column is cut at the next one: a column made narrow hides the end of its text, not its neighbour
            for (k, (font, text, color)) in [(&f.s, si_digits(e.t, "s", digits), LABEL), (&f.s, e.who.clone(), DIM), (&f.sb, e.text.clone(), if e.ok { TEXT } else { RED })].into_iter().enumerate() {
                let right = if k < 2 { r.x + cols[k + 1] - 10 } else { end };
                cv.set_clip(Rect::new(r.x + cols[k], y, (right - r.x - cols[k]).max(1), ROW_H));
                cv.text(font, r.x + cols[k], y + 18, &text, color);
                // after the name of a search event: how long after the one before it
                if let (2, Some((_, events))) = (k, &search) {
                    if let Some(since) = Self::search_since(events, top + i) {
                        cv.text(&f.s, r.x + cols[k] + font.width(&text) + 16, y + 18, &since, LABEL);
                    }
                }
                cv.no_clip();
            }
        }
        // the dividers: where a column can be taken and moved
        if !rows.is_empty() {
            let (y0, y1) = (r.y + self.head_h(r) + 2, r.y + self.head_h(r) + rows.len() as i32 * ROW_H - 2);
            for k in 1..3 { cv.vline(r.x + cols[k] - 8, y0, y1, LINE); }
        }
    }

    /// A tap while the table is open; true when it was on the table.
    pub(super) fn table_tap(&mut self, x: i32, y: i32) -> bool {
        let Some(k) = self.table.kind else { return false };
        let events = (k == TableKind::Search).then(|| self.search_events());
        let rows = if events.is_none() { self.table_rows(k) } else { Vec::new() };
        let total = events.as_ref().map_or(rows.len(), |events| events.len());
        let (r, fit) = self.table_rect(total);
        if !r.contains(x, y) {
            return false;
        }
        let last = total.saturating_sub(fit);
        self.table.top = self.table.top.min(last);
        let on_bar = total > fit && x >= r.x + r.w - scroll::BAR_W - 2;
        if self.table_close(r).contains(x, y) {
            self.table.kind = None;
        } else if on_bar {
            // the scroll bar (moved by the finger, see ui/scroll.rs)
        } else if y >= r.y + self.head_h(r) {
            let i = self.table.top + ((y - r.y - self.head_h(r)) / ROW_H) as usize;
            if k == TableKind::Segments && i < rows.len() {
                if self.seg_hw_on() {
                    self.seg_show(i);
                } else {
                    // software segments are the history, one record per row
                    self.history_show(i + 1);
                }
            } else if let Some(t) =
                events.as_ref().and_then(|events| events.get(i).copied()).or_else(|| rows.get(i).map(|event| event.t))
            {
                if events.is_some() {
                    // the event is the one the list and the plot raise, and the one Previous and Next go on from
                    self.table.picked = Some(i);
                    if self.m.layout == Layout::Studio && self.studio.search().is_some() {
                        self.studio.search_at[self.studio.search_sel] = i;
                    }
                }
                self.go_to_time(t);
            }
        }
        true
    }

    /// The view centred on a time of the record.
    pub(crate) fn go_to_time(&mut self, t: f64) {
        // Studio stops the scope and jumps; the others ask for it
        let mut stopped = false;
        if self.m.run == RunState::Run {
            if self.m.layout != Layout::Studio { return self.toast("Stop the scope to go to an event"); }
            self.key(key::RUNSTOP);
            stopped = true;
        }
        if self.m.zoom {
            // an event the zoom window cannot reach in the main view takes the main view along (it did so for a
            // reference only: the window stopped at the edge of the overview, short of the event)
            let half_main = self.m.time_per_div() * HDIV * 0.5;
            let half_zoom = tscales()[self.m.zscale] * HDIV * 0.5;
            if (t as f32 - self.m.delay).abs() + half_zoom > half_main {
                self.m.delay = t as f32;
                if let Some(saved) = self.zoom_view.saved.as_mut() {
                    saved.2 = t as f32;
                }
            }
            self.m.zdelay = t as f32;
            self.clamp_zoom();
        } else {
            self.m.delay = t as f32;
        }
        if self.m.trig_ref.is_some() { self.refresh_stopped_reference(); }
        else { self.settings_changed(); }
        self.toast(&if stopped { "Stopped to jump".to_string() } else { format!("At {}", si(t, "s")) });
    }

    /// The rows of the Events pane (messages, fields or lines, as it lists them) as CSV into the storage directory.
    /// Default exports upstream's Event table: a row per field.
    pub(super) fn decode_export(&mut self) {
        if self.m.layout == Layout::Default {
            return self.events_export(TableKind::Decode);
        }
        match self.table_data("EVENTS") {
            Ok(t) if !t.rows.is_empty() => {
                let p = self.new_file(&self.save_dir(), "events", "csv");
                let r = crate::store::write(&p, t.csv().as_bytes());
                self.toast_saved(&p, r);
            }
            Ok(_) => self.toast("No events in this record"),
            Err(e) => self.toast(e),
        }
    }

    /// The events of a table as CSV into the storage directory.
    pub(super) fn events_export(&mut self, k: TableKind) {
        let rows = self.table_rows(k);
        self.export_rows(rows);
    }

    fn export_rows(&mut self, rows: Vec<EventRow>) {
        if rows.is_empty() {
            return self.toast("No events in this record");
        }
        let mut t = String::from("Index,Time (s),Source,Event,Ok\n");
        for (i, e) in rows.iter().enumerate() {
            t.push_str(&format!(
                "{},{:.9e},{},{},{}\n",
                i + 1,
                e.t,
                e.who,
                e.text.replace(',', ";"),
                if e.ok { 1 } else { 0 }
            ));
        }
        let p = self.new_file(&self.save_dir(), "events", "csv");
        let r = crate::store::write(&p, t.as_bytes());
        self.toast_saved(&p, r);
    }

    /// The Results pane shows measurements and cursors, so the strip under the plot need not. With LA lanes, which share
    /// that room and may leave none for the pane, the strip stays.
    pub(super) fn results_pane_on(&self) -> bool {
        self.m.pane == PANE_RESULTS && self.m.view == AView::Scope && !self.xy_over() && !self.m.la_on()
    }

    /// Height the second pane takes from the plot: what its content needs, the plot gets the rest.
    pub(super) fn pane_h(&self) -> i32 {
        if self.dock_on() { return self.dock_content(super::dock::VKind::Pane).map_or(0, |r| r.h + 4); }
        if self.m.pane == 0 || self.m.view != AView::Scope || self.xy {
            return 0;
        }
        // the plot keeps its height; with many LA lanes there may be no room left
        let room = self.plot_base() - self.la_strip_h() - 160;
        let h = (self.frame().body.h * 2 / 5).min(room);
        if h < 100 {
            0
        } else {
            h.min(self.pane_want() + 4)
        }
    }

    /// The second pane: under the plot and the lanes.
    pub(super) fn pane_rect(&self) -> Rect {
        if self.dock_on() { return self.dock_content(super::dock::VKind::Pane).unwrap_or(Rect::new(0, 0, 1, 1)); }
        let g = self.plot.grid;
        Rect::new(g.x, g.y + g.h + 2 + self.eye_below() + self.la_strip_h(), g.w, self.pane_h() - 4)
    }

    /// The close button of the pane.
    pub(super) fn pane_close(r: Rect) -> Rect {
        Rect::new(r.x + r.w - 46, r.y + 2, 42, 36)
    }

    /// Default's Events pane, as upstream draws it: the decoder events in one or two columns of time, decoder and text.
    pub(super) fn draw_pane_events_default(&self, cv: &mut Canvas, r: Rect) {
        let f = self.fonts();
        let rows = &self.pn.events;
        if rows.is_empty() {
            cv.text(&f.sb, r.x + 12, r.y + r.h / 2 + 5, "No decoder events in this record", DIM);
            return;
        }
        let (cols, fit) = panes::event_grid(rows.len(), r.h);
        let pitch = r.h / fit as i32;
        let col_w = (r.w - 54) / cols as i32;
        for (i, e) in rows.iter().take(fit * cols).enumerate() {
            let (cx, y) = (r.x + (i / fit) as i32 * col_w, r.y + (i % fit) as i32 * pitch);
            if i % fit % 2 == 1 {
                cv.fill(Rect::new(cx, y, col_w - 4, pitch), ROW_ALT);
            }
            // columns at 12, 102 and 212 px with the normal text size, wider with the larger ones
            let ty = y + (pitch + f.s.size * 3 / 4) / 2;
            let (x1, x2) = (12 + 90 * f.s.size / 12, 12 + 200 * f.s.size / 12);
            cv.text(&f.s, cx + 12, ty, &si(e.t, "s"), LABEL);
            cv.text(&f.s, cx + x1, ty, &e.who, DIM);
            cv.text(&f.sb, cx + x2, ty, &e.text, if e.ok { TEXT } else { RED });
        }
    }

    pub(super) fn draw_pane_close(&self, cv: &mut Canvas) {
        let b = Self::pane_close(self.pane_rect());
        btn(cv, b, BTN, BTN_BORDER);
        cv.text_in(&self.fonts().mb, b, 1, "\u{d7}", TEXT);
    }
}
