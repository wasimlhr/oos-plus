// SPDX-License-Identifier: GPL-2.0-or-later
//! Floating views of Studio lie over the docked ones, whole: no divider, strip or picture of a docked view shows in
//! them, and of two that overlap the one on top is seen. OOS_SHOTS=<dir> writes pictures (float-*).
use super::dock::{Drop, Node, VKind};
use super::studio::StudioView;
use super::*;

fn studio() -> Ui {
    let mut u = Ui::new(Source::Demo { t: 0.0 });
    u.m.layout = Layout::Studio;
    u.m.ch[1].on = true;
    u.studio.enter = true;
    for _ in 0..10 { u.step(0.05); }
    let mut cv = Canvas::new(W, H);
    u.render(&mut cv);
    u.studio_set_view(StudioView::Docked);
    u.m.pane = tables::PANE_SPECTRUM;
    u.table.kind = Some(tables::TableKind::Search);
    for _ in 0..4 { u.step(0.05); u.render(&mut cv); }
    u
}

fn show(u: &mut Ui, k: VKind) {
    match k {
        VKind::Eye => u.studio_apply_panel(super::sheet::PanelKind::Eye),
        VKind::Hist => u.m.hist = Hist::Vertical,
        VKind::Xy => u.xy = true,
        VKind::View => u.m.view = AView::Spectrum,
        _ => {}
    }
    u.step(0.05);
}

fn shot(u: &mut Ui, name: &str) -> Canvas {
    let mut cv = Canvas::new(W, H);
    u.render(&mut cv);
    u.render(&mut cv);
    if let Some(dir) = std::env::var_os("OOS_SHOTS") {
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(std::path::Path::new(&dir).join(format!("float-{name}.png")), crate::store::png_of(&cv)).unwrap();
    }
    cv
}

const FLOAT: Rect = Rect { x: 300, y: 180, w: 440, h: 320 };

/// `k` floating over the dock, raised over the other floating views.
fn float(u: &mut Ui, k: VKind, r: Rect) {
    u.dock_apply(k, Drop::Float(r));
    assert!(u.dock_floating(k), "{k:?} floats");
    u.studio.dock.z.retain(|z| *z != k);
    u.studio.dock.z.push(k);
    u.step(0.05);
}

/// Moves every divider of the dock, so that what lies under a floating view is another picture.
fn move_dividers(u: &mut Ui) {
    fn shift(n: &mut Node) {
        if let Node::Split { ratio, a, b, .. } = n {
            *ratio = if *ratio > 0.5 { *ratio - 0.12 } else { *ratio + 0.12 };
            shift(a);
            shift(b);
        }
    }
    let mut t = u.dock_effective(u.dock_region());
    shift(&mut t);
    u.studio.dock.tree = Some(t);
    u.dock_changed();
}

/// How many pixels of `ra` in `a` are not those of `rb`, as large, in `b`.
fn differing(a: &Canvas, ra: Rect, b: &Canvas, rb: Rect) -> usize {
    assert_eq!((ra.w, ra.h), (rb.w, rb.h));
    let at = |r: Rect, x: i32, y: i32| ((r.y + y) * W + r.x + x) as usize;
    (0..ra.h).flat_map(|y| (0..ra.w).map(move |x| (x, y))).filter(|&(x, y)| a.px[at(ra, x, y)] != b.px[at(rb, x, y)]).count()
}

const ALL: [VKind; 8] = [VKind::Table, VKind::Measure, VKind::Pane, VKind::Eye, VKind::Hist, VKind::Xy, VKind::View, VKind::Wave];

#[test]
fn nothing_of_the_docked_views_shows_in_a_floating_one() {
    for k in ALL {
        let mut u = studio();
        show(&mut u, k);
        // three views in a column leave their dividers no room to move
        if !matches!(k, VKind::Table | VKind::Pane | VKind::Wave) { u.table.kind = None; }
        float(&mut u, k, FLOAT);
        let r = u.dock_float_rect(k).unwrap();
        let a = shot(&mut u, &format!("{k:?}"));
        if k == VKind::Hist {
            // its bars count the picture of the traces, which changes with the size of the plot: against the view
            // drawn alone, less the resize marks on its edges and in its corner
            let mut alone = Canvas::new(W, H);
            u.draw_view_tile(&mut alone, k);
            let c = u.dock_content(k).unwrap();
            let inner = Rect::new(c.x + 4, c.y + 4, c.w - 8, c.h - 44);
            assert_eq!(differing(&a, inner, &alone, inner), 0, "{k:?}: the dock under it shows through");
            continue;
        }
        let before = u.dock_layout().dividers.iter().map(|d| (d.line.x, d.line.y)).collect::<Vec<_>>();
        move_dividers(&mut u);
        let after = u.dock_layout().dividers.iter().map(|d| (d.line.x, d.line.y)).collect::<Vec<_>>();
        assert_ne!(before, after, "{k:?}: the dividers moved");
        assert_eq!(u.dock_float_rect(k), Some(r));
        let b = shot(&mut u, &format!("{k:?}-moved"));
        assert_eq!(differing(&a, r, &b, r), 0, "{k:?}: the dock under it shows through");
        assert!(differing(&a, u.dock_region(), &b, u.dock_region()) > 0, "{k:?}: the dock changed beside it");
    }
}

#[test]
fn of_two_floating_views_the_one_on_top_is_whole() {
    let low = Rect::new(200, 120, 420, 300);
    for (top, under) in [(VKind::Pane, VKind::Table), (VKind::Table, VKind::Pane), (VKind::Eye, VKind::Pane), (VKind::Wave, VKind::Table), (VKind::Table, VKind::Wave)] {
        let mut u = studio();
        show(&mut u, top);
        float(&mut u, under, low);
        float(&mut u, top, FLOAT);
        let r = u.dock_float_rect(top).unwrap();
        let a = shot(&mut u, &format!("{top:?}-over-{under:?}"));
        u.studio.dock.float_rect[under.idx()] = Some(Rect::new(low.x + 40, low.y + 50, low.w, low.h));
        u.relayout();
        let b = shot(&mut u, &format!("{top:?}-over-{under:?}-moved"));
        // (a view keeps clear of the corner buttons of a waveform under it, so it may have moved with them)
        assert_eq!(differing(&a, r, &b, u.dock_float_rect(top).unwrap()), 0, "{under:?} shows through {top:?}");
    }
}

#[test]
fn with_layers_no_docked_view_lies_over_the_traces_of_a_floating_waveform() {
    let mut u = studio();
    float(&mut u, VKind::Wave, FLOAT);
    let (mut under, mut over) = (Canvas::new(W, H), Canvas::new_layer(W, H));
    let mut l = Layers { under: &mut under, over: Some(&mut over), jobs: Vec::new() };
    u.render_layers(&mut l);
    assert!(!l.jobs.is_empty(), "the traces are jobs");
    let g = u.plot.grid;
    let covered = (g.y..g.bottom()).flat_map(|y| (g.x..g.right()).map(move |x| (y * W + x) as usize)).filter(|&i| over.px[i] >> 24 == 255).count();
    assert!(covered < (g.w * g.h / 4) as usize, "{covered} of {} px of the plot are covered", g.w * g.h);
}
