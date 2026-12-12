// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! Tests of `:MEASure`, `:CURSor` and the eye page's figures (scpi/measure.rs, scpi/cursor.rs, scpi/analysis.rs). A
//! test of a new command of these goes here; its query also goes into ui/tests/scpi.txt, its line into docs/scpi.md
//! (AGENTS.md).

use super::*;

#[test]
fn selected_catalog_rows_are_exported_and_setup_clear_accepts_an_empty_catalog() {
    let (mut s, mut ui, cv) = session();
    for amplitude in [2.0, 0.5] {
        let mut csv = String::from("Time (s),Volts\n");
        for i in 0..1000 {
            csv.push_str(&format!(
                "{:.12e},{}\n",
                i as f64 * 1e-6,
                amplitude * (i as f64 * std::f64::consts::TAU / 20.0).sin()
            ));
        }
        ui.load_waveform_auto(csv.as_bytes(), "power.csv").unwrap();
    }
    ui.set_offline(true);
    ui.m.meas_full_record = true;
    ui.m.meas.clear();
    ui.m.meas2.clear();
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:SET cat = 90:R1:R2:3:4;:SYST:ERR?"), "0,\"No error\"");
    let end = std::time::Instant::now() + Duration::from_secs(10);
    let answer = loop {
        let answer = line(&mut s, &mut ui, &cv, ":MEAS:STRIP?");
        let value = answer.rsplit(',').next().unwrap().parse::<f64>().unwrap();
        if value.abs() < 1e30 {
            assert!((value - 0.5).abs() < 0.01, "{answer}");
            break answer;
        }
        assert!(std::time::Instant::now() < end, "{answer}");
        ui.step(0.0);
        std::thread::sleep(Duration::from_millis(1));
    };
    assert!(answer.starts_with("CAT90,R1,R2,CHAN3,CHAN4,"), "{answer}");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:READOUT?"), answer);
    assert_eq!(captures(&ui), 0.0, "SCPI row exports are not acquisitions");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:SET cat = ;:SYST:ERR?"), "0,\"No error\"");
    assert!(ui.m.cat.is_empty());
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:STRIP?"), "");
}

#[test]
fn strip_and_readout_export_the_configured_row_levels_and_physical_time() {
    let (mut s, mut ui, cv) = session();
    let mut csv = String::from("Time (s),Volts\n");
    for i in 0..800 {
        let k = i % 400;
        let v = match k {
            0..=99 => -0.5,
            100..=199 => -0.5 + (k - 100) as f64 / 99.0,
            200..=299 => 0.5,
            _ => 0.5 - (k - 300) as f64 / 99.0,
        };
        csv.push_str(&format!("{:.12e},{v}\n", 0.001 + i as f64 * 1e-9));
    }
    ui.load_waveform_bytes(csv.as_bytes(), "row-levels.csv").unwrap();
    ui.m.run = RunState::Stop;
    ui.m.meas_full_record = true;
    let id = WaveId::Ref(0);
    ui.m.meas = vec![(Meas::Rise, id), (Meas::TVmax, id)];
    ui.m.meas2.clear();
    ui.set_meas_refs(0, 0.2, 0.8);
    ui.set_meas_refs(1, 0.2, 0.8);
    let shared = ui.meas_at(id, Meas::Rise);
    let own = ui.fact_meas(Meas::Rise, id);
    assert!(own < shared * 0.85, "row {own}, shared {shared}");
    let time = ui.fact_meas(Meas::TVmax, id);
    assert!((time - (0.001 + 199e-9)).abs() < 1e-13, "{time}");
    let expected = format!("{},R1,{};{},R1,{}", meas_token(Meas::Rise), e(own), meas_token(Meas::TVmax), e(time));
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:STRIP?"), expected);
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:READOUT?"), expected);
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
    assert_eq!(captures(&ui), 0.0);
}

#[test]
fn measurement_gating_screen_tracks_pan_while_none_measures_the_full_record() {
    let (mut s, mut ui, cv) = session();
    ui.set_offline(true);
    let mut csv = String::from("Time (s),Volts\n");
    for index in 0..4000 {
        let amplitude = if index < 2000 { 0.25 } else { 0.75 };
        let value = if index % 40 < 20 { -amplitude } else { amplitude };
        csv.push_str(&format!("{},{}\n", index as f64 * 1e-9, value));
    }
    ui.load_waveform_bytes(csv.as_bytes(), "gate-regions.csv").unwrap();
    line(&mut s, &mut ui, &cv, ":TIM:SCAL 1e-8;:TIM:OFFS 1e-6;:MEAS:GAT SCREEN");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:GATING?"), "SCREEN");
    let vpp = |s: &mut Scpi, ui: &mut Ui| line(s, ui, &cv, ":MEAS:ITEM? VPP,R1").parse::<f64>().unwrap();
    let first = vpp(&mut s, &mut ui);
    assert!(
        (first - 0.5).abs() < 1e-6,
        "first screen Vpp {first}, timebase {:?}, delay {}, zoom {}, state {}",
        ui.m.time_per_div(),
        ui.m.delay,
        ui.m.zoom,
        ui.workflow_state()
    );
    line(&mut s, &mut ui, &cv, ":TIM:OFFS 3e-6");
    assert!((vpp(&mut s, &mut ui) - 1.5).abs() < 1e-6, "SCREEN follows the stopped viewport");

    line(&mut s, &mut ui, &cv, ":MEAS:GATING NONE");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:GAT?"), "NONE");
    assert!((vpp(&mut s, &mut ui) - 1.5).abs() < 1e-6);
    line(&mut s, &mut ui, &cv, ":TIM:OFFS 1e-6");
    assert!((vpp(&mut s, &mut ui) - 1.5).abs() < 1e-6, "NONE keeps the full record while panning");

    line(&mut s, &mut ui, &cv, ":MEAS:GAT SCREEN");
    assert!((vpp(&mut s, &mut ui) - 0.5).abs() < 1e-6, "restoring SCREEN recomputes the stopped gate");
    assert_eq!((ui.m.run, captures(&ui)), (RunState::Stop, 0.0), "gate changes and pan must not acquire");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");

    line(&mut s, &mut ui, &cv, ":MEAS:GAT unsupported");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:GAT?"), "SCREEN");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-224,"));
}

#[test]
fn a_remote_eye_view_analyzes_a_stopped_reference_without_another_capture() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, ":SIM:PRES \"USB 2.0 HS\";:SIM:PLAY ON;:STOP");
    let acquired = captures(&ui);
    line(&mut s, &mut ui, &cv, ":VIEW EYE");
    let unit_interval: f64 = line(&mut s, &mut ui, &cv, ":EYE:ITEM? UI").parse().unwrap();
    assert!((unit_interval * 480e6 - 1.0).abs() < 0.02, "UI {unit_interval}");
    let edges: f64 = line(&mut s, &mut ui, &cv, ":EYE:ITEM? EDGES").parse().unwrap();
    assert!(edges > 1000.0, "Eye needs the full reference, got {edges} edges");
    assert_eq!(captures(&ui), acquired, "opening Eye must not acquire another window");
    assert_eq!(ui.m.run, RunState::Stop);

    let source = ui.m.eye_src;
    let before = line(&mut s, &mut ui, &cv, ":EYE:ITEM? UI");
    for (src, clock) in [(WaveId::Ref(3), None), (source, Some(WaveId::Ref(3)))] {
        ui.m.eye_src = src;
        ui.m.eye_b = clock;
        line(&mut s, &mut ui, &cv, ":VIEW EYE");
        assert_eq!(line(&mut s, &mut ui, &cv, ":EYE:ITEM? UI"), "9.9E37");
        let readout = line(&mut s, &mut ui, &cv, ":MEAS:READOUT?");
        for name in crate::ui::EYE_ITEMS {
            assert!(readout.split(';').any(|part| part == format!("{},9.9E37", name.to_ascii_uppercase())));
        }
        ui.m.eye_src = source;
        ui.m.eye_b = None;
        line(&mut s, &mut ui, &cv, ":VIEW EYE");
        assert_eq!(line(&mut s, &mut ui, &cv, ":EYE:ITEM? UI"), before);
        let readout = line(&mut s, &mut ui, &cv, ":MEAS:READOUT?");
        assert!(readout.split(';').any(|part| part == format!("UI,{before}")));
    }
}

#[test]
fn stopped_eye_readings_follow_channel_display_without_reopening_eye() {
    for (channel, clock) in [(1, None), (2, Some(WaveId::Ch(1)))] {
        let (mut s, mut ui, cv) = session();
        line(&mut s, &mut ui, &cv, ":CHAN2:DISP ON");
        for _ in 0..20 {
            ui.step(0.02);
        }
        ui.m.eye_src = WaveId::Ch(0);
        ui.m.eye_b = clock;
        line(&mut s, &mut ui, &cv, ":VIEW EYE;:STOP");
        for _ in 0..20 {
            ui.step(0.02);
        }
        let before = line(&mut s, &mut ui, &cv, ":EYE:ITEM? UI");
        assert_ne!(before, "9.9E37");
        let acquired = captures(&ui);
        line(&mut s, &mut ui, &cv, &format!(":CHAN{channel}:DISP OFF"));
        assert_eq!(line(&mut s, &mut ui, &cv, ":EYE:ITEM? UI"), "9.9E37");
        ui.step(0.02);
        let readout = line(&mut s, &mut ui, &cv, ":MEAS:READOUT?");
        for name in crate::ui::EYE_ITEMS {
            assert!(readout.split(';').any(|part| part == format!("{},9.9E37", name.to_ascii_uppercase())));
        }
        line(&mut s, &mut ui, &cv, &format!(":CHAN{channel}:DISP ON"));
        assert_eq!(line(&mut s, &mut ui, &cv, ":EYE:ITEM? UI"), before);
        ui.step(0.02);
        let readout = line(&mut s, &mut ui, &cv, ":MEAS:READOUT?");
        assert!(readout.split(';').any(|part| part == format!("UI,{before}")));
        assert_eq!(captures(&ui), acquired);
    }
}

// Break it catches (seen on a unit, 2026-11-17): after *RST the read-out was still on the channel, RAW and WORD
// of before, a note of the old set-up still hung on the screen and a closed zoom kept its vertical factor. A new
// set-up is in the Default layout with the stock bars, whatever the screen was before.
#[test]
fn a_reset_puts_the_read_out_back_and_starts_in_the_default_layout() {
    let (mut s, mut ui, cv) = session();
    (ui.m.layout, ui.m.bar_compact) = (Layout::Studio, true);
    line(&mut s, &mut ui, &cv, "*CLS;:CHAN2:DISP ON;:WAV:SOUR CHAN2;:WAV:MODE RAW;:WAV:FORM WORD;:WAV:STAR 10;:WAV:STOP 20;:CALL:ADD CHAN2,0,\"old\";:TIM:DEL:VZO 4;*ESE 32");
    line(&mut s, &mut ui, &cv, "*RST");
    assert_eq!(line(&mut s, &mut ui, &cv, ":WAV:SOUR?;:WAV:MODE?;:WAV:FORM?;:WAV:STAR?"), "CHAN1;NORM;BYTE;1");
    assert_eq!(line(&mut s, &mut ui, &cv, ":CALL:COUN?;:TIM:DEL:VZO?;*ESE?"), "0;1.000000E+00;32", "notes and zoom go, the enable register stays (IEEE 488.2)");
    assert!(ui.m.layout == Layout::Default && !ui.m.compact(), "the stock bars");
    // a notice on the screen does not swallow the reset, and stays for the person it is for (on a unit a *RST
    // closed the notice of an update and reset nothing)
    ui.dialog = Some(vec!["Update".into(), "Tap to close".into()]);
    line(&mut s, &mut ui, &cv, ":TIM:SCAL 1e-6;*RST");
    assert_eq!(line(&mut s, &mut ui, &cv, ":TIM:SCAL?"), "2.000000E-04");
    assert!(ui.dialog.is_some(), "the notice stays");
    ui.dialog = None;
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
}

// Break it catches (seen on a unit, 2026-11-18): a threshold preset was only taken by its whole name, where the
// table of the commands names `TTL` and `CMOS`; the threshold and the preamble of the logic record were written
// as `1.4e0` and `8e-6`, not as every other number.
#[test]
fn a_logic_threshold_preset_by_the_beginning_of_its_name() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, "*CLS;:LA:STAT ON;:LA:POD1:PRES ECL;:LA:POD2:PRES lvcmos_1.8");
    assert_eq!(line(&mut s, &mut ui, &cv, ":LA:POD1:PRES?;:LA:POD2:PRES?;:SYST:ERR?"), "ECL_-1.3_V;LVCMOS_1.8_V:_0.9_V;0,\"No error\"");
    assert_eq!(line(&mut s, &mut ui, &cv, ":LA:POD1:THR?;:LA:POD2:THR?"), "-1.300000E+00;9.000000E-01");
    line(&mut s, &mut ui, &cv, ":LA:POD1:PRES CMOS_5_V:_2.5_V;:LA:POD2:PRES CMOS");
    assert_eq!(line(&mut s, &mut ui, &cv, ":LA:POD1:PRES?;:LA:POD2:PRES?"), "CMOS_5_V:_2.5_V;LVCMOS_1.8_V:_0.9_V", "two names begin with CMOS");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-224,"));
}

// Break it catches: a set-up (and so a session) did not hold the generator, a recall put it back to 1 kHz (seen on
// a unit, 2026-11-18); and a recall that switches an output on, which it must never do.
#[test]
fn a_setup_holds_the_generator_but_never_switches_its_output_on() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, "*CLS;:SOUR:FUNC SQU;:SOUR:FREQ 12345;:SOUR:VOLT 0.5;:SOUR:VOLT:OFFS 0.1;:SOUR:FUNC:SQU:DUTY 30;:SOUR:OUTP ON");
    let before = line(&mut s, &mut ui, &cv, ":SOUR:FUNC?;:SOUR:FREQ?;:SOUR:VOLT?;:SOUR:VOLT:OFFS?;:SOUR:FUNC:SQU:DUTY?");
    let text = ui.setup_text_full();
    assert!(text.lines().any(|l| l.starts_with("gen = Square 12345 ")), "{:?}", text.lines().filter(|l| l.starts_with("gen")).collect::<Vec<_>>());
    assert!(!text.contains("afg_on") && !text.to_ascii_lowercase().contains("output"), "the output state is not in a set-up");
    line(&mut s, &mut ui, &cv, "*RST");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SOUR:FREQ?;:SOUR:OUTP?"), "1.000000E+03;0");
    line(&mut s, &mut ui, &cv, ":SOUR:OUTP ON");
    ui.apply_setup_text(&text).unwrap();
    assert_eq!(line(&mut s, &mut ui, &cv, ":SOUR:FUNC?;:SOUR:FREQ?;:SOUR:VOLT?;:SOUR:VOLT:OFFS?;:SOUR:FUNC:SQU:DUTY?"), before);
    assert_eq!(line(&mut s, &mut ui, &cv, ":SOUR:OUTP?"), "0", "a recall leaves the output off, also one that was on");
    // a set-up of before the keys leaves the generator at its defaults, and a bad line is an error, not a guess
    let old: String = text.lines().filter(|l| !l.starts_with("gen")).map(|l| format!("{l}
")).collect();
    ui.apply_setup_text(&old).unwrap();
    assert_eq!(line(&mut s, &mut ui, &cv, ":SOUR:FREQ?"), "1.000000E+03");
    assert!(crate::store::set(&mut ui.m, "gen", "Arb 1000 1 0 50 50").is_err() && crate::store::set(&mut ui.m, "gen", "Sine 1e3").is_err());
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
}

// Break it catches: :TRIGger:ZONE<n>:SOURce set and answered the source of the trigger, so a zone stayed on the
// channel it had and a "must intersect" zone on a channel that is off refused every record (seen on a unit,
// 2026-11-17: zone on CH3, the signal on CH2, no record in any box).
#[test]
fn the_source_of_a_zone_is_not_the_source_of_the_trigger() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, "*CLS;:TRIG:EDGE:SOUR CHAN1;:TRIG:ZONE1:SOUR CHAN3;:TRIG:ZONE2:SOUR CHAN2");
    assert_eq!(line(&mut s, &mut ui, &cv, ":TRIG:EDGE:SOUR?;:TRIG:ZONE1:SOUR?;:TRIG:ZONE2:SOUR?"), "CHAN1;CHAN3;CHAN2");
    assert_eq!((ui.m.trig_src, ui.m.zones[0].src, ui.m.zones[1].src), (0, 2, 1));
    line(&mut s, &mut ui, &cv, ":TRIG:EDGE:SOUR CHAN4");
    assert_eq!(line(&mut s, &mut ui, &cv, ":TRIG:ZONE1:SOUR?;:SYST:ERR?"), "CHAN3;0,\"No error\"");
}

// Break it catches (all seen on a unit, 2026-11-17): :RUN after :SINGle left Normal sweep for Auto; the status
// commands a VISA or IVI driver sends at open were undefined headers; :REFerence:COLor RED was read as a slot.
#[test]
fn run_after_single_keeps_the_sweep_and_the_ieee_status_commands_answer() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, ":TRIG:SWE NORM;:SING");
    assert_eq!(line(&mut s, &mut ui, &cv, ":TRIG:SWE?"), "SING");
    line(&mut s, &mut ui, &cv, ":RUN");
    assert_eq!(line(&mut s, &mut ui, &cv, ":TRIG:SWE?"), "NORM");
    line(&mut s, &mut ui, &cv, ":TRIG:SWE AUTO;:TRIG:SWE SING;:RUN");
    assert_eq!(line(&mut s, &mut ui, &cv, ":TRIG:SWE?"), "AUTO");
    // the front panel: Single, then Run/Stop twice (stop, run)
    ui.m.trig_mode = TrigMode::Normal;
    ui.key(crate::ui::key::SINGLE);
    ui.m.run = RunState::Stop;
    ui.key(crate::ui::key::RUNSTOP);
    assert_eq!((ui.m.run, ui.m.trig_mode), (RunState::Run, TrigMode::Normal));

    line(&mut s, &mut ui, &cv, "*CLS");
    assert_eq!(line(&mut s, &mut ui, &cv, "*STB?;*ESE?;*SRE?;*PSC?;*TST?;*OPT?"), format!("0;0;0;1;0;{}", crate::scpi::dispatch::options_text()));
    line(&mut s, &mut ui, &cv, "*ESE 32;*SRE 36;*PSC 0;*WAI");
    assert_eq!(line(&mut s, &mut ui, &cv, "*ESE?;*SRE?;*PSC?"), "32;36;0");
    line(&mut s, &mut ui, &cv, ":NOSUCH:HEADER 1");
    assert_eq!(line(&mut s, &mut ui, &cv, "*STB?"), "100", "error queue, event summary and master summary");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR:NEXT?").starts_with("-113,"));
    assert_eq!(line(&mut s, &mut ui, &cv, "*STB?"), "96", "the queue is empty, the event bit stays until *ESR?");
    assert_eq!(line(&mut s, &mut ui, &cv, "*ESR?;*STB?"), "32;0");
    line(&mut s, &mut ui, &cv, "*ESE 256");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-224,"));
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:VERS?"), "1999.0");
    line(&mut s, &mut ui, &cv, "*CLS;*TRG");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
}

#[test]
fn a_reference_colour_by_name_and_a_track_cursor_y() {
    let (mut s, mut ui, cv) = reference_session();
    line(&mut s, &mut ui, &cv, "*CLS;:REF:CURR 1;:REF:COL RED");
    assert_eq!(line(&mut s, &mut ui, &cv, ":REF:COL?;:SYST:ERR?"), "RED;0,\"No error\"");
    line(&mut s, &mut ui, &cv, ":REF:COL 1,BLUE;:REF:COL R99,RED");
    assert_eq!(line(&mut s, &mut ui, &cv, ":REF:COL? 1"), "BLUE");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-224,"), "a slot that does not exist is still refused");
    line(&mut s, &mut ui, &cv, "*CLS;:CURS:MODE TRAC;:CURS:TRAC:SOUR1 R1;:CURS:TRAC:CAX 0");
    let (y, value) = (line(&mut s, &mut ui, &cv, ":CURS:TRAC:CAY?"), line(&mut s, &mut ui, &cv, ":CURS:TRAC:AYV?"));
    assert_eq!(y, value);
    assert_ne!(y, "9.9E37");
}

/// `:MEASure:ITEM <item>,MATH1` adds a row of the table like any other (the query form already read MATH1): the row
/// reads the reference slot that holds a copy of the math result, and `:MEASure:STRip?` lists it with a value.
#[test]
fn a_measurement_can_be_added_on_a_math_channel() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, ":CHAN1:DISP ON;:CHAN2:DISP ON");
    ui.step(0.05);
    line(&mut s, &mut ui, &cv, ":STOP;*CLS;:MATH1:DISP ON;:MATH1:OPER ADD;:MATH1:SOUR1 CHAN1;:MATH1:SOUR2 CHAN1");
    line(&mut s, &mut ui, &cv, ":MEAS:CLEar;:MEAS:ITEM VPP,MATH1");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
    let strip = line(&mut s, &mut ui, &cv, ":MEAS:STRip?");
    assert!(strip.contains("VPP"), "the row is in the table: {strip}");
    // an operator that is off has no result to copy: refused with a reason
    line(&mut s, &mut ui, &cv, ":MATH1:DISP OFF;*CLS;:MEAS:ITEM VRMS,MATH1");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-221,"));
}

/// The reference copy that a measurement on MATH1 reads stays hidden: shown, it drew an R1 nobody asked for and made
/// Studio offer SIM. The row still has its value, and a copy the user already shows stays shown.
#[test]
fn the_math_copy_of_a_measurement_is_not_shown_and_does_not_offer_sim() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, ":DISP:LAY STUDIO;:CHAN1:DISP ON;:CHAN2:DISP ON");
    ui.step(0.05);
    line(&mut s, &mut ui, &cv, ":STOP;*CLS;:MATH1:DISP ON;:MATH1:OPER SUBT;:MATH1:SOUR1 CHAN1;:MATH1:SOUR2 CHAN2");
    line(&mut s, &mut ui, &cv, ":MEAS:CLEar;:MEAS:SLOT1 VPP,MATH1");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
    // Studio prunes the rows of a hidden reference at the start of each drawn frame
    let mut screen = Canvas::new(crate::ui::W, crate::ui::H);
    for _ in 0..6 {
        ui.step(0.05);
        ui.render(&mut screen);
    }
    let slot = ui.ref_math_held(0).expect("the copy exists");
    assert_eq!(line(&mut s, &mut ui, &cv, &format!(":REF:SHOW? {}", slot + 1)), "0", "hidden");
    assert!(ui.sim_shown_refs().is_empty(), "so SIM has nothing to play");
    let v: f64 = line(&mut s, &mut ui, &cv, ":MEAS:SLOT1?").parse().unwrap();
    assert!(v < 1e30, "the row reads the hidden copy: {v}");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT1:ITEM?"), "VPP,MATH1", "it reads back as it was added");
    assert!(line(&mut s, &mut ui, &cv, ":MEAS:STRip?").contains("VPP,MATH1,"), "also in the strip");
    assert_eq!(line(&mut s, &mut ui, &cv, ":DISP:LAY?"), "STUDIO");
    // the copy follows the math result: it was 78.7 mV on the unit while its sources had moved on
    let before = v;
    line(&mut s, &mut ui, &cv, ":MATH1:SOUR2 CHAN1");
    for _ in 0..6 {
        ui.step(0.05);
        ui.render(&mut screen);
    }
    let after: f64 = line(&mut s, &mut ui, &cv, ":MEAS:SLOT1?").parse().unwrap();
    assert!(before > 1e-3 && after < before * 0.01, "CH1-CH1 is flat: {before} then {after}");
    line(&mut s, &mut ui, &cv, ":MATH1:SOUR2 CHAN2");
    // shown by the user, it stays shown when another measurement reads it
    line(&mut s, &mut ui, &cv, &format!(":REF:SHOW {},ON", slot + 1));
    line(&mut s, &mut ui, &cv, ":MEAS:SLOT2 VRMS,MATH1");
    assert_eq!(line(&mut s, &mut ui, &cv, &format!(":REF:SHOW? {}", slot + 1)), "1", "a copy the user shows stays shown");
}

/// `:MEASure:STATistic:ITEM? <field>,<item>,MATH1` reads the statistics of the row on the math copy (it was
/// `-224` and 9.9E37); with no row it says so (`-221`) instead of 9.9E37.
#[test]
fn statistics_of_a_math_source_read_its_row_and_say_when_there_is_none() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, ":CHAN1:DISP ON;:CHAN2:DISP ON");
    ui.step(0.05);
    line(&mut s, &mut ui, &cv, ":STOP;*CLS;:MATH1:DISP ON;:MATH1:OPER ADD;:MATH1:SOUR1 CHAN1;:MATH1:SOUR2 CHAN1");
    line(&mut s, &mut ui, &cv, ":MEAS:CLEar;*CLS");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:STAT:ITEM? AVERages,VPP,MATH1"), "9.9E37");
    let err = line(&mut s, &mut ui, &cv, ":SYST:ERR?");
    assert!(err.starts_with("-221,") && err.contains(":MEASure:ITEM VPP,MATH1"), "no row: {err}");
    line(&mut s, &mut ui, &cv, ":MEAS:ITEM VPP,MATH1;*CLS");
    for _ in 0..3 {
        ui.step(0.05);
    }
    let cur: f64 = line(&mut s, &mut ui, &cv, ":MEAS:STAT:ITEM? CURRent,VPP,MATH1").parse().unwrap();
    assert!(cur > 0.0 && cur < 1e30, "{cur}");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"", "the row on the math copy keeps statistics");
    // a measurement of a channel with no row is not 9.9E37 either
    line(&mut s, &mut ui, &cv, ":MEAS:CLEar;*CLS");
    line(&mut s, &mut ui, &cv, ":MEAS:STAT:ITEM? MAXimum,VRMS,CHAN2");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-221,"));
}

#[test]
fn a_math_channel_is_read_and_measured() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, ":CHAN1:DISP ON;:CHAN2:DISP ON");
    ui.step(0.05);
    line(&mut s, &mut ui, &cv, ":STOP;*CLS;:MATH1:DISP ON;:MATH1:OPER ADD;:MATH1:SOUR1 CHAN1;:MATH1:SOUR2 CHAN1");
    line(&mut s, &mut ui, &cv, ":WAV:SOUR MATH1;:WAV:MODE NORM;:WAV:FORM ASC");
    assert_eq!(line(&mut s, &mut ui, &cv, ":WAV:SOUR?"), "MATH1");
    let points: usize = line(&mut s, &mut ui, &cv, ":WAV:POIN?").parse().unwrap();
    assert!(points > 100, "{points}");
    let data = s.exec_line(&mut ui, &cv, ":WAV:DATA?");
    let sum: Vec<f64> = std::str::from_utf8(&data[11..]).unwrap().split(',').map(|v| v.parse().unwrap()).collect();
    assert_eq!(sum.len(), points);
    line(&mut s, &mut ui, &cv, ":WAV:SOUR CHAN1");
    let data = s.exec_line(&mut ui, &cv, ":WAV:DATA?");
    let one: Vec<f64> = std::str::from_utf8(&data[11..]).unwrap().split(',').map(|v| v.parse().unwrap()).collect();
    assert_eq!(one.len(), sum.len());
    assert!(one.iter().zip(&sum).all(|(a, b)| (2.0 * a - b).abs() < 1e-4), "CH1 + CH1 is twice CH1");
    let (math, chan): (f64, f64) = (line(&mut s, &mut ui, &cv, ":MEAS:ITEM? VPP,MATH1").parse().unwrap(), line(&mut s, &mut ui, &cv, ":MEAS:ITEM? VPP,CHAN1").parse().unwrap());
    assert!(chan > 0.0 && (math / chan - 2.0).abs() < 0.05, "{math} {chan}");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
    // an FFT is a spectrum, not a record in time: no points, and no stale ones of the channel
    line(&mut s, &mut ui, &cv, ":MATH1:OPER FFT;:WAV:SOUR MATH1");
    assert_eq!(line(&mut s, &mut ui, &cv, ":WAV:POIN?"), "0");
    // a stop beyond the record reads back as its last point; a channel that is off has no record to read
    line(&mut s, &mut ui, &cv, ":WAV:SOUR CHAN1;:WAV:STAR 1;:WAV:STOP 99999999");
    assert_eq!(line(&mut s, &mut ui, &cv, ":WAV:STOP?"), points.to_string());
    line(&mut s, &mut ui, &cv, "*CLS;:CHAN3:DISP OFF;:WAV:SOUR CHAN3");
    assert!(line(&mut s, &mut ui, &cv, ":WAV:DATA?").starts_with("-221,"));
    // switched off after the stop, a channel still has its samples of the record shown; running, it has none
    line(&mut s, &mut ui, &cv, "*CLS;:CHAN2:DISP OFF;:WAV:SOUR CHAN2");
    assert!(s.exec_line(&mut ui, &cv, ":WAV:DATA?").starts_with(b"#9"), "CH2 was on when the record was taken");
    line(&mut s, &mut ui, &cv, ":RUN");
    ui.step(0.05);
    assert!(line(&mut s, &mut ui, &cv, ":WAV:DATA?").starts_with("-221,"));
}

/// The bench report of a FlexRay run: a 100 kpt memory read in pages of 25 kpts, in every mode and format, running and
/// stopped. NORMal and MAXimum (running) answer the screen record, RAW the whole memory; no combination stays silent.
/// The body runs on its own thread and the test waits a fixed time for it, so a hang fails instead of stalling the
/// suite, and a slow machine does not change the result.
#[test]
fn a_paged_read_of_a_100_kpt_memory_answers_in_every_mode_and_format() {
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (mut s, mut ui, cv) = session();
        line(&mut s, &mut ui, &cv, ":CHAN1:DISP ON;:ACQ:MDEP 100k");
        let mut seen = Vec::new();
        for state in [":RUN", ":STOP"] {
            line(&mut s, &mut ui, &cv, state);
            // the record of the 100 kpt memory comes after a few steps; counted in steps, not in time
            line(&mut s, &mut ui, &cv, ":WAV:SOUR CHAN1;:WAV:MODE RAW;:WAV:STAR 1;:WAV:STOP 100000");
            let mut steps = 0;
            while line(&mut s, &mut ui, &cv, ":WAV:POIN?") != "100000" && steps < 2000 {
                ui.step(0.05);
                std::thread::sleep(Duration::from_millis(1));
                steps += 1;
            }
            for mode in ["NORM", "MAX", "RAW"] {
                for (format, width) in [("BYTE", 1), ("WORD", 2), ("ASC", 0)] {
                    line(&mut s, &mut ui, &cv, &format!("*CLS;:WAV:SOUR CHAN1;:WAV:MODE {mode};:WAV:FORM {format}"));
                    line(&mut s, &mut ui, &cv, ":WAV:STAR 1;:WAV:STOP 100000");
                    let points: usize = line(&mut s, &mut ui, &cv, ":WAV:POIN?").parse().unwrap();
                    let (mut total, mut start) = (0, 1);
                    while start <= points {
                        let stop = (start + 24_999).min(points);
                        line(&mut s, &mut ui, &cv, &format!(":WAV:STAR {start};:WAV:STOP {stop}"));
                        let block = s.exec_line(&mut ui, &cv, ":WAV:DATA?");
                        assert!(block.starts_with(b"#9"), "{state} {mode} {format}: {:?}", String::from_utf8_lossy(&block));
                        let length: usize = std::str::from_utf8(&block[2..11]).unwrap().parse().unwrap();
                        assert_eq!(block.len(), 11 + length, "{state} {mode} {format}");
                        total += if width == 0 { block[11..].split(|&b| b == b',').count() } else { length / width };
                        start = stop + 1;
                    }
                    assert_eq!(total, points, "{state} {mode} {format}");
                    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"", "{state} {mode} {format}");
                    seen.push((state, mode, points));
                }
            }
        }
        let _ = done.send(seen);
    });
    let seen = wait.recv_timeout(Duration::from_secs(120)).expect("a paged read did not answer");
    for (state, mode, points) in seen {
        if mode == "RAW" || (mode == "MAX" && state == ":STOP") {
            assert_eq!(points, 100_000, "{state} {mode}: the memory");
        } else {
            assert!(points < 100_000, "{state} {mode}: the screen record");
        }
    }
}

#[test]
fn saved_files_are_listed_fetched_and_deleted_and_the_memory_is_saved() {
    let dir = std::env::temp_dir().join(format!("oos-mmem-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut s, mut ui, cv) = session();
    ui.files.dir = dir.clone();
    ui.step(0.05);
    line(&mut s, &mut ui, &cv, ":STOP;*CLS;:SAVE:DEST DESK;:SAVE:WAV \"a.csv\";:SAVE:MEM:WAV \"m.bin\";:SAVE:MEM:WAV \"m.csv\"");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
    // a reference exported under a name is loaded by that name (it lies in the save folder, and the load looked
    // beside the setups only: -256 on a unit, 2026-11-18)
    line(&mut s, &mut ui, &cv, ":REF:CURR 1;:REF:SOUR 1,CHAN1;:REF:SAVE;:REF:EXP \"r-export.csv\";:REF:CURR 2;:REF:LOAD \"r-export.csv\"");
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
    line(&mut s, &mut ui, &cv, ":WAV:SOUR R2");
    assert!(line(&mut s, &mut ui, &cv, ":WAV:POIN?").parse::<usize>().unwrap() > 100);
    line(&mut s, &mut ui, &cv, ":WAV:SOUR CHAN1;:REF:CLE;:MMEM:DEL \"r-export.csv\"");
    let catalog = line(&mut s, &mut ui, &cv, ":MMEM:CAT?");
    let size = std::fs::metadata(dir.join("a.csv")).unwrap().len();
    assert!(catalog.contains(&format!("\"a.csv,,{size}\"")) && catalog.contains("\"m.bin,,") && catalog.contains("\"m.csv,,"), "{catalog}");
    let data = s.exec_line(&mut ui, &cv, ":MMEM:DATA? \"a.csv\"");
    assert_eq!(&data[..11], format!("#9{size:09}").as_bytes());
    assert_eq!(&data[11..], std::fs::read(dir.join("a.csv")).unwrap());
    assert!(std::fs::read(dir.join("m.bin")).unwrap().starts_with(b"OOSW"));
    // only plain names of the save folder: no way up or out of it
    for name in ["../a.csv", "/etc/passwd", "sub/a.csv", "..", "", "C:a.csv", "a.csv:x"] {
        line(&mut s, &mut ui, &cv, "*CLS");
        let reply = line(&mut s, &mut ui, &cv, &format!(":MMEM:DATA? \"{name}\""));
        assert!(reply.starts_with("-224,"), "{name}: {reply}");
    }
    assert!(line(&mut s, &mut ui, &cv, ":MMEM:DATA? \"none.csv\"").starts_with("-256,"));
    line(&mut s, &mut ui, &cv, "*CLS;:MMEM:DEL \"a.csv\"");
    assert!(!dir.join("a.csv").exists() && dir.join("m.bin").exists());
    line(&mut s, &mut ui, &cv, ":MMEM:DEL \"a.csv\"");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-256,"));
    line(&mut s, &mut ui, &cv, ":LOAD:SET \"none.txt\"");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-256,"), "a setup file that is not there");
    // a save that cannot be written is an error of the command, not only a note on the screen
    line(&mut s, &mut ui, &cv, "*CLS;:SAVE:MEM:WAV \"m.bin/under-a-file.bin\"");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-250,"), "a path under a file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cursors_and_a_readout_round_trip() {
    let (mut s, mut ui, cv) = reference_session();
    line(&mut s, &mut ui, &cv, ":TIM:MAIN:SCAL 1e-6;:TIM:MAIN:OFFS 0;:REF:VSC 1,1;:REF:VOFF 1,0");
    line(
        &mut s,
        &mut ui,
        &cv,
        ":CURS:MODE MAN;:CURS:MAN:TYPE TIME;:CURS:MAN:SOUR R1;:CURS:MAN:CAX 0;:CURS:MAN:CBX 1e-6",
    );
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:MODE?;:CURS:MAN:TYPE?;:CURS:MAN:SOUR?"), "MAN;TIME;R1");
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:MAN:CAX?"), "0.000000E+00");
    let dx: f64 = line(&mut s, &mut ui, &cv, ":CURS:MAN:XDEL?").parse().unwrap();
    let inv: f64 = line(&mut s, &mut ui, &cv, ":CURS:MAN:IXD?").parse().unwrap();
    assert!((dx - 1e-6).abs() < 1e-9, "{dx}");
    assert!((inv - 1e6).abs() < 1.0, "{inv}");

    line(&mut s, &mut ui, &cv, ":CURS:MAN:TYPE AMPL;:CURS:MAN:CAY 0.5;:CURS:MAN:CBY -0.5");
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:MODE?;:CURS:MAN:TYPE?"), "MAN;AMPL");
    let ay: f64 = line(&mut s, &mut ui, &cv, ":CURS:MAN:AYV?").parse().unwrap();
    let dy: f64 = line(&mut s, &mut ui, &cv, ":CURS:MAN:YDEL?").parse().unwrap();
    assert!((ay - 0.5).abs() < 1e-4, "{ay}");
    assert!((dy + 1.0).abs() < 1e-3, "{dy}");

    line(&mut s, &mut ui, &cv, ":CURS:MODE XY;:CURS:XY:AX 1e-6;:CURS:XY:AY 0.25");
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:MODE?"), "XY");
    let ax: f64 = line(&mut s, &mut ui, &cv, ":CURS:XY:AX?").parse().unwrap();
    let y: f64 = line(&mut s, &mut ui, &cv, ":CURS:XY:AY?").parse().unwrap();
    assert!((ax - 1e-6).abs() < 1e-9 && (y - 0.25).abs() < 1e-4, "{ax} {y}");
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:MODE OFF;:CURS:MAN:XDEL?"), "9.9E37");

    line(&mut s, &mut ui, &cv, ":MEAS:CLE;:MEAS:SOUR R1;:MEAS:ITEM VPP;:MEAS:ITEM RRDELAY,CHAN1,CHAN2");
    let strip = line(&mut s, &mut ui, &cv, ":MEAS:STR?");
    assert!(strip.contains("VPP,R1,"), "{strip}");
    assert!(strip.contains("RRDELAY,CHAN1,CHAN2,"), "{strip}");
    let vpp: f64 = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? VPP").parse().unwrap();
    assert!((vpp - 1.0).abs() < 1e-3, "the saved square is 1 Vpp, got {vpp}");
    line(&mut s, &mut ui, &cv, ":MEAS:CLE");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:STR?"), "");

    line(
        &mut s,
        &mut ui,
        &cv,
        ":DVM:ENAB ON;:DVM:SOUR CHAN2;:DVM:MODE ACRMS;:COUN:ENAB ON;:COUN:MODE PER;:COUN:NDIG 6",
    );
    assert_eq!(
        line(&mut s, &mut ui, &cv, ":DVM:ENAB?;:DVM:SOUR?;:DVM:MODE?;:COUN:ENAB?;:COUN:MODE?;:COUN:NDIG?"),
        "1;CHAN2;ACRMS;1;PER;6"
    );
    assert!(!line(&mut s, &mut ui, &cv, ":DVM:CURR?;:COUN:CURR?").is_empty());
    line(&mut s, &mut ui, &cv, ":COUN:TOT:CLE");
}

#[test]
fn cursor_setters_preserve_genuine_statistics_and_pending_single() {
    let (mut scpi, mut ui, canvas) = session();
    for _ in 0..4 {
        ui.step(0.05);
    }
    let statistics = ui.measurement_statistics_snapshot_for_test();
    assert!(statistics.iter().any(|&(count, _)| count >= 3));
    let record = ui.record_volts(0).to_vec();
    ui.m.trig_level = 100.0;
    ui.key(crate::ui::key::SINGLE);
    let stamp = ui.m.hw_stamp;
    let source = ui.m.trigger_wave();
    let mut waiting = Program::new("*OPC?;:RUN");
    assert!(scpi.poll_program(&mut ui, &canvas, &mut waiting).is_none());
    for command in [
        ":CURS:MODE MAN",
        ":CURS:MAN:TYPE TIME",
        ":CURS:MAN:SOUR CHAN1",
        ":CURS:MAN:CAX 0",
        ":CURS:MAN:CBX 1e-8",
        ":CURS:MAN:TYPE AMPL",
        ":CURS:MAN:CAY 0.2",
        ":CURS:MAN:CBY -0.2",
        ":CURS:MODE XY",
        ":CURS:XY:AX 0",
        ":CURS:XY:AY 0.1",
        ":CURS:XY:BX 1e-8",
        ":CURS:XY:BY -0.1",
        ":CURS:MODE TRAC",
        ":CURS:TRAC:SOUR2 CHAN1",
        ":CURS:MODE OFF",
    ] {
        line(&mut scpi, &mut ui, &canvas, command);
        assert_eq!(ui.measurement_statistics_snapshot_for_test(), statistics, "{command}");
        assert_eq!(ui.record_volts(0), record, "{command}");
        assert_eq!(ui.m.hw_stamp, stamp, "{command}");
        assert_eq!(ui.m.trigger_wave(), source);
        assert_eq!(ui.m.trig_mode, TrigMode::Single);
        assert!(scpi.poll_program(&mut ui, &canvas, &mut waiting).is_none(), "{command}");
    }
    assert_eq!(line(&mut scpi, &mut ui, &canvas, ":SYST:ERR?"), "0,\"No error\"");
}

#[test]
fn manual_cursors_keep_time_and_voltage_together() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, ":TIM:MAIN:SCAL 1e-6;:TIM:MAIN:OFFS 0;:CHAN1:SCAL 1;:CHAN1:OFFS 0");
    line(
        &mut s,
        &mut ui,
        &cv,
        ":CURS:MODE MAN;:CURS:MAN:CAX 0;:CURS:MAN:CBX 1e-6;:CURS:MAN:CAY 0.5;:CURS:MAN:CBY -0.5",
    );
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:MODE?"), "XY", "both axes are the screen's XY cursors");
    let ax: f64 = line(&mut s, &mut ui, &cv, ":CURS:MAN:CAX?").parse().unwrap();
    let bx: f64 = line(&mut s, &mut ui, &cv, ":CURS:MAN:CBX?").parse().unwrap();
    let ay: f64 = line(&mut s, &mut ui, &cv, ":CURS:MAN:CAY?").parse().unwrap();
    let by: f64 = line(&mut s, &mut ui, &cv, ":CURS:MAN:CBY?").parse().unwrap();
    assert!((ax).abs() < 1e-9 && (bx - 1e-6).abs() < 1e-9, "times {ax} {bx}");
    assert!((ay - 0.5).abs() < 1e-4 && (by + 0.5).abs() < 1e-4, "volts {ay} {by}");
    line(&mut s, &mut ui, &cv, ":CURS:MODE OFF;:CURS:MAN:TYPE AMPL;:CURS:MAN:CAY 0.25;:CURS:MAN:CAX 0");
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:MODE?"), "XY");
    let kept: f64 = line(&mut s, &mut ui, &cv, ":CURS:MAN:CAY?").parse().unwrap();
    let moved: f64 = line(&mut s, &mut ui, &cv, ":CURS:MAN:CAX?").parse().unwrap();
    assert!((kept - 0.25).abs() < 1e-4 && moved.abs() < 1e-9, "voltage survived the time cursor: {kept} {moved}");
}

#[test]
fn track_cursor_b_follows_its_own_channel() {
    let (mut s, mut ui, cv) = session();
    line(
        &mut s,
        &mut ui,
        &cv,
        "*CLS;:CURS:MODE TRAC;:CURS:TRAC:SOUR1 CHAN1;:CURS:TRAC:SOUR2 CHAN2;:CURS:TRAC:CAX 0;:CURS:TRAC:CBX 1e-6",
    );
    for _ in 0..4 {
        ui.step(0.05);
    }
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:TRAC:SOUR1?;:CURS:TRAC:SOUR2?"), "CHAN1;CHAN2");
    let ay = line(&mut s, &mut ui, &cv, ":CURS:TRAC:AYV?");
    let by = line(&mut s, &mut ui, &cv, ":CURS:TRAC:BYV?");
    assert!(ay.parse::<f64>().unwrap().is_finite() && by.parse::<f64>().unwrap().is_finite(), "{ay} {by}");
    line(&mut s, &mut ui, &cv, "*CLS;:CURS:MODE MAN;:CURS:MAN:SOUR2 CHAN2");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-224"), "manual mode keeps one source");
    line(&mut s, &mut ui, &cv, "*CLS;:CURS:MODE TRAC;:CURS:TRAC:MODE X");
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:TRAC:MODE?;:SYST:ERR?"), "X;0,\"No error\"");
    line(&mut s, &mut ui, &cv, ":CURS:TRAC:MODE Y");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-224"), "track cursors follow time");
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:TRAC:MODE?"), "X");
}

#[test]
fn statistics_channel_labels_and_the_zoom_window_round_trip() {
    let (mut s, mut ui, cv) = reference_session();
    line(&mut s, &mut ui, &cv, ":CHAN1:LAB:CONT Vbus;:CHAN1:UNIT AMP;:CHAN1:VERN ON;:CHAN1:POS 0.2");
    assert_eq!(
        line(&mut s, &mut ui, &cv, ":CHAN1:LAB:CONT?;:CHAN1:LAB:SHOW?;:CHAN1:UNIT?;:CHAN1:VERN?"),
        "Vbus;1;AMP;1"
    );
    let pos: f64 = line(&mut s, &mut ui, &cv, ":CHAN1:OFFS?").parse().unwrap();
    assert!((pos - 0.2).abs() < 1e-4, "{pos}");
    line(&mut s, &mut ui, &cv, ":CHAN1:LAB:SHOW OFF");
    assert_eq!(line(&mut s, &mut ui, &cv, ":CHAN1:LAB:SHOW?;:CHAN1:LAB:CONT?"), "0;");

    line(&mut s, &mut ui, &cv, ":TIM:MAIN:SCAL 1e-3;:TIM:HREF:MODE TRIG;:TIM:VERN ON;:TIM:DEL:ENAB ON;:TIM:DEL:SCAL 1e-4;:TIM:DEL:OFFS 0;:TIM:XY:ENAB ON");
    assert_eq!(line(&mut s, &mut ui, &cv, ":TIM:HREF:MODE?;:TIM:VERN?;:TIM:DEL:ENAB?;:TIM:XY:ENAB?"), "TRIG;1;1;1");
    let z: f64 = line(&mut s, &mut ui, &cv, ":TIM:DEL:SCAL?").parse().unwrap();
    assert!((z - 1e-4).abs() < 1e-8, "{z}");

    line(&mut s, &mut ui, &cv, ":MEAS:CLE;:MEAS:STAT:DISP ON;:MEAS:STAT:ITEM VPP,R1;:RUN");
    ui.step(0.25);
    ui.step(0.25);
    let current: f64 = line(&mut s, &mut ui, &cv, ":MEAS:STAT:ITEM? CURR,VPP,R1").parse().unwrap();
    let mean: f64 = line(&mut s, &mut ui, &cv, ":MEAS:STAT:ITEM? AVER,VPP,R1").parse().unwrap();
    let n: f64 = line(&mut s, &mut ui, &cv, ":MEAS:STAT:ITEM? CNT,VPP,R1").parse().unwrap();
    assert!((current - 1.0).abs() < 1e-3, "{current}");
    assert!((mean - 1.0).abs() < 1e-3 && n >= 2.0, "mean {mean} count {n}");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:STAT:DISP?;:MEAS:STR?"), "1;VPP,R1,1.000000E+00");
    line(&mut s, &mut ui, &cv, ":MEAS:STAT:RES");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:STAT:ITEM? CNT,VPP,R1"), "0.000000E+00");
}

#[test]
fn rigol_measurement_names_match_the_screen_items() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, ":TIM:SCAL 1e-3");
    for _ in 0..8 {
        ui.step(0.05);
    }
    for (rigol, screen) in [("MAREA", "AREA"), ("MPAREA", "CAREA"), ("PVRMS", "CRMS"), ("PSLEWRATE", "PSLEW"), ("NSLEWRATE", "NSLEW")] {
        let a: f64 = line(&mut s, &mut ui, &cv, &format!(":MEAS:ITEM? {rigol},CHAN1")).parse().unwrap();
        let b: f64 = line(&mut s, &mut ui, &cv, &format!(":MEAS:ITEM? {screen},CHAN1")).parse().unwrap();
        assert!((a - b).abs() < 1e-9 || (a > 1e37 && b > 1e37), "{rigol} {a} {screen} {b}");
        assert!(a.is_finite() && a < 1e37, "{rigol} {a}");
    }
}

#[test]
fn zero_a_channel_and_place_the_readout() {
    let (mut s, mut ui, cv) = session();
    for _ in 0..8 {
        ui.step(0.05);
    }
    let before: f64 = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? VAVG,CHAN1").parse().unwrap();
    assert!(before.is_finite() && before < 1e37, "{before}");
    line(&mut s, &mut ui, &cv, ":CHAN1:ZERO");
    let bias: f64 = line(&mut s, &mut ui, &cv, ":CHAN1:BIAS?").parse().unwrap();
    assert!((bias - before).abs() < 0.05, "bias {bias} mean {before}");
    for _ in 0..4 {
        ui.step(0.05);
    }
    let after: f64 = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? VAVG,CHAN1").parse().unwrap();
    assert!(after.abs() < 0.05, "the next record is corrected, {after}");

    line(&mut s, &mut ui, &cv, "*CLS;:MEAS:STR:DOCK LEFT");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:STR:DOCK?"), "LEFT");
    line(&mut s, &mut ui, &cv, ":MEAS:STR:DOCK ABOVE");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:STR:DOCK?"), "ABOVE");
    line(&mut s, &mut ui, &cv, ":MEAS:STR:DOCK MIDDLE");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-224,"));
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:STR:DOCK?"), "ABOVE");

    line(&mut s, &mut ui, &cv, ":MEAS:COUN:ENAB ON;:MEAS:COUN:SOUR CHAN2");
    assert_eq!(line(&mut s, &mut ui, &cv, ":COUN:ENAB?;:COUN:SOUR?"), "1;CHAN2");
    let value: f64 = line(&mut s, &mut ui, &cv, ":MEAS:COUN:VAL?").parse().unwrap();
    assert!(value.is_finite(), "{value}");
}

#[test]
fn measurement_gate_changes_burst_outside_and_duration() {
    let (mut s, mut ui, cv) = session();
    line(&mut s, &mut ui, &cv, ":TIM:SCAL 1e-3");
    for _ in 0..8 {
        ui.step(0.05);
    }
    line(&mut s, &mut ui, &cv, "*CLS;:MEAS:BURS:IDLE 0;:MEAS:OUTS BOTH;:MEAS:NPER 1;:MEAS:EDG CLOC");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:OUTS?;:MEAS:NPER?;:MEAS:EDG?"), "BOTH;1;CLOC");
    let idle: f64 = line(&mut s, &mut ui, &cv, ":MEAS:BURS:IDLE?").parse().unwrap();
    assert!(idle.abs() < 1e-15, "{idle}");
    let one: f64 = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? NPER,CHAN1").parse().unwrap();
    line(&mut s, &mut ui, &cv, ":MEAS:NPER 2");
    let two: f64 = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? NPER,CHAN1").parse().unwrap();
    assert!(one.is_finite() && one < 1e37 && (two / one - 2.0).abs() < 0.15, "one {one} two {two}");
    line(&mut s, &mut ui, &cv, ":MEAS:NPER 1;:MEAS:EDG DATA");
    let data: f64 = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? NPER,CHAN1").parse().unwrap();
    assert!((data / one - 0.5).abs() < 0.15, "clock {one} data {data}");
    let burst: f64 = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? BWID,CHAN1").parse().unwrap();
    assert!(burst.is_finite() && burst < 1e37, "{burst}");
    line(&mut s, &mut ui, &cv, ":MEAS:BURS:IDLE 1e-6");
    let split: f64 = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? BWID,CHAN1").parse().unwrap();
    assert!(split.is_finite() && split <= burst, "a shorter idle never makes a burst longer, {split} {burst}");
    let mut csv = String::from("Time (s),Volts\n");
    for index in 0..2000 {
        let value = if index % 100 < 10 { 1.0 } else { 0.0 };
        csv.push_str(&format!("{},{}\n", index as f64 * 1e-6, value));
    }
    ui.load_waveform_bytes(csv.as_bytes(), "pulse.csv").unwrap();
    line(&mut s, &mut ui, &cv, ":MEAS:OUTS ABOV");
    let above: f64 = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? TOUT,R1").parse().unwrap();
    line(&mut s, &mut ui, &cv, ":MEAS:OUTS BEL");
    let below: f64 = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? TOUT,R1").parse().unwrap();
    assert!(above > 0.0 && below > above * 5.0, "a 10 % pulse is high briefly, above {above} below {below}");
    line(&mut s, &mut ui, &cv, ":MEAS:NPER 0;:MEAS:BURS:IDLE -1;:MEAS:EDG BOTH");
    let err = line(&mut s, &mut ui, &cv, ":SYST:ERR?");
    assert!(err.starts_with("-224,"), "{err}");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:NPER?;:MEAS:EDG?"), "1;DATA");
}

// Break it catches: `:STOP` throws the accumulated statistics away (on a unit, 2026-11-20: the count of a running
// Frequency row stood at 104, one second after `:STOP` at 1)
#[test]
fn stop_keeps_the_accumulated_statistics() {
    let (mut s, mut ui, cv) = session();
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:STAT:ITEM FREQ,CHAN1;:MEAS:STAT:RES;:RUN;:SYST:ERR?"), "0,\"No error\"");
    let count = |s: &mut _, ui: &mut Ui| line(s, ui, &cv, ":MEAS:STAT:ITEM? CNT,FREQ,CHAN1").parse::<f64>().unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(20);
    while count(&mut s, &mut ui) < 5.0 {
        assert!(std::time::Instant::now() < end, "no statistics while running");
        ui.step(0.05);
    }
    let before = count(&mut s, &mut ui);
    line(&mut s, &mut ui, &cv, ":STOP");
    for _ in 0..20 {
        ui.step(0.05);
    }
    let after = count(&mut s, &mut ui);
    assert!(after >= before, "the count went from {before} to {after} on :STOP");
}

/// A pulse train of `f` Hz, 30 % duty, 0 to 1 V, 20 000 points at 100 MSa/s, as a CSV for a reference slot.
fn pulse_csv(f: f64) -> String {
    let mut csv = String::from("Time (s),Volts\n");
    for i in 0..20_000 {
        let t = i as f64 * 1e-8;
        csv.push_str(&format!("{:.12e},{}\n", t, if (t * f).fract() < 0.3 { 1.0 } else { 0.0 }));
    }
    csv
}

// Break it catches: `:SPECtrum:RBW:ACTual?` and `:SPECtrum:PEAK:LIST?` answer the page's old result while the page is
// not shown (on a unit, 2026-11-20: the same answer for ten new records), and the list stops at 8 lines whatever the
// Harmonics setting (240, 320 and 400 MHz of a 40 MHz clock were left out)
#[test]
fn spectrum_queries_answer_the_record_now_with_every_harmonic_asked_for() {
    let (mut s, mut ui, cv) = session();
    ui.load_waveform_auto(pulse_csv(1e6).as_bytes(), "a.csv").unwrap();
    ui.load_waveform_auto(pulse_csv(2e6).as_bytes(), "b.csv").unwrap();
    ui.set_offline(true);
    let lines = |s: &mut _, ui: &mut Ui, src: &str| -> Vec<(f64, f64)> {
        line(s, ui, &cv, &format!(":VIEW SCOPE;:SPEC:SOUR {src};:SPEC:SPAN 0;:SPEC:PEAK:HARM 20"));
        let a = line(s, ui, &cv, ":SPEC:PEAK:LIST?");
        a.split(';').map(|p| {
            let mut x = p.split(',').map(|v| v.parse::<f64>().unwrap());
            (x.next().unwrap(), x.next().unwrap())
        }).collect()
    };
    assert!(!ui.spectrum_runs(), "the page is not shown");
    let one = lines(&mut s, &mut ui, "R1");
    let two = lines(&mut s, &mut ui, "R2");
    let fundamental = |l: &[(f64, f64)]| l.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
    assert!((fundamental(&one) - 1e6).abs() < 2e4, "{one:?}");
    assert!((fundamental(&two) - 2e6).abs() < 4e4, "the answer follows the source: {two:?}");
    assert!(one.len() > 8, "more than 8 lines when 20 harmonics are asked for: {one:?}");
    assert!(one.windows(2).all(|w| w[0].0 < w[1].0), "in the order of the table (by frequency): {one:?}");
    let rbw = line(&mut s, &mut ui, &cv, ":SPEC:RBW:ACT?").parse::<f64>().unwrap();
    assert!(rbw > 0.0 && rbw < 1e5, "{rbw}");
}

// Break it catches: a script cannot tell a measurement still computed from one that does not exist (both 9.9E37; on
// a unit, 2026-11-20, one to four reads after a Single): `:MEASure:PENDing?` says which, and at 0 the value is there
#[test]
fn pending_says_when_the_measurements_of_a_single_are_done() {
    let (mut s, mut ui, cv) = session();
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:ITEM VPP,CHAN1;:SING;:SYST:ERR?"), "0,\"No error\"");
    let end = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        ui.step(0.05);
        let stopped = line(&mut s, &mut ui, &cv, ":TRIG:STAT?") == "STOP";
        if stopped && line(&mut s, &mut ui, &cv, ":MEAS:PEND?") == "0" {
            break;
        }
        assert!(std::time::Instant::now() < end, "still pending");
    }
    let v = line(&mut s, &mut ui, &cv, ":MEAS:ITEM? VPP,CHAN1").parse::<f64>().unwrap();
    assert!(v.abs() < 1e30, "at 0 the value is there: {v}");
}

#[test]
fn cursor_snap_edge_is_set_and_queried_and_the_action_needs_time_cursors_and_an_edge() {
    let (mut s, mut ui, cv) = session();
    assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:SNAP:EDGE?"), "OFF");
    for (set, answer) in [("RISing", "RIS"), ("FALL", "FALL"), ("EITHer", "EITH"), ("off", "OFF")] {
        line(&mut s, &mut ui, &cv, &format!(":CURS:SNAP:EDGE {set}"));
        assert_eq!(line(&mut s, &mut ui, &cv, ":CURS:SNAP:EDGE?"), answer);
    }
    line(&mut s, &mut ui, &cv, ":CURS:SNAP:EDGE SIDEways");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-224"));
    // no time cursors on: the action is refused
    line(&mut s, &mut ui, &cv, ":CURS:MODE OFF;:CURS:SNAP:EXEC");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-221"));
    // a query form of the action does not exist
    line(&mut s, &mut ui, &cv, ":CURS:SNAP:EXEC?");
    assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-113"));
}

/// Numbered slots (ui/slots.rs): a measurement is added to a slot, which makes it a row of the table with the badge
/// of its number, and is read back by the number; an empty slot is an error, not 9.9E37.
#[test]
fn measurement_slots_hold_a_row_each_and_keep_their_number() {
    let (mut s, mut ui, cv) = session();
    ui.m.meas.clear();
    ui.m.meas2.clear();
    ui.m.cat.clear();
    // empty: an error with its reason (a query that fails answers with it), never 9.9E37
    let empty = line(&mut s, &mut ui, &cv, ":MEAS:SLOT3?");
    assert!(empty.starts_with("-221,") && empty.contains("MEAS3 is empty"), "{empty}");
    let err = line(&mut s, &mut ui, &cv, ":SYST:ERR?");
    assert!(err.starts_with("-221,") && err.contains("MEAS3 is empty"), "{err}");
    assert!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT3:ITEM?").contains("MEAS3 is empty"));
    line(&mut s, &mut ui, &cv, "*CLS");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT:LIST?"), "");
    // add: the row is on the table and is the slot's
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT1 VPP,CHAN1;:MEAS:SLOT2 RRDELAY,CHAN1,CHAN2;:SYST:ERR?"), "0,\"No error\"");
    assert_eq!(ui.m.meas, vec![(Meas::Vpp, WaveId::Ch(0))]);
    assert_eq!(ui.m.meas2.len(), 1);
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT1:ITEM?"), "VPP,CHAN1");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT2:ITEM?"), "RRDELAY,CHAN1,CHAN2");
    let one = line(&mut s, &mut ui, &cv, ":MEAS:SLOT1?");
    assert_eq!(one, line(&mut s, &mut ui, &cv, ":MEAS:STRIP?").split(';').next().unwrap().rsplit(',').next().unwrap());
    assert!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT:LIST?").starts_with("1,VPP,CHAN1,"));
    // a row added another way has no number; removing a row keeps the numbers of the others
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:ITEM VMAX,CHAN1;:MEAS:ITEM:REMove VPP,CHAN1;:SYST:ERR?"), "0,\"No error\"");
    assert!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT1:ITEM?").contains("MEAS1 is empty"));
    line(&mut s, &mut ui, &cv, "*CLS");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT2:ITEM?"), "RRDELAY,CHAN1,CHAN2");
    // a slot that is used again replaces its measurement; a row has one number
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT2 VRMS,CHAN3;:MEAS:SLOT4 VRMS,CHAN3;:SYST:ERR?"), "0,\"No error\"");
    assert!(ui.m.meas2.is_empty());
    assert!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT2:ITEM?").contains("MEAS2 is empty"));
    line(&mut s, &mut ui, &cv, "*CLS");
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT4:ITEM?"), "VRMS,CHAN3");
    assert_eq!(ui.m.meas.len(), 2);
    // clear takes the row off the table
    assert_eq!(line(&mut s, &mut ui, &cv, ":MEAS:SLOT4:CLEar;:MEAS:SLOT4:CLEar;:SYST:ERR?"), "0,\"No error\"");
    assert_eq!(ui.m.meas, vec![(Meas::Vmax, WaveId::Ch(0))]);
    // numbers outside 1..99 are refused; the old query keeps working and adds nothing
    for bad in [":MEAS:SLOT0 VPP", ":MEAS:SLOT100 VPP"] {
        line(&mut s, &mut ui, &cv, bad);
        assert!(line(&mut s, &mut ui, &cv, ":SYST:ERR?").starts_with("-224,"), "{bad}");
    }
    assert!(line(&mut s, &mut ui, &cv, ":MEAS:ITEM? VPP,CHAN1").parse::<f64>().is_ok());
    assert_eq!(ui.m.meas.len(), 1);
    // the numbers go with the setup (store/tests.rs reads them back)
    line(&mut s, &mut ui, &cv, ":MEAS:SLOT9 VMIN,CHAN2");
    assert!(crate::store::setup_text(&ui.m).contains("meas_slots = 9|m:Vmin:2"));
}

#[test]
fn indexed_measurement_clear_removes_only_the_selected_row() {
    let (mut s, mut ui, cv) = session();
    ui.m.meas = vec![(Meas::Freq, WaveId::Ch(0)), (Meas::Vpp, WaveId::Ch(1))];
    ui.m.meas2 = vec![(0, WaveId::Ch(0), WaveId::Ch(1))];
    ui.m.cat = vec![(90, WaveId::Ch(0), WaveId::Ch(1), WaveId::Ch(2), WaveId::Ch(3))];
    for invalid in ["ITEM0", "ITEM5", "ITEM-1", "ITEM", "AL", "ALLX", "ITEM1,ITEM2", "ITEM999999999999999999999999"] {
        let before = (ui.m.meas.clone(), ui.m.meas2.clone(), ui.m.cat.clone());
        let answer = line(&mut s, &mut ui, &cv, &format!(":MEAS:CLEAR {invalid};:SYST:ERR?"));
        assert!(answer.starts_with("-224,"), "{invalid}: {answer}");
        assert_eq!((ui.m.meas.clone(), ui.m.meas2.clone(), ui.m.cat.clone()), before);
    }
    line(&mut s, &mut ui, &cv, ":MEAS:CLEAR item2");
    assert_eq!(ui.m.meas, vec![(Meas::Freq, WaveId::Ch(0))]);
    assert_eq!(ui.m.meas2.len(), 1);
    assert_eq!(ui.m.cat.len(), 1);
    line(&mut s, &mut ui, &cv, ":MEASURE:CLEAR ITEM2");
    assert!(ui.m.meas2.is_empty());
    assert_eq!(ui.m.cat.len(), 1);
    line(&mut s, &mut ui, &cv, ":MEAS:CLEAR ITEM2");
    assert!(ui.m.cat.is_empty());
    line(&mut s, &mut ui, &cv, ":MEAS:CLEAR");
    assert!(ui.m.meas.is_empty());
    assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
}

#[test]
fn measurement_clear_all_accepts_empty_and_case_insensitive_all() {
    let (mut s, mut ui, cv) = session();
    for command in [":MEAS:CLE", ":MEAS:CLE ALL", ":MEASURE:CLEAR all", ":MEAS:CLEAR AlL"] {
        ui.m.meas = vec![(Meas::Freq, WaveId::Ch(0))];
        ui.m.meas2 = vec![(0, WaveId::Ch(0), WaveId::Ch(1))];
        ui.m.cat = vec![(90, WaveId::Ch(0), WaveId::Ch(1), WaveId::Ch(2), WaveId::Ch(3))];
        line(&mut s, &mut ui, &cv, command);
        assert!(ui.m.meas.is_empty() && ui.m.meas2.is_empty() && ui.m.cat.is_empty(), "{command}");
        assert_eq!(line(&mut s, &mut ui, &cv, ":SYST:ERR?"), "0,\"No error\"");
    }
}

#[test]
fn amplitude_and_rms_are_spellings_of_vamp_and_vrms_and_a_wrong_item_names_the_one_meant() {
    let (mut s, mut ui, cv) = session();
    let ask = |s: &mut Scpi, ui: &mut Ui, cmd: &str| line(s, ui, &cv, cmd);
    assert_eq!(ask(&mut s, &mut ui, ":MEAS:ITEM? AMPLitude"), ask(&mut s, &mut ui, ":MEAS:ITEM? VAMP"));
    assert_eq!(ask(&mut s, &mut ui, ":MEAS:ITEM? AMPL"), ask(&mut s, &mut ui, ":MEAS:ITEM? VAMP"));
    assert_eq!(ask(&mut s, &mut ui, ":MEAS:ITEM? RMS"), ask(&mut s, &mut ui, ":MEAS:ITEM? VRMS"));
    assert_eq!(ask(&mut s, &mut ui, ":SYST:ERR?"), "0,\"No error\"");
    // the strip prints the stock name whichever spelling added the row
    ask(&mut s, &mut ui, ":MEAS:CLE;:MEAS:ITEM AMPLITUDE,CHAN1;:MEAS:ITEM RMS,CHAN1");
    let strip = ask(&mut s, &mut ui, ":MEAS:STRIP?");
    assert!(strip.starts_with("VAMP,CHAN1,") && strip.contains(";VRMS,CHAN1,"), "{strip}");

    for (word, meant) in
        [("PKPK", "VPP"), ("MAX", "VMAX"), ("VPPP", "VPP"), ("FREKUENCY", "FREQUENCY"), ("RISE", "RTIME")]
    {
        assert_eq!(ask(&mut s, &mut ui, &format!(":MEAS:ITEM? {word}")), "9.9E37");
        let err = ask(&mut s, &mut ui, ":SYST:ERR?");
        assert_eq!(err, format!("-224,\"Illegal parameter value; {word} is not a measurement item, nearest {meant}\""));
    }
    ask(&mut s, &mut ui, ":MEAS:ITEM XYZZY,CHAN1");
    let err = ask(&mut s, &mut ui, ":SYST:ERR?");
    assert!(err.starts_with("-224,\"Illegal parameter value; XYZZY is not a measurement item (VPP"), "{err}");
}

/// `:MEASure:ITEM?` of a record whose measurement is still on the worker, and of a capture of settings left since,
/// waits through the query's fence (ADR 0109); the tests set the screen's clock (`Ui::now`) themselves.
mod fence {
    use super::*;

    const FREQ: &str = ":MEASure:ITEM? FREQuency,CHANnel1";
    const VPP: &str = ":MEASure:ITEM? VPP,CHANnel1";
    /// Longer than the frame loop measures (`BACKGROUND_MEASUREMENT_POINTS`).
    const DEEP: usize = 600_000;

    fn text(answer: Option<Vec<u8>>) -> String {
        String::from_utf8(answer.expect("an answer")).unwrap()
    }

    fn value(answer: &str) -> f64 {
        answer.trim().parse().unwrap()
    }

    /// A stopped demo session whose record is a deep capture of CH1 measured in full.
    fn deep() -> (Scpi, Ui, Canvas) {
        let (s, mut ui, cv) = session();
        ui.m.run = RunState::Stop;
        ui.m.meas_full_record = true;
        ui.m.meas = vec![(Meas::Freq, WaveId::Ch(0))];
        ui.m.meas2.clear();
        ui.meas_load_capture(DEEP, 0.25, 0);
        (s, ui, cv)
    }

    /// A running session on the hardware (no acquisition thread: the test brings the captures and publishes the
    /// requests) whose record is a capture of the published settings, a square of 0.5 V peak to peak.
    fn running() -> (Scpi, Ui, Canvas) {
        let mut ui = Ui::new(Source::Hw { shared: Default::default(), seen: 0 });
        ui.m.run = RunState::Run;
        ui.m.meas_full_record = true;
        ui.m.meas.clear();
        ui.m.meas2.clear();
        ui.meas_publish_request();
        ui.meas_load_capture(2000, 0.25, ui.m.hw_stamp);
        (Scpi::open(0), ui, Canvas::new(crate::ui::W, crate::ui::H))
    }

    /// Break it catches: 9.9E37 at once for a value the worker has a moment later. The query parks, and once the
    /// frame loop took the worker's result it answers it and the command after it runs.
    #[test]
    fn a_value_still_on_the_worker_is_waited_for() {
        let (mut s, mut ui, cv) = deep();
        let mut query = Program::new(&format!("{FREQ};*IDN?"));
        assert!(s.poll_program(&mut ui, &cv, &mut query).is_none(), "its value is not there yet");
        assert!(query.parked());
        assert!(s.poll_program(&mut ui, &cv, &mut query).is_none(), "nothing taken from the worker yet");
        ui.meas_settle();
        let answer = text(s.poll_program(&mut ui, &cv, &mut query));
        let (freq, idn) = answer.split_once(';').expect("both answers");
        assert!((value(freq) - 25e6).abs() < 1.0 && idn.starts_with("OOS,"), "{answer}");
        assert_eq!(line(&mut s, &mut ui, &cv, ":SYSTem:ERRor?"), "0,\"No error\"");
    }

    /// Break it catches: a wait without end, an error for a value that was only late, and a wait where the program
    /// holds an answer already or the MCP tool asks (both answer at once).
    #[test]
    fn a_value_that_does_not_come_in_time_answers_unavailable() {
        let (mut s, mut ui, cv) = deep();
        assert_eq!(line(&mut s, &mut ui, &cv, FREQ), "9.9E37", "the MCP path does not wait");
        let idn = line(&mut s, &mut ui, &cv, &format!("*IDN?;{FREQ}"));
        assert!(idn.starts_with("OOS,") && idn.ends_with(";9.9E37"), "{idn}");
        let mut query = Program::new(FREQ);
        assert!(s.poll_program(&mut ui, &cv, &mut query).is_none());
        ui.now += 2.9;
        assert!(s.poll_program(&mut ui, &cv, &mut query).is_none(), "its time is not up");
        ui.now += 0.1;
        assert_eq!(text(s.poll_program(&mut ui, &cv, &mut query)), "9.9E37");
        assert_eq!(line(&mut s, &mut ui, &cv, ":SYSTem:ERRor?"), "0,\"No error\"");
    }

    /// Break it catches: the value of a capture taken before a setting change, in RUN, answered as the new settings'
    /// one; first while the step has not published the change yet (the command in the same message), then while the
    /// hardware still shows the record of the settings before. The capture of the new settings answers.
    #[test]
    fn a_query_after_a_setting_change_waits_for_a_capture_of_the_new_settings() {
        let (mut s, mut ui, cv) = running();
        assert!((value(&line(&mut s, &mut ui, &cv, VPP)) - 0.5).abs() < 1e-6, "a capture of the settings shown");
        let old = ui.m.hw_stamp;
        let mut query = Program::new(&format!(":CHANnel1:SCALe 0.5;{VPP}"));
        assert!(s.poll_program(&mut ui, &cv, &mut query).is_none(), "the change is not published yet");
        assert!(query.parked());
        ui.meas_publish_request();
        assert_ne!(ui.m.hw_stamp, old, "the step moved the stamp");
        assert!(s.poll_program(&mut ui, &cv, &mut query).is_none(), "the record is of the settings before");
        assert!(ui.fact_pair(0, WaveId::Ch(0), WaveId::Ch(0)).is_nan(), "nor is a pair of it answered");
        ui.meas_load_capture(2000, 0.4, ui.m.hw_stamp);
        assert!((value(&text(s.poll_program(&mut ui, &cv, &mut query))) - 0.8).abs() < 1e-6);
        // no capture of the new settings within 3 s (Normal without a trigger): unavailable, no error
        let mut query = Program::new(&format!(":CHANnel1:SCALe 0.2;{VPP}"));
        assert!(s.poll_program(&mut ui, &cv, &mut query).is_none());
        ui.meas_publish_request();
        ui.now += 3.0;
        assert_eq!(text(s.poll_program(&mut ui, &cv, &mut query)), "9.9E37");
        assert_eq!(line(&mut s, &mut ui, &cv, ":SYSTem:ERRor?"), "0,\"No error\"");
    }

    /// Break it catches: the strip and the readout parking their program like `:MEASure:ITEM?` (they answer what
    /// there is at once, as before), and a row of the strip losing the value of the record shown while it waits.
    #[test]
    fn the_strip_and_the_readout_never_wait() {
        for query in [":MEASure:STRip?", ":MEASure:READout?"] {
            let (mut s, mut ui, cv) = deep();
            let mut program = Program::new(query);
            let answer = s.poll_program(&mut ui, &cv, &mut program);
            assert!(answer.is_some() && !program.parked(), "{query} parked");
            let (mut s, mut ui, cv) = running();
            ui.m.meas = vec![(Meas::Vpp, WaveId::Ch(0))];
            let mut program = Program::new(&format!(":CHANnel1:SCALe 0.5;{query}"));
            let answer = text(s.poll_program(&mut ui, &cv, &mut program));
            assert!(!program.parked(), "{query} parked after a change");
            assert!(answer.starts_with("VPP,CHAN1,"), "{answer}");
        }
    }

    /// A running session on the hardware whose captures come through the step's queue (`Ui::step`), CH1 alone at
    /// 1 us/div (no acquisition thread: the test queues the frames).
    fn stepped() -> (Scpi, Ui, Canvas, crate::board::HwShared) {
        crate::deepmeas::force(Some(false));
        let shared: crate::board::HwShared = Default::default();
        let mut ui = Ui::new(Source::Hw { shared: shared.clone(), seen: 0 });
        ui.m.run = RunState::Run;
        ui.m.tscale = crate::model::tscales().iter().position(|&x| (x - 1e-6).abs() < 1e-9).unwrap();
        ui.m.ch.iter_mut().enumerate().for_each(|(c, ch)| ch.on = c == 0);
        ui.m.meas.clear();
        ui.m.meas2.clear();
        (Scpi::open(0), ui, Canvas::new(crate::ui::W, crate::ui::H), shared)
    }

    /// A capture of CH1 taken under the settings stamp `stamp`: a square of `amplitude` volts peak, raw, or as the
    /// min/max pairs of the live compression (`compress::live`).
    fn capture(seq: u64, pairs: bool, amplitude: f32, stamp: u64) -> crate::board::Frame {
        let (n, dt) = (12_500usize, 0.8e-9);
        let high = |k: usize| if pairs { k % 2 == 1 } else { k % 40 >= 20 };
        let v: Vec<f32> = (0..n).map(|k| if high(k) { amplitude } else { -amplitude }).collect();
        let basic = crate::board::BasicStats::of(&v);
        crate::board::Frame {
            seq,
            dt,
            pre: n / 2,
            ch: [v, Vec::new(), Vec::new(), Vec::new()],
            basic: [basic, Default::default(), Default::default(), Default::default()],
            envelope: pairs,
            acq: (1.0 / dt, n),
            stamp,
            ..Default::default()
        }
    }

    /// Break it catches (review of #1026, point 1): with the live compression a pair frame of the new settings keeps
    /// the measurement of the last raw record (`compress::hold`), which is of the settings before; the query released
    /// on the pair frame's stamp answered that value. Raw, change, pair, then raw: only the raw record of the new
    /// settings answers, measured on the frame loop and in the background; a pair frame after it answers its value.
    #[test]
    fn a_pair_frame_of_new_settings_does_not_release_the_value_of_the_raw_record_before() {
        for background in [false, true] {
            let (mut s, mut ui, cv, shared) = stepped();
            if background {
                ui.measure_in_background();
            }
            let step = |ui: &mut Ui| {
                ui.step(0.05);
                ui.meas_settle_background();
            };
            step(&mut ui);
            shared.lock().unwrap().queue.push_back(capture(1, false, 0.25, ui.m.hw_stamp));
            step(&mut ui);
            let answer = value(&line(&mut s, &mut ui, &cv, VPP));
            assert!((answer - 0.5).abs() < 1e-3, "the raw capture of the settings shown: {answer}");
            let old = ui.m.hw_stamp;
            let mut query = Program::new(&format!(":CHANnel1:SCALe 0.5;{VPP}"));
            assert!(s.poll_program(&mut ui, &cv, &mut query).is_none(), "the change is not published yet");
            step(&mut ui);
            assert_ne!(ui.m.hw_stamp, old, "the step moved the stamp");
            shared.lock().unwrap().queue.push_back(capture(2, true, 0.4, ui.m.hw_stamp));
            step(&mut ui);
            assert_eq!(ui.meas_shown_frame(), Some((2, true)), "the pair frame of the new settings is shown");
            let early = s.poll_program(&mut ui, &cv, &mut query).map(|a| text(Some(a)));
            assert!(early.is_none(), "answered on the pair frame with the raw record before: {early:?} ({background})");
            shared.lock().unwrap().queue.push_back(capture(3, false, 0.4, ui.m.hw_stamp));
            step(&mut ui);
            let answer = value(&text(s.poll_program(&mut ui, &cv, &mut query)));
            assert!((answer - 0.8).abs() < 1e-3, "the raw record of the new settings: {answer} ({background})");
            // the next pair frame holds that value: answered at once
            shared.lock().unwrap().queue.push_back(capture(4, true, 0.4, ui.m.hw_stamp));
            step(&mut ui);
            let mut query = Program::new(VPP);
            let held = s.poll_program(&mut ui, &cv, &mut query).map(|a| value(&text(Some(a))));
            assert!(held.is_some_and(|v| (v - 0.8).abs() < 1e-3), "the value held of these settings: {held:?}");
            crate::deepmeas::force(None);
        }
    }

    /// A running session as `stepped`, Mean and RMS of CH1 in the background, measured once on a raw capture of
    /// 0.25 V and the worker then busy: the session, the queue and the settings stamp.
    fn busy_after_raw() -> (Ui, crate::board::HwShared, u64) {
        let (_, mut ui, _, shared) = stepped();
        ui.m.meas = vec![(Meas::Vavg, WaveId::Ch(0)), (Meas::Vrms, WaveId::Ch(0))];
        ui.measure_in_background();
        ui.step(0.05);
        let stamp = ui.m.hw_stamp;
        shared.lock().unwrap().queue.push_back(capture(1, false, 0.25, stamp));
        ui.step(0.05);
        ui.meas_settle_background();
        let rows = ui.measurement_row_values_for_test();
        assert!(rows.len() == 2 && rows.iter().all(|v| v.is_finite()), "{rows:?}");
        assert_eq!(rows[1], 0.25);
        ui.meas_worker_busy_for_test(true);
        (ui, shared, stamp)
    }

    /// Break it catches: with the live compression, a raw record shown while the background worker is busy replaced
    /// as the newest by the next pair picture before the worker is free (Mean and RMS then stayed at the raw record
    /// before; a pair record measured showed `----`). Raw, pair, raw while busy, pair: the waiting raw record is
    /// measured, and the pair pictures after it keep its values.
    #[test]
    fn live_pair_measurement_rows_keep_the_waiting_raw_record() {
        let (mut ui, shared, stamp) = busy_after_raw();
        for (seq, pairs, amplitude) in [(2, true, 0.4), (3, false, 0.5), (4, true, 0.4)] {
            shared.lock().unwrap().queue.push_back(capture(seq, pairs, amplitude, stamp));
            ui.step(0.05);
        }
        ui.meas_worker_busy_for_test(false);
        ui.meas_settle_background();
        assert_eq!(ui.meas_shown_frame(), Some((4, true)));
        let raw = ui.measurement_row_values_for_test();
        assert!(raw[0].is_finite() && raw[0].abs() < 0.002, "Mean: {raw:?}");
        assert_eq!(raw[1], 0.5, "RMS of the waiting raw record, not the raw one before or a pair");
        for seq in 5..8 {
            shared.lock().unwrap().queue.push_back(capture(seq, true, 0.4, stamp));
            ui.step(0.05);
            ui.meas_settle_background();
            assert_eq!(ui.measurement_row_values_for_test(), raw);
        }
        crate::deepmeas::force(None);
    }

    /// Break it catches: the live compression's raw record and a newer pair frame in one step (two batches since the
    /// last step): the raw one never became the record shown, and the worker measured nothing new.
    #[test]
    fn a_raw_record_behind_a_pair_frame_in_one_step_is_measured() {
        let (mut ui, shared, stamp) = busy_after_raw();
        shared.lock().unwrap().queue.push_back(capture(2, true, 0.4, stamp));
        ui.step(0.05);
        {
            let mut g = shared.lock().unwrap();
            g.queue.push_back(capture(3, false, 0.5, stamp));
            g.queue.push_back(capture(4, true, 0.4, stamp));
        }
        ui.step(0.05);
        assert_eq!(ui.meas_shown_frame(), Some((4, true)));
        ui.meas_worker_busy_for_test(false);
        ui.meas_settle_background();
        assert_eq!(ui.measurement_row_values_for_test()[1], 0.5, "RMS of the raw record behind the pair frame");
        crate::deepmeas::force(None);
    }

    /// Break it catches: a raw record kept for the busy worker (a copy each) in a view where no pair frame comes, as
    /// when the compression is allowed but its factor is 1: there every record is raw and the newest is measured.
    #[test]
    fn raw_records_without_pairs_are_not_kept_for_the_worker() {
        let (mut ui, shared, stamp) = busy_after_raw();
        for seq in 2..5 {
            shared.lock().unwrap().queue.push_back(capture(seq, false, 0.5, stamp));
            ui.step(0.05);
            assert_eq!(ui.meas_pending_for_test(), None, "frame {seq}");
        }
        ui.meas_worker_busy_for_test(false);
        ui.meas_settle_background();
        assert_eq!(ui.measurement_row_values_for_test()[1], 0.5);
        crate::deepmeas::force(None);
    }

    /// Break it catches: the worker, free again, measuring the newest record when that is a pair record (Mean and RMS
    /// `----`): here the raw record before it was not kept, as no pair frame had come yet.
    #[test]
    fn the_worker_never_measures_a_pair_record() {
        let (mut ui, shared, stamp) = busy_after_raw();
        for (seq, pairs) in [(2, false), (3, true)] {
            shared.lock().unwrap().queue.push_back(capture(seq, pairs, 0.5, stamp));
            ui.step(0.05);
        }
        ui.meas_worker_busy_for_test(false);
        ui.meas_settle_background();
        assert_eq!(ui.meas_shown_frame(), Some((3, true)));
        let rows = ui.measurement_row_values_for_test();
        assert!(rows[0].is_finite() && rows[0].abs() < 0.002 && rows[1] == 0.25, "the raw record before: {rows:?}");
        crate::deepmeas::force(None);
    }

    /// Break it catches (review of #1026, point 1, deep memory): with raw deep reads (`deepmeas::hold`) a pair frame
    /// of a deep record of the new settings keeps the measurement of the last raw window, of the settings before; the
    /// query released on the pair frame's stamp answered that value. Raw, change, pair, then raw and pair in one step,
    /// on the frame loop and in the background.
    #[test]
    fn a_deep_pair_frame_of_new_settings_does_not_release_the_value_of_the_raw_window_before() {
        for background in [false, true] {
            let (mut s, mut ui, cv, shared) = stepped();
            crate::deepmeas::force(Some(true));
            // a measurement that needs samples asks for the raw deep reads (`deepmeas::want`)
            ui.m.meas = vec![(Meas::Vavg, WaveId::Ch(0))];
            ui.m.tscale = crate::model::tscales().iter().position(|&x| (x - 1e-3).abs() < 1e-9).unwrap();
            if background {
                ui.measure_in_background();
            }
            let n = 40_000usize;
            let dt = ui.m.time_per_div() as f64 * crate::model::HDIV as f64 * 1.2 / n as f64;
            // a 10 M record at 1.25 GSa/s: its screen window read raw, or the whole record as min/max pairs
            let deep = |seq: u64, pairs: bool, amplitude: f32, stamp: u64| {
                let f = capture(seq, pairs, amplitude, stamp);
                let ch = [(0..n).map(|k| f.ch[0][k % f.ch[0].len()]).collect(), Vec::new(), Vec::new(), Vec::new()];
                crate::board::Frame { dt, pre: n / 2, ch, acq: (1.25e9, 10_000_000), ..f }
            };
            let step = |ui: &mut Ui| {
                ui.step(0.05);
                ui.meas_settle_background();
            };
            step(&mut ui);
            shared.lock().unwrap().queue.push_back(deep(1, false, 0.25, ui.m.hw_stamp));
            step(&mut ui);
            let answer = value(&line(&mut s, &mut ui, &cv, VPP));
            assert!((answer - 0.5).abs() < 1e-3, "the raw window of the settings shown: {answer}");
            let old = ui.m.hw_stamp;
            let mut query = Program::new(&format!(":CHANnel1:SCALe 0.5;{VPP}"));
            assert!(s.poll_program(&mut ui, &cv, &mut query).is_none(), "the change is not published yet");
            step(&mut ui);
            assert_ne!(ui.m.hw_stamp, old, "the step moved the stamp");
            shared.lock().unwrap().queue.push_back(deep(2, true, 0.4, ui.m.hw_stamp));
            step(&mut ui);
            assert_eq!(ui.meas_shown_frame(), Some((2, true)), "the deep pair frame of the new settings is shown");
            let early = s.poll_program(&mut ui, &cv, &mut query).map(|a| text(Some(a)));
            assert!(early.is_none(), "answered on the pair frame with the raw window before: {early:?} ({background})");
            // the raw window and a pair frame after it in one step: the pair frame is shown, the raw window measured
            // (`step_measure`'s hold)
            shared
                .lock()
                .unwrap()
                .queue
                .extend([deep(3, false, 0.4, ui.m.hw_stamp), deep(4, true, 0.4, ui.m.hw_stamp)]);
            step(&mut ui);
            assert_eq!(ui.meas_shown_frame(), Some((4, true)), "the pair frame after the raw window is shown");
            let answer = value(&text(s.poll_program(&mut ui, &cv, &mut query)));
            assert!((answer - 0.8).abs() < 1e-3, "the raw window of the new settings: {answer} ({background})");
            shared.lock().unwrap().queue.push_back(deep(5, true, 0.4, ui.m.hw_stamp));
            step(&mut ui);
            let mut query = Program::new(VPP);
            let held = s.poll_program(&mut ui, &cv, &mut query).map(|a| value(&text(Some(a))));
            assert!(held.is_some_and(|v| (v - 0.8).abs() < 1e-3), "the value held of these settings: {held:?}");
            crate::deepmeas::force(None);
        }
    }

    /// Break it catches (review of #1026, point 2; #1038): a view read again in STOP after a setting change carries
    /// the stamp of the new settings (`Replay`), not that of its samples; RUN with the query in the same message
    /// released it on that stamp and answered the samples of the settings before. The samples' own stamp
    /// (`Frame::captured`, set by the thread: `hw/stop_tests.rs`) is the one compared.
    #[test]
    fn run_after_a_view_read_again_under_new_settings_does_not_answer_the_samples_before() {
        let (mut s, mut ui, cv, shared) = stepped();
        // a part of a deeper record (not the whole acquisition): STOP reads its views again
        let partial = |seq, amplitude, stamp| {
            let f = capture(seq, false, amplitude, stamp);
            crate::board::Frame { acq: (f.acq.0, 4 * f.acq.1), ..f }
        };
        ui.step(0.05);
        shared.lock().unwrap().queue.push_back(partial(1, 0.25, ui.m.hw_stamp));
        ui.step(0.05);
        assert!((value(&line(&mut s, &mut ui, &cv, VPP)) - 0.5).abs() < 1e-3);
        ui.m.run = RunState::Stop;
        ui.step(0.05);
        {
            let mut g = shared.lock().unwrap();
            g.final_ack = g.final_req;
            // oos-plus: the thread says that this STOP reads no whole record (`Shared::stop_whole`), else a `*OPC?`
            // waits for it (`Ui::stop_whole_waits`); the views are read again, as this test asks
            g.stop_whole = Some((g.final_req, false));
        }
        ui.step(0.05);
        let old = ui.m.hw_stamp;
        assert_eq!(line(&mut s, &mut ui, &cv, ":CHANnel1:SCALe 0.5;*OPC?"), "1");
        ui.step(0.05);
        assert_ne!(ui.m.hw_stamp, old, "the step moved the stamp");
        // as the thread reads it (`hw/stop.rs`): the samples of the STOP, of the stamp before, under the stamp of the
        // view asked for
        let (captured, fixed_ti) = (Some(old), Some(6250.0));
        let view = crate::board::Frame { captured, fixed_ti, ..partial(2, 0.25, ui.m.hw_stamp) };
        assert!(shared.lock().unwrap().keep_replay(view), "the thread read the view again");
        ui.step(0.05);
        ui.step(0.05);
        assert_eq!(ui.meas_shown_frame(), Some((2, false)), "the view read again is the record shown");
        let mut query = Program::new(&format!(":RUN;{VPP}"));
        let early = s.poll_program(&mut ui, &cv, &mut query).map(|a| text(Some(a)));
        assert!(early.is_none(), "answered on RUN with the samples of the settings before: {early:?}");
        ui.step(0.05);
        assert!(s.poll_program(&mut ui, &cv, &mut query).is_none(), "no capture of the new settings yet");
        shared.lock().unwrap().queue.push_back(partial(3, 0.4, ui.m.hw_stamp));
        ui.step(0.05);
        assert!((value(&text(s.poll_program(&mut ui, &cv, &mut query))) - 0.8).abs() < 1e-3);
        crate::deepmeas::force(None);
    }

    /// Break it catches: a STOPped record waited for after a setting change, which no capture follows (ADR 0109: in
    /// STOP the record shown is the one measured).
    #[test]
    fn in_stop_a_setting_change_measures_the_record_shown() {
        let (mut s, mut ui, cv) = running();
        ui.m.run = RunState::Stop;
        let mut query = Program::new(&format!(":CHANnel1:SCALe 0.5;{VPP}"));
        let answer = text(s.poll_program(&mut ui, &cv, &mut query));
        assert!((value(&answer) - 0.5).abs() < 1e-6, "{answer}");
    }

    /// Host-side model of a running session whose board reports the FPGA's Average (16 records), CH1 alone at 1 us/div:
    /// the frames come through the step's simulated queue, `capture` made as an average frame with `hw_avg` set. Nothing
    /// here ran on a unit; that the FPGA's average behaves this way is not yet verified on hardware.
    fn averaged() -> (Scpi, Ui, Canvas, crate::board::HwShared) {
        let (s, mut ui, cv, shared) = stepped();
        (ui.m.acq, ui.m.avg_hw, ui.m.avg_count) = (AcqMode::Average, true, 16);
        use crate::board::Board as _;
        assert!(crate::board::board().avg_hw(&ui.m), "the FPGA averages these settings");
        (s, ui, cv, shared)
    }

    fn averaged_capture(seq: u64, amplitude: f32, stamp: u64) -> crate::board::Frame {
        crate::board::Frame { hw_avg: true, ..capture(seq, false, amplitude, stamp) }
    }

    /// Break it catches (stale Average), as a host test of the logic: the value of an average frame read before a
    /// setting change answered as the new settings' one. A frame built under the settings before (it carries their
    /// stamp) is the record shown until the change is published and for as long as the new settings' first average
    /// has not come; a late frame of the old stamp, which the thread read before it saw the change, does not release
    /// the query either. Only an average of the new settings answers. The frames are simulated; how the FPGA's average
    /// delivers them is not yet verified on hardware.
    #[test]
    fn a_hardware_average_before_a_setting_change_is_not_answered_after_it() {
        let (mut s, mut ui, cv, shared) = averaged();
        ui.step(0.05);
        let old = ui.m.hw_stamp;
        shared.lock().unwrap().queue.push_back(averaged_capture(1, 0.25, old));
        ui.step(0.05);
        assert_eq!(ui.meas_shown_frame(), Some((1, false)), "the average is the record shown");
        let answer = value(&line(&mut s, &mut ui, &cv, VPP));
        assert!((answer - 0.5).abs() < 1e-3, "the average of the settings shown answers: {answer}");
        let mut query = Program::new(&format!(":CHANnel1:SCALe 0.5;{VPP}"));
        assert!(s.poll_program(&mut ui, &cv, &mut query).is_none(), "the change is not published yet");
        ui.step(0.05);
        assert_ne!(ui.m.hw_stamp, old, "the step moved the stamp");
        assert!(s.poll_program(&mut ui, &cv, &mut query).is_none(), "the average is of the settings before");
        assert!(ui.fact_pair(0, WaveId::Ch(0), WaveId::Ch(0)).is_nan(), "nor is a pair of it answered");
        // the thread's average read before it saw the change, delivered after it
        shared.lock().unwrap().queue.push_back(averaged_capture(2, 0.25, old));
        ui.step(0.05);
        let early = s.poll_program(&mut ui, &cv, &mut query).map(|a| text(Some(a)));
        assert!(early.is_none(), "answered with an average of the settings before: {early:?}");
        shared.lock().unwrap().queue.push_back(averaged_capture(3, 0.4, ui.m.hw_stamp));
        ui.step(0.05);
        let answer = value(&text(s.poll_program(&mut ui, &cv, &mut query)));
        assert!((answer - 0.8).abs() < 1e-3, "the average of the new settings: {answer}");
        crate::deepmeas::force(None);
    }

    /// Break it catches (stale Average): a SINGLE pressed again with the same settings, which the hardware average
    /// starts over for (`hw_avg_restart`), answering the average of the press before. The press moves the stamp and
    /// asks the thread to clear its average; the query waits for the average of the new press.
    #[test]
    fn a_new_single_does_not_answer_the_hardware_average_of_the_press_before() {
        let (mut s, mut ui, cv, shared) = averaged();
        ui.m.trig_mode = TrigMode::Single;
        ui.step(0.05);
        shared.lock().unwrap().queue.push_back(averaged_capture(1, 0.25, ui.m.hw_stamp));
        ui.step(0.05);
        let answer = value(&line(&mut s, &mut ui, &cv, VPP));
        assert!((answer - 0.5).abs() < 1e-3, "the average of the press shown: {answer}");
        // the press is over, a new one arms
        ui.m.run = RunState::Stop;
        ui.step(0.05);
        let (stamp, clear) = (ui.m.hw_stamp, shared.lock().unwrap().avg_clear);
        ui.m.run = RunState::Run;
        let mut query = Program::new(VPP);
        ui.step(0.05);
        assert_ne!(ui.m.hw_stamp, stamp, "the new press moved the stamp");
        assert!(shared.lock().unwrap().avg_clear > clear, "the thread is asked to clear its average");
        let early = s.poll_program(&mut ui, &cv, &mut query).map(|a| text(Some(a)));
        assert!(early.is_none(), "answered with the average of the press before: {early:?}");
        shared.lock().unwrap().queue.push_back(averaged_capture(2, 0.4, ui.m.hw_stamp));
        ui.step(0.05);
        let answer = value(&text(s.poll_program(&mut ui, &cv, &mut query)));
        assert!((answer - 0.8).abs() < 1e-3, "the average of the new press: {answer}");
        crate::deepmeas::force(None);
    }
}
