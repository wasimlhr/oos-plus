// SPDX-License-Identifier: GPL-2.0-or-later

//! `:TRIGger:COUNt?`: the frames since the last Clear and the seconds the acquisition ran since.

use crate::ui::testkit::{q, scpi_session};

fn count(a: &str) -> (u64, f64) {
    let (n, s) = a.split_once(',').unwrap_or_else(|| panic!("{a}"));
    (n.parse().unwrap(), s.parse().unwrap())
}

#[test]
fn the_trigger_count_runs_with_the_acquisition_and_a_clear_starts_it_over() {
    let (mut s, mut ui, cv) = scpi_session();
    q(&mut s, &mut ui, &cv, ":RUN;:CLEar");
    assert_eq!(count(&q(&mut s, &mut ui, &cv, ":TRIGger:COUNt?")), (0, 0.0));
    for _ in 0..20 {
        ui.step(0.05);
    }
    let (n, t) = count(&q(&mut s, &mut ui, &cv, ":TRIG:COUN?"));
    assert!(n > 0, "frames while running: {n}");
    assert!((t - 1.0).abs() < 0.01, "20 steps of 50 ms: {t}");
    q(&mut s, &mut ui, &cv, ":STOP");
    // the answer adds the process's dropped frames (`pipe::counters`), which the tests running beside this one add
    // to as well: the frames of this UI and the time are what STOP holds
    let stopped = (ui.counts.wfm_total, count(&q(&mut s, &mut ui, &cv, ":TRIGger:COUNt?")).1);
    for _ in 0..10 {
        ui.step(0.05);
    }
    let after = (ui.counts.wfm_total, count(&q(&mut s, &mut ui, &cv, ":TRIGger:COUNt?")).1);
    assert_eq!(after, stopped, "STOP holds the count and the time");
    q(&mut s, &mut ui, &cv, ":CLEar");
    // as at STOP: this UI's frames and the time, not the dropped frames the tests beside it add after the clear
    assert_eq!((ui.counts.wfm_total, count(&q(&mut s, &mut ui, &cv, ":TRIGger:COUNt?")).1), (0, 0.0));
}
