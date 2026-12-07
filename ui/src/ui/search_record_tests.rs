// SPDX-License-Identifier: GPL-2.0-or-later

//! The search queries of one record agree: `:SEARch:COUNt?` is the number of rows of `:SEARch:DATA?`, `:SEARch:VALue?`
//! the times of those rows, and the trigger's search reads the frame behind the record as Studio's search does. On a
//! unit `:SEARch:COUNt?` read 15 and then 31 for the window where `:SEARch:DATA?` listed 16 events (2026-12-05).

use super::search_dense_tests::dense;
use super::*;
use std::sync::Arc;

fn scpi_q(u: &mut Ui, cmd: &str) -> String {
    let cv = Canvas::new(u.scr.w, u.scr.h);
    let mut s = crate::scpi::Scpi::open(0);
    String::from_utf8_lossy(&s.exec_line(u, &cv, cmd)).trim().to_string()
}

/// The count, the rows of the list and the time of every tenth event, each by its own query.
fn answers(u: &mut Ui) -> (usize, Vec<f64>) {
    let n: usize = scpi_q(u, ":SEARch:COUNt?").parse().unwrap();
    let rows = scpi_q(u, ":SEARch:DATA?");
    let times: Vec<f64> =
        rows.lines().filter(|l| !l.is_empty()).map(|l| l.split(',').next().unwrap().parse().unwrap()).collect();
    for k in (1..=n).step_by((n / 10).max(1)) {
        let v: f64 = scpi_q(u, &format!(":SEARch:VALue? {k}")).parse().unwrap();
        assert!((v - times[k - 1]).abs() <= 1e-12 + 1e-6 * v.abs(), "event {k}: {v} and {}", times[k - 1]);
    }
    (n, times)
}

/// The trigger's search, outside Studio: rising edges of CH2 at the trigger level.
fn trigger_search() -> Ui {
    let mut u = dense();
    u.m.layout = Layout::Default;
    u.search.on = true;
    u
}

#[test]
fn the_trigger_search_reads_every_sample_of_the_frame_as_studio_does() {
    let mut u = trigger_search();
    let (n, times) = answers(&mut u);
    // 1 Mpts at 0.8 ns of a 40 MHz square: 32 000 rising edges; the screen record of 3600 points has some hundred
    assert_eq!(n, 32_000);
    assert_eq!(times.len(), n);
    assert!(times.windows(2).all(|w| ((w[1] - w[0]) - 25e-9).abs() < 2e-9), "one edge every 25 ns");
    // Studio's search of the same edges on the same record finds the same ones
    u.m.layout = Layout::Studio;
    u.studio_search_add(Some(WaveId::Ch(1)));
    let sp = u.studio.search().unwrap();
    u.studio.search_put(addrail::SearchSpec { slope: 0, level: u.m.trig_level, ..sp });
    let (studio, studio_times) = answers(&mut u);
    assert_eq!(studio, n);
    assert!(studio_times.iter().zip(&times).all(|(a, b)| (a - b).abs() < 1e-12));
}

#[test]
fn every_query_of_one_record_reads_one_list_and_a_new_record_has_its_own() {
    let mut u = trigger_search();
    let first = u.search_events();
    assert!(Arc::ptr_eq(&first, &u.search_events()), "found once for the record");
    let (n, times) = answers(&mut u);
    assert_eq!((n, times.len()), (first.len(), first.len()));
    // the record goes to an event: the list stays the one of the record
    scpi_q(&mut u, ":SEARch:EVENt 5");
    assert_eq!(scpi_q(&mut u, ":SEARch:EVENt?"), "5");
    let v: f64 = scpi_q(&mut u, ":SEARch:VALue?").parse().unwrap();
    assert!((v - first[4]).abs() < 1e-6 * v.abs(), "without a number: the event gone to");
    assert!(Arc::ptr_eq(&first, &u.search_events()));
    // a frame of min/max pairs has no single samples: the screen record is searched, and its queries agree as well
    let mut rec = u.last[0].clone().unwrap();
    let raw = rec.raw.as_mut().unwrap();
    let mut frame = (*raw.frame).clone();
    frame.envelope = true;
    raw.frame = Arc::new(frame);
    u.last[0] = Some(rec);
    let (m, rows) = answers(&mut u);
    assert!(m > 0 && m < n, "{m} of the screen record");
    assert_eq!(rows.len(), m);
}

#[test]
fn a_record_without_events_answers_none() {
    let mut u = trigger_search();
    u.m.trig_level = 50.0;
    assert_eq!(scpi_q(&mut u, ":SEARch:COUNt?"), "0");
    assert_eq!(scpi_q(&mut u, ":SEARch:DATA?"), "");
    assert_eq!(scpi_q(&mut u, ":SEARch:VALue?"), "9.9E37");
    u.m.trig_level = 1.6;
    assert_eq!(scpi_q(&mut u, ":SEARch:COUNt?"), "32000", "the condition is part of the key");
    assert!(scpi_q(&mut u, ":SEARch:VALue? 32001").starts_with("-224"), "past the last event");
}
