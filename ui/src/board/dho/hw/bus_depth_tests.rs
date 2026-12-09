// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! oos-plus: the record of the protocol trigger the software decides (`settings::bus_depth`), out of tests.rs, which
//! the ratchet holds under 2000 lines.

use super::settings::{settings, BUS_HOLDOFF_SPREAD};
use crate::model::*;
use oos_hal::dho::hz;
use oos_hal::dho::seq::Trig;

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

// Break it catches: the SPI trigger without the decoder's thresholds (one for every line, and the one of its own a
// line has), another trigger type taking them, and the trigger the software decides without a holdoff of its own for
// each batch (out of tests.rs `spi_and_i2c_from_the_decoder_settings`, which the ratchet holds under 2000 lines)
#[test]
fn the_spi_trigger_takes_the_decoder_thresholds_and_the_software_one_a_holdoff_of_its_own() {
    let mut m = Model::default();
    (m.trig_type, m.dec_proto, m.dec_src, m.dec_src2, m.dec_cs, m.dec_bits, m.dec_mode) =
        (TrigType::Bus, Proto::SPI, 0, 1, Some(2), 8, 1);
    (m.trig_bus, m.trig_bus_val) = (BusWhat::Data, 0x5a);
    // the levels: the threshold of the decoder on every line, and the one of its own a line has. The edge that
    // stands in where the receiver is not used is on the chip select, at that line's threshold
    m.dec_thr = 2.5;
    let s = settings(&m, false);
    assert_eq!((s.level, s.line_level), (2.5, [Some(2.5), Some(2.5), Some(2.5), None]));
    m.dec_thr_line = [Some(0.25), Some(0.5), None];
    let s = settings(&m, false);
    assert_eq!((s.trig_src, s.level, s.line_level), (3, 0.5, [Some(2.5), Some(0.25), Some(0.5), None]));
    m.trig_type = TrigType::Edge;
    assert_eq!(settings(&m, false).line_level, [None; 4], "another trigger type has none");
    assert_eq!(settings(&m, false).holdoff_spread, 0.0, "nor a holdoff of its own for each batch");
    m.trig_type = TrigType::Bus;
    m.dec_cs = None;
    // the software decides on an edge of the line: each batch with a holdoff of its own
    let s = settings(&m, false);
    assert_eq!((s.trigger == Trig::Edge, s.holdoff_spread), (true, BUS_HOLDOFF_SPREAD));
}
