// SPDX-License-Identifier: GPL-2.0-or-later
//! Docking and view state: the fixes of the OOS-plus audit, batch 1. The measurement card docks with either bottom
//! bar (Display > Bottom bar, upstream #1174).
use super::studio::{MeasKey, StudioView};
use super::workspace::Action;
use super::*;

fn fresh() -> Ui {
    let mut u = super::testkit::demo_ui();
    u.m.layout = crate::model::Layout::Minimal; // these tests check the Minimal bars
    u.relayout();
    for _ in 0..4 {
        u.step(0.05);
    }
    u
}

fn studio() -> Ui {
    let mut u = Ui::new(Source::Demo { t: 0.0 });
    u.m.layout = Layout::Studio;
    u.m.ch[1].on = true;
    u.studio.enter = true;
    for _ in 0..8 { u.step(0.05); }
    u.m.meas = vec![(Meas::Freq, WaveId::Ch(0)), (Meas::Vpp, WaveId::Ch(0)), (Meas::Vrms, WaveId::Ch(0)), (Meas::Rise, WaveId::Ch(0)),
        (Meas::Freq, WaveId::Ch(1)), (Meas::Vpp, WaveId::Ch(1))];
    u.studio.pinned = Some(vec![MeasKey::One(Meas::Freq, WaveId::Ch(0)), MeasKey::One(Meas::Vpp, WaveId::Ch(0))]);
    u.relayout();
    u
}

fn shot(u: &mut Ui, name: &str) -> Canvas {
    let mut cv = Canvas::new(W, H);
    u.render(&mut cv);
    for _ in 0..6 {
        u.step(0.05);
    }
    u.render(&mut cv);
    if let Some(dir) = std::env::var_os("OOS_SHOTS") {
        std::fs::write(std::path::Path::new(&dir).join(format!("{name}.png")), crate::store::png_of(&cv)).unwrap();
    }
    cv
}

fn many_measurements(u: &mut Ui) {
    let kinds = [Meas::Freq, Meas::Vpp, Meas::Vrms, Meas::Rise, Meas::Vmax, Meas::Vmin, Meas::Period];
    u.m.meas = kinds.iter().flat_map(|&k| [(k, WaveId::Ch(0)), (k, WaveId::Ch(1))]).collect();
}

#[test]
fn every_dock_choice_docks_the_card_again_also_the_one_already_selected() {
    let mut u = fresh();
    u.results.on = true;
    u.relayout();
    for dock in [StripDock::Below, StripDock::Right] {
        u.m.strip_dock = dock;
        u.workspace_action(Action::MeasureFloat);
        assert!(u.results_docked().is_none(), "floated");
        u.select_option(Item::StripDock, dock.label());
        u.relayout();
        assert_eq!(u.results_docked(), Some(dock), "{dock:?}: tapping the current segment docks it");
    }
}

#[test]
fn studio_has_no_dock_item_in_the_measure_menu() {
    let mut u = studio();
    assert!(!u.items(MenuId::Measure).contains(&Item::StripDock));
    u.m.layout = Layout::Minimal;
    assert!(u.items(MenuId::Measure).contains(&Item::StripDock));
}

#[test]
fn the_docked_studio_panel_stays_beside_an_analysis_view() {
    let mut u = studio();
    u.studio.view = StudioView::Docked;
    u.relayout();
    u.m.view = AView::Spectrum;
    u.analyzer_update();
    let cv = shot(&mut u, "b1-studio-spectrum");
    let p = u.studio_panel_rect().expect("the panel keeps its place");
    let corner = cv.px[((p.y + 3) * W + p.x + 3) as usize];
    let ink = (p.y..p.bottom()).flat_map(|y| (p.x..p.right()).map(move |x| (x, y))).filter(|&(x, y)| cv.px[(y * W + x) as usize] != corner).count();
    assert!(ink > 600, "the docked panel is drawn beside the analysis view ({ink})");
}

#[test]
fn move_to_floating_moves_only_that_measurement_and_keeps_the_view() {
    let mut u = studio();
    u.studio.view = StudioView::Docked;
    u.relayout();
    u.render(&mut Canvas::new(W, H));
    let key = MeasKey::One(Meas::Freq, WaveId::Ch(0));
    u.studio.popup = Some(key);
    let p = u.studio_popup_rect().expect("the badge is there");
    let r = Ui::studio_popup_row(p, 2);
    u.tap(r.x + r.w / 2, r.y + r.h / 2);
    assert_eq!(u.studio.view, StudioView::Docked, "the mode stays");
    assert!(!u.studio_is_pinned(key));
    assert!(u.studio.floated.contains(&key), "it is marked as moved to the floating panel");
    assert!(u.studio_is_pinned(MeasKey::One(Meas::Vpp, WaveId::Ch(0))), "the others stay where they were");
}

#[test]
fn the_floating_view_has_its_panel() {
    let mut u = studio();
    u.studio.view = StudioView::Floating;
    u.relayout();
    shot(&mut u, "b1-studio-floating");
    let p = u.studio_panel_rect().unwrap();
    assert!(p.h >= 64 + 3 * 46, "three rows fit");
}

#[test]
fn entering_studio_shows_its_bars_even_from_full_screen() {
    let mut u = fresh();
    u.set_full(true, false);
    assert!(u.full_on());
    u.select_option(Item::Layout, "Studio");
    let mut cv = Canvas::new(W, H);
    for _ in 0..3 { u.step(0.05); u.render(&mut cv); }
    assert!(!u.full_on(), "Studio starts with its bars");
}

#[test]
fn a_placement_choice_places_a_floated_eye() {
    for place in ["Full", "Side", "Under"] {
        let mut u = fresh();
        u.m.view = AView::Eye;
        u.workspace.eye_float = Some(Rect::new(360, 100, 620, 360));
        u.select_option(Item::EyePlace, place);
        assert!(u.workspace.eye_float.is_none(), "{place}: no longer floating");
    }
    // stepping the value through the menu does the same
    let mut u = fresh();
    u.m.view = AView::Eye;
    u.workspace.eye_float = Some(Rect::new(360, 100, 620, 360));
    u.adjust(Item::EyePlace, 1);
    assert!(u.workspace.eye_float.is_none());
}

#[test]
fn a_card_under_the_plot_pages_many_rows_at_once() {
    for dock in [StripDock::Below, StripDock::Above] {
        let mut u = fresh();
        many_measurements(&mut u);
        u.results.on = true;
        u.workspace_action(Action::MeasureDock(dock));
        u.relayout();
        assert!(u.results_page_size() >= 6, "{dock:?}: {} rows per page", u.results_page_size());
        assert!(u.results_band_h() <= 170, "{dock:?}: the band stays small");
        let (head, body) = u.results_rects().unwrap();
        assert!(head.x >= 0 && head.right() <= W && body.bottom() <= H, "{dock:?} on screen");
        shot(&mut u, &format!("b1-stats-{dock:?}"));
    }
}

#[test]
fn time_cursors_keep_their_times_while_zoomed() {
    let mut u = fresh();
    u.m.cursor = CursorMode::Time;
    u.m.cur_a = 0.48;
    u.m.cur_b = 0.52;
    u.step(0.05);
    let (ta, tb) = u.cursor_times();
    u.set_zoom(true);
    u.m.zscale = u.m.tscale.saturating_sub(3);
    u.m.zdelay = u.m.delay;
    u.step(0.05);
    let (za, zb) = u.cursor_times();
    assert!((za - ta).abs() < 1e-9 && (zb - tb).abs() < 1e-9, "{ta} {tb} -> {za} {zb}");
    // further in they may lie outside the view: they only keep their time
    u.m.zscale = u.m.tscale.saturating_sub(6);
    u.step(0.05);
    let (za, zb) = u.cursor_times();
    assert!((za - ta).abs() < 1e-9 && (zb - tb).abs() < 1e-9);
    // and back out they are where they were
    u.set_zoom(false);
    u.step(0.05);
    assert!((u.m.cur_a - 0.48).abs() < 1e-3 && (u.m.cur_b - 0.52).abs() < 1e-3, "{} {}", u.m.cur_a, u.m.cur_b);
}

#[test]
fn studio_cursor_tags_stay_while_zoomed() {
    let mut u = studio();
    u.m.cursor = CursorMode::Time;
    u.m.cur_a = 0.49;
    u.m.cur_b = 0.51;
    u.step(0.05);
    let (ta, tb) = u.cursor_times();
    u.set_zoom(true);
    u.m.zscale = u.m.tscale.saturating_sub(3);
    u.m.zdelay = u.m.delay;
    u.step(0.05);
    let (za, zb) = u.cursor_times();
    assert!((za - ta).abs() < 1e-9 && (zb - tb).abs() < 1e-9);
    assert!((0.0..=1.0).contains(&u.m.cur_a) && (0.0..=1.0).contains(&u.m.cur_b), "both are in the view");
    shot(&mut u, "b1-studio-cursors-zoom");
}

#[test]
fn the_floating_studio_panel_clears_the_corner_buttons_and_the_head_row() {
    let mut u = studio();
    u.studio.view = StudioView::Floating;
    u.relayout();
    for at in [None, Some((W - 300, 0)), Some((W - 280, u.plot.grid.y + 8)), Some((W - 40, 100))] {
        u.studio.panel.at = at;
        let p = u.studio_panel_rect().unwrap();
        let hits = |r: Rect| p.x < r.right() && r.x < p.right() && p.y < r.bottom() && r.y < p.bottom();
        assert!(!hits(u.full_btn().0) && !hits(u.zoom_btn().0), "{at:?} covers a corner button: {p:?}");
        assert!(p.y >= u.dock_region().y, "{at:?} stays under the bar");
    }
    u.studio.panel.at = None;
    shot(&mut u, "b1-studio-floating-corner");
}

#[test]
fn layout_and_studio_view_come_back_after_a_restart() {
    let mut u = studio();
    u.studio.view = StudioView::Docked;
    u.studio_frame_start();
    let text = crate::store::setup_text(&u.m);
    assert!(text.contains("studio_view = docked") && text.contains("layout = studio"));
    let mut v = Ui::new(Source::Demo { t: 0.0 });
    v.m = crate::store::parse_setup(&text).unwrap();
    v.restore_view_state();
    for _ in 0..4 { v.step(0.05); }
    assert_eq!((v.m.layout, v.studio.view), (Layout::Studio, StudioView::Docked));
    assert!(v.stacked(), "its lanes are drawn");
    assert!(crate::store::parse_setup(&text.replace("studio_view = docked", "studio_view = nonsense")).is_err());
    // a record view is kept as the plain waveform
    let mut u = studio();
    u.studio.view = StudioView::Sim;
    u.studio_frame_start();
    assert_eq!(u.m.studio_view, "waveform");
}

/// A long press on (x, y) and a tap on the row `label` of the context menu it opens, as a finger does it.
fn hold_and_choose(u: &mut Ui, (x, y): (i32, i32), label: &str) {
    u.handle(Ev::Touch { id: 0, phase: Phase::Down, x, y });
    u.now += 0.7;
    u.workspace_hold_tick();
    u.handle(Ev::Touch { id: 0, phase: Phase::Up, x, y });
    let (x, y) = super::fix_tests::row_xy(u, label);
    u.handle(Ev::Touch { id: 0, phase: Phase::Down, x, y });
    u.handle(Ev::Touch { id: 0, phase: Phase::Up, x, y });
}

/// The header of the measurement card, where a finger holds or drags it.
fn card_header(u: &Ui) -> (i32, i32) {
    let (head, _) = u.results_rects().expect("the card is shown");
    (head.x + 60, head.y + 12)
}

#[test]
fn the_long_press_menus_close_the_measurement_card_they_opened() {
    // #1174: the card could be floated from the long-press menu but not closed from it. oos-plus: the plot's menu has
    // no Float measurements (#203), so the card floats by its action and closes from its own menu
    for compact in [false, true] {
        let mut u = super::testkit::fresh(compact, 4);
        u.workspace_action(Action::MeasureFloat);
        assert!(u.results_rects().is_some() && u.results_docked().is_none(), "compact {compact}: floating");
        let header = card_header(&u);
        let counted = |u: &Ui| u.results.rows.first().map_or(0, |row| row.n);
        let before = counted(&u);
        hold_and_choose(&mut u, header, "Close measurements");
        assert!(!u.results.on && u.results_rects().is_none(), "compact {compact}: the card menu closes it");
        assert!(u.workspace.popup.is_none());
        // closing hides the card: the statistics are neither cleared nor left behind while it is closed
        for _ in 0..4 {
            u.step(0.05);
        }
        assert!(counted(&u) > before, "compact {compact}: the statistics count on behind a closed card");
        // a docked card closes from its own menu too
        u.workspace_action(Action::MeasureDock(StripDock::Right));
        u.relayout();
        let header = card_header(&u);
        hold_and_choose(&mut u, header, "Close measurements");
        assert!(!u.results.on, "compact {compact}: the card menu closes a docked card");
        u.relayout();
        // the strip keeps the dock the card had (one dock state), without the card's column
        let mut strip = super::testkit::fresh(compact, 4);
        strip.m.strip_dock = StripDock::Right;
        strip.relayout();
        assert_eq!(u.plot.grid, strip.plot.grid, "compact {compact}: the plot takes the room of the card back");
    }
}

#[test]
fn every_dock_of_the_card_menu_and_of_a_drag_takes_the_card_out_of_the_plot_in_both_layouts() {
    let labels = [
        (StripDock::Right, "Dock right"),
        (StripDock::Below, "Dock below"),
        (StripDock::Left, "Dock left"),
        (StripDock::Above, "Dock above"),
    ];
    for compact in [false, true] {
        for (dock, label) in labels {
            let mut u = super::testkit::fresh(compact, 4);
            let full = u.plot.grid;
            u.workspace_action(Action::MeasureFloat);
            let header = card_header(&u);
            hold_and_choose(&mut u, header, label);
            u.relayout();
            assert_eq!(u.results_docked(), Some(dock), "compact {compact}: {label}");
            let docked = u.plot.grid;
            assert_ne!(docked, full, "compact {compact}: {label} makes room for the card");
            // a drag of the header into the dock's target ends in the same place
            let mut u = super::testkit::fresh(compact, 4);
            u.workspace_action(Action::MeasureFloat);
            let (x, y) = card_header(&u);
            let (left, width) = u.plot_span();
            let target = match dock {
                StripDock::Right => (left + width - 30, (u.plot_top() + u.plot_bottom()) / 2),
                StripDock::Left => (left + 30, (u.plot_top() + u.plot_bottom()) / 2),
                StripDock::Below => (left + width / 2, u.plot_bottom() - 20),
                StripDock::Above => (left + width / 2, u.plot_top() + 10),
                StripDock::Hidden => unreachable!("oos-plus: no menu row docks the card hidden"),
            };
            u.handle(Ev::Touch { id: 0, phase: Phase::Down, x, y });
            u.handle(Ev::Touch { id: 0, phase: Phase::Move, x: target.0, y: target.1 });
            u.handle(Ev::Touch { id: 0, phase: Phase::Up, x: target.0, y: target.1 });
            u.relayout();
            assert_eq!(u.results_docked(), Some(dock), "compact {compact}: drag to {dock:?}");
            assert_eq!(u.plot.grid, docked, "compact {compact}: {dock:?} by menu and by drag");
        }
    }
}

#[test]
fn a_card_dragged_out_of_a_band_stays_under_the_finger() {
    for dock in [StripDock::Below, StripDock::Above] {
        let mut u = fresh();
        many_measurements(&mut u);
        u.m.meas.truncate(4);
        u.workspace_action(Action::MeasureDock(dock));
        u.relayout();
        let (head, _) = u.results_rects().unwrap();
        assert!(head.w > u.lay().results_w, "{dock:?}: the band is wider than a floating card");
        // hold the header near the right end of the band and pull it into the plot
        let (x, y) = (head.right() - 40, head.y + 12);
        let (to_x, to_y) = (x - 150, u.plot_top() + 60);
        u.handle(Ev::Touch { id: 0, phase: Phase::Down, x, y });
        u.handle(Ev::Touch { id: 0, phase: Phase::Move, x: to_x, y: to_y });
        let (head, _) = u.results_rects().unwrap();
        assert!(head.contains(to_x, to_y), "{dock:?}: the finger at {to_x},{to_y} left the card {head:?}");
        u.handle(Ev::Touch { id: 0, phase: Phase::Up, x: to_x, y: to_y });
        assert!(u.results_docked().is_none(), "{dock:?}: dropped in the plot, it floats");
    }
}

#[test]
fn a_floating_card_held_at_the_right_end_of_its_title_moves_with_the_finger_without_a_jump() {
    let mut u = fresh();
    u.workspace_action(Action::MeasureFloat);
    let (head, _) = u.results_rects().unwrap();
    let (x, y) = (head.right() - 4, head.y + 12);
    let (dx, dy) = (-120, 80);
    u.handle(Ev::Touch { id: 0, phase: Phase::Down, x, y });
    u.handle(Ev::Touch { id: 0, phase: Phase::Move, x: x + dx, y: y + dy });
    let (moved, _) = u.results_rects().unwrap();
    assert_eq!((moved.x, moved.y), (head.x + dx, head.y + dy), "the card moved by more than the finger");
    u.handle(Ev::Touch { id: 0, phase: Phase::Up, x: x + dx, y: y + dy });
}
