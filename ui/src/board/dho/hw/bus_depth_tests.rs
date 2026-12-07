// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! oos-plus: the record of the protocol trigger the software decides (`settings::bus_depth`), out of tests.rs, which
//! the ratchet holds under 2000 lines.

use super::settings::settings;
use crate::model::*;
use oos_hal::dho::hz;

// Break it catches: a protocol trigger in software whose record holds no frame beside the screen, so the field it
// finds cannot be moved to the trigger point; a set depth overridden; Auto memory Screen cutting that record back to
// the screen (upstream ADR 0104 came after it)
#[test]
fn the_software_protocol_trigger_reads_a_frame_beside_the_screen() {
    // the protocol trigger the software decides: a frame of room on each side of the screen (CAN at 500 kbit/s:
    // 200 bits, 400 us), so 10 us/div has 900 us of record where an edge trigger has a screen and an eighth
    let mut b = Model::default();
    b.tscale = tscales().iter().position(|&t| (t - 1e-5).abs() < 1e-9).unwrap();
    // (the trigger and the decoder on the same channel: the same channels acquired)
    (b.trig_src, b.dec_src, b.dec_proto) = (0, 0, Proto::CAN);
    b.dec_canrate = crate::decode::CAN_RATES.iter().position(|&r| r == 500e3).unwrap();
    let span = |b: &Model| {
        let s = settings(b, false);
        s.depth as f64 / hz::prep(s.mask, oos_hal::dho::seq::tdiv_fs(1e-5), s.depth, 0).rate as f64
    };
    // two channels, 625 MSa/s: 112.5 us, and 900 us
    b.ch[1].on = true;
    assert!((span(&b) - 112.5e-6).abs() < 1e-6, "{}", span(&b));
    b.trig_type = TrigType::Bus;
    assert!((span(&b) - 900e-6).abs() < 1e-6, "{}", span(&b));
    // Auto memory Screen leaves it as long
    b.auto_depth = AutoDepth::Screen;
    assert!((span(&b) - 900e-6).abs() < 1e-6, "Screen: {}", span(&b));
    b.auto_depth = AutoDepth::default();
    // one channel at 1.25 GSa/s: the million points it may take, 800 us
    b.ch[1].on = false;
    assert_eq!((settings(&b, false).depth, span(&b)), (1_000_000, 800e-6));
    // a set depth is the owner's
    b.mdepth = mdepths().iter().position(|d| d.1 == 10_000).unwrap();
    assert_eq!(settings(&b, false).depth, 10_000);
}
