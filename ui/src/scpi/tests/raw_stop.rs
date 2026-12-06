// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! `:WAVeform:MODE RAW` after a STOP of the hardware: the whole stored record, waited for, or an error; never the
//! window of the live read or the screen record in its place (docs/fork/stop-exact.md).

use super::*;
use crate::ui::OperationState;

/// A hardware session stopped on a deep record: CH1 alone at 1 us/div, frames of `n` points of a record of `acq`.
fn hw_session() -> (Scpi, Ui, Canvas, crate::board::HwShared) {
    crate::deepmeas::force(Some(false));
    let shared: crate::board::HwShared = Default::default();
    let mut ui = Ui::new(Source::Hw { shared: shared.clone(), seen: 0 });
    ui.m.tscale = crate::model::tscales().iter().position(|&x| (x - 1e-6).abs() < 1e-9).unwrap();
    for c in 1..crate::model::NCH {
        ui.m.ch[c].on = false;
    }
    (Scpi::open(0), ui, Canvas::new(crate::ui::W, crate::ui::H), shared)
}

const DEPTH: usize = 250_000;

/// What the thread hands on: a frame of `n` points of the record of `DEPTH`, all of value `v`.
fn frame(seq: u64, n: usize, v: f32) -> crate::board::Frame {
    let ch = [vec![v; n], Vec::new(), Vec::new(), Vec::new()];
    let dt = 0.8e-9;
    crate::board::Frame { seq, dt, pre: n / 2, ch, acq: (1.0 / dt, DEPTH), ..Default::default() }
}

/// RUN with a window of the record (the live read at a short time base), then STOP with the final frame answered.
fn stop_on_a_window(ui: &mut Ui, shared: &crate::board::HwShared) {
    shared.lock().unwrap().queue.push_back(frame(1, 20_704, 0.5));
    ui.step(0.05);
    ui.m.run = RunState::Stop;
    ui.step(0.05);
    let mut g = shared.lock().unwrap();
    g.final_ack = g.final_req;
}

// Break it catches: `*OPC?` after `:STOP` answered while the whole record was still being read, so a RAW read gave
// the 20704 points of the live window (unit, 25 M at 1 us/div), or the record changed between two pages of one read
#[test]
fn raw_after_stop_waits_for_the_whole_record_and_reads_it() {
    let (mut s, mut ui, cv, shared) = hw_session();
    line(&mut s, &mut ui, &cv, ":WAV:SOUR CHAN1;:WAV:MODE RAW;:WAV:FORM BYTE;:WAV:STAR 1;:WAV:STOP 31250000");
    stop_on_a_window(&mut ui, &shared);
    let mut opc = Program::new("*OPC?");
    assert!(s.poll_program(&mut ui, &cv, &mut opc).is_none());
    let mut points = Program::new(":WAV:POIN?");
    assert!(s.poll_program(&mut ui, &cv, &mut points).is_none(), "RAW answered before the whole record");
    ui.step(0.05);
    // the thread says it reads the whole record for the views
    let req = shared.lock().unwrap().final_req;
    shared.lock().unwrap().stop_whole = Some((req, true));
    for _ in 0..3 {
        ui.step(0.05);
        assert!(s.poll_program(&mut ui, &cv, &mut opc).is_none(), "*OPC? before the whole record");
        assert!(s.poll_program(&mut ui, &cv, &mut points).is_none());
    }
    // the immediate adapter cannot wait: it says the record is still being read, not the 20704 points
    assert_eq!(line(&mut s, &mut ui, &cv, ":WAV:POIN?"), "0");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-230,"));
    assert!(shared.lock().unwrap().keep_replay(crate::board::Frame { fixed_ti: Some(0.0), ..frame(2, DEPTH, 1.0) }));
    ui.step(0.05);
    assert_eq!(s.poll_program(&mut ui, &cv, &mut opc), Some(b"1".to_vec()));
    assert_eq!(s.poll_program(&mut ui, &cv, &mut points), Some(DEPTH.to_string().into_bytes()));
    // paged: every page from the same record, whatever the views do between them
    let mut seen = 0;
    for (k, tdiv) in [(0usize, "1e-6"), (1, "1e-3"), (2, "2e-3")] {
        let (a, b) = (k * 100_000 + 1, ((k + 1) * 100_000).min(DEPTH));
        line(&mut s, &mut ui, &cv, &format!(":WAV:STAR {a};:WAV:STOP {b}"));
        let data = s.exec_line(&mut ui, &cv, ":WAV:DATA?");
        let digits = (data[1] - b'0') as usize;
        let body = &data[2 + digits..];
        assert_eq!(body.len(), b - a + 1, "page {k}");
        seen += body.len();
        line(&mut s, &mut ui, &cv, &format!(":TIM:SCAL {tdiv}"));
        ui.step(0.05);
        ui.step(0.05);
    }
    assert_eq!(seen, DEPTH);
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
    crate::deepmeas::force(None);
}

// Break it catches: a STOP whose whole record cannot be read (above the bound, another mode) gave the window of the
// live read or the 3600 points of the screen as the RAW record; MAXimum stops reading what is kept
#[test]
fn raw_after_stop_without_a_whole_record_says_so() {
    let (mut s, mut ui, cv, shared) = hw_session();
    line(&mut s, &mut ui, &cv, ":WAV:SOUR CHAN1;:WAV:MODE RAW;:WAV:FORM BYTE;:WAV:STAR 1;:WAV:STOP 31250000");
    stop_on_a_window(&mut ui, &shared);
    let mut opc = Program::new("*OPC?");
    assert!(s.poll_program(&mut ui, &cv, &mut opc).is_none());
    let req = shared.lock().unwrap().final_req;
    shared.lock().unwrap().stop_whole = Some((req, false));
    ui.step(0.05);
    assert_eq!(s.poll_program(&mut ui, &cv, &mut opc), Some(b"1".to_vec()), "nothing more to wait for");
    let mut points = Program::new(":WAV:POIN?");
    assert_eq!(s.poll_program(&mut ui, &cv, &mut points), Some(b"0".to_vec()));
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-221,"));
    let data = line(&mut s, &mut ui, &cv, ":WAV:DATA?");
    assert!(data.starts_with("-221,"), "{data}");
    line(&mut s, &mut ui, &cv, "*CLS");
    line(&mut s, &mut ui, &cv, ":WAV:MODE MAX");
    assert_eq!(line(&mut s, &mut ui, &cv, ":WAV:POIN?"), "20704", "MAXimum reads what is kept");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
    // the thread never says anything: the wait ends at its time limit, a waiting `*OPC?` is cancelled
    line(&mut s, &mut ui, &cv, ":WAV:MODE RAW");
    ui.m.run = RunState::Run;
    ui.step(0.05);
    stop_on_a_window(&mut ui, &shared);
    let fence = ui.scpi_operations();
    ui.step(0.05);
    assert_eq!(fence.state(&ui), OperationState::Pending);
    for _ in 0..(10.0 / 0.05) as usize + 2 {
        ui.step(0.05);
    }
    assert_eq!(fence.state(&ui), OperationState::Cancelled);
    assert_eq!(line(&mut s, &mut ui, &cv, ":WAV:POIN?"), "0");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-221,"));
    crate::deepmeas::force(None);
}
