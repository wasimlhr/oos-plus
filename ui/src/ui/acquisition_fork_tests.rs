// SPDX-License-Identifier: GPL-2.0-or-later

//! The fork's own tests of the acquisition per frame, beside upstream's `acquisition_tests.rs` (which stays upstream's
//! file, so a sync merges it alone): the samples a session keeps, and the live picture after a background measurement.

// Break it catches: a session held the 3600 points of the screen, so a loaded capture had lost its samples: a
// 9600 Bd line decoded 59 characters before the save and none after the load (seen on a unit, 2026-11-17).
#[test]
fn a_session_keeps_the_samples_of_the_acquisition() {
    use super::*;
    let dir = std::env::temp_dir().join(format!("oos-session-memory-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (n, pre) = (100_000usize, 50_000usize);
    let mut v: Vec<f32> = (0..n).map(|i| if i < pre { -1.0 } else { 1.0 }).collect();
    v[1000] = 0.75;
    let steps = |ui: &mut Ui, k: usize| {
        for _ in 0..k {
            ui.step(0.02);
        }
    };
    let bench = |tdiv: f64| {
        let shared: crate::board::HwShared = Default::default();
        let mut ui = Ui::new(Source::Hw { shared: shared.clone(), seen: 0 });
        ui.files.dir = dir.clone();
        ui.m.run = RunState::Run;
        for c in 1..NCH {
            ui.m.ch[c].on = false;
        }
        ui.m.tscale = tscales().iter().position(|&t| (t as f64 - tdiv).abs() < tdiv * 1e-3).unwrap();
        (ui, shared)
    };
    let (mut ui, shared) = bench(10e-6);
    let frame = crate::board::Frame { seq: 1, dt: 0.8e-9, pre, ch: [v.clone(), Vec::new(), Vec::new(), Vec::new()], acq: (1.25e9, n), ..Default::default() };
    shared.lock().unwrap().queue.push_back(frame);
    steps(&mut ui, 3);
    ui.m.run = RunState::Stop;
    steps(&mut ui, 2);
    let origin = ui.channel_origin(0, true).unwrap();
    let screen = ui.last[0].as_ref().unwrap().ch[0].clone();
    let file = ui.session_save("").unwrap();
    assert!(std::fs::metadata(&file).unwrap().len() > 4 * n as u64, "every sample is in the file");

    // another scope, running at another time base
    let (mut other, hw) = bench(1e-3);
    steps(&mut other, 2);
    other.session_load(file.to_str().unwrap()).unwrap();
    steps(&mut other, 3);
    assert_eq!(other.m.run, RunState::Stop);
    assert_eq!(other.channel_points(0, true), n, "the memory of the loaded record");
    let (dt, t0) = other.channel_origin(0, true).unwrap();
    assert!((dt - origin.0).abs() < 1e-18 && (t0 - origin.1).abs() < 1e-12, "{dt} {t0} {origin:?}");
    assert_eq!(other.channel_page(0, true, 1001, 1001).unwrap().0, vec![0.75]);
    let shown = other.last[0].as_ref().unwrap();
    assert_eq!(shown.ch[0].len(), screen.len(), "the screen has its points, not the memory's");
    let worst = shown.ch[0].iter().zip(&screen).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst < 1e-3, "the screen of the loaded session is the one saved: {worst}");
    // the hardware is not asked for its own memory in place of the loaded record
    assert!(hw.lock().unwrap().stop_view.is_none(), "no STOP read of the hardware for a loaded record");
    // zoomed in on the mark, 0.8 us from the start of the record: drawn from the loaded samples
    other.m.tscale = tscales().iter().position(|&t| (t as f64 - 100e-9).abs() < 1e-12).unwrap();
    other.m.delay = (origin.1 + 1000.0 * origin.0) as f32;
    steps(&mut other, 3);
    let zoomed = other.last[0].as_ref().unwrap();
    assert!(zoomed.ch[0].iter().any(|x| (x - 0.75).abs() < 0.05), "the mark is on the screen after the zoom");
    assert_eq!(other.channel_points(0, true), n);
    let _ = std::fs::remove_dir_all(&dir);
}

// Break it catches: the answer of a background measurement marking the phosphor maps for clearing. The next step
// then emptied the live picture, and without a new record in that step the traces were gone until one came: on a
// unit with six catalogue rows, 8 records and 18 pictures a second, a third of the pictures had no channel traces
// (docs/fork/trace-blanks.md). With persistence the collected picture started over at every answer.
#[test]
fn a_measurement_that_finishes_leaves_the_live_picture() {
    use super::*;
    use std::time::{Duration, Instant};
    for persist in [0, PERSIST.len() - 1] {
        let shared: crate::board::HwShared = Default::default();
        let mut ui = Ui::new(Source::Hw { shared: shared.clone(), seen: 0 });
        ui.m.run = RunState::Run;
        ui.m.persist = persist;
        ui.m.trig_level = 0.15;
        for c in 1..NCH {
            ui.m.ch[c].on = false;
        }
        ui.m.meas.clear();
        ui.m.meas2.clear();
        let ch = WaveId::Ch(0);
        ui.m.cat = vec![(meascatalog::cat::JitterSummary, ch, ch, ch, ch)];
        // one record: 100 k samples over 1.2 screens, a 0.3 V square
        let window = ui.m.time_per_div() as f64 * HDIV as f64;
        let n = 100_000usize;
        let v: Vec<f32> = (0..n).map(|k| if (k / 4000) % 2 == 1 { 0.3 } else { 0.0 }).collect();
        let frame = crate::board::Frame { seq: 1, dt: window * 1.2 / n as f64, pre: n / 2, ch: [v, Vec::new(), Vec::new(), Vec::new()], ..Default::default() };
        shared.lock().unwrap().queue.push_back(frame);
        ui.step(0.033);
        let picture = ui.ph.map[0].clone();
        assert!(picture.iter().any(|&c| c != 0), "the record is in the picture");
        // the screen asks for the value, which starts the analysis; then steps without a new record until its
        // answer is in (the time limit only guards against a worker that never answers)
        let _ = ui.meas_rows();
        assert!(ui.catalog_jobs_submitted() > 0, "the row is worked out in the background");
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            ui.step(0.033);
            assert!(ui.ph.map[0] == picture, "persistence {}: the traces left the picture when the answer came in", PERSIST[persist].0);
            if !ui.catalog_measurement_busy() {
                break;
            }
            assert!(Instant::now() < end, "the measurement did not finish");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}
