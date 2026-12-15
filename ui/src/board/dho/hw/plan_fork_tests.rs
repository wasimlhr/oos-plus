// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! oos-plus: the fork's tests of the batch plan (the deep raw window of a decoder, arming ahead), out of tests.rs,
//! which the ratchet holds under 2000 lines.

use super::plan::{batch_plan, deep_raw_settings};
use super::settings::settings;
use crate::model::*;
use oos_hal::dho::hz;

// Break it catches: a decoder (`wide`) that gets no raw window where the measurements' window is over the budget, or
// one that is not centred on the record
#[test]
fn a_decoder_reads_the_largest_raw_window_of_the_budget() {
    // 100 ms of 2 channels at 25 M (a screen of more points than a raw read of two lanes may take) is beyond
    // the budget even so; a decoder (`wide`) gets the window of the budget around the centre
    let mut m = Model {
        tscale: tscales().iter().position(|&t| (t as f64 - 1e-2).abs() < 1e-8).unwrap(),
        mdepth: mdepths().iter().position(|d| d.1 == 25_000_000).unwrap(),
        ..Default::default()
    };
    m.ch[1].on = true;
    let s = settings(&m, false);
    let p = hz::prep(s.mask, oos_hal::dho::seq::tdiv_fs(s.tdiv), s.depth, oos_hal::dho::seq::tdiv_fs(s.delay));
    let b = batch_plan(&s, &p);
    assert!(deep_raw_settings(&b, &p, false).is_none(), "100 ms of 2 channels at 25 M: over the budget");
    let d = deep_raw_settings(&b, &p, true).expect("a decoder reads the largest window of the budget");
    let (n, start) = oos_hal::dho::seq::window(&d, &p);
    assert!(oos_hal::dho::seq::frame_bytes(&d, &p) <= crate::board::policy::deep::MAX_BYTES);
    assert!(n > 1_000_000 && start < p.pre && start + n > p.pre && start + n <= p.memsel, "{start} + {n}");
    // centred on the record (within a read's rounding)
    assert!((2 * start + n).abs_diff(p.memsel) <= 16, "{start} + {n} of {}", p.memsel);
}

// Break it catches: arming ahead back off by default (verified on the unit as on, 2026-11-27), or on with
// `acq.prearm = off` or OOS_PREARM=0
#[test]
fn arming_ahead_is_on_unless_it_is_switched_off() {
    use crate::sysconf::fork_text_of as both;
    // the rule of the switch the loop reads (`PREARM_ON`), not a copy of it
    let on = |env, conf| super::plan::PREARM_ON.of(env, &both(conf, ""));
    assert_eq!(on(None, ""), Some(true), "on by default");
    assert_eq!(on(None, "acq.prearm = off\n"), Some(false), "off in system.conf");
    assert_eq!(on(Some("0"), ""), Some(false), "off with OOS_PREARM=0");
    assert_eq!(on(Some("1"), "acq.prearm = off\n"), Some(true), "the variable wins");
}
