// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! The analysers' menu entries: labels, values, options, the knob and activation of the items of the spectrum,
//! power, Identify and the other analyser pages (`Ui::ana_*`), with their lists and 1-2-5 ladders. A new item gets
//! its case in each `ana_*` function here.

use super::*;
use crate::ui::menu_text::on_off;

const FIND_LABELS: [&str; 8] = ["1", "2", "3", "4", "5", "6", "7", "8"];

use crate::settings::spectrum::freq_step as step_ladder;

/// The highest value of the frequency ladder (the end of Center, Span and RBW).
pub(in crate::ui) const FREQ_TOP: f64 = 5e9;

/// 1-2-5 frequency ladder 1 Hz .. 5 GHz (0 = full span / auto RBW in front).
fn freq_ladder() -> Vec<f64> {
    crate::model::decades(0, 10, true)
}

impl Ui {
    /// Remote view changes must refresh stopped references too: there may be no
    /// next acquisition to build the newly opened analyser's results.
    pub(crate) fn set_analysis_view(&mut self, view: AView) {
        self.m.view = view;
        self.relayout();
        self.analyzer_update();
    }

    pub(in crate::ui) fn ana_kind(it: Item) -> Option<Kind> {
        Some(match it {
            Item::SpecSpan | Item::SpecRbw | Item::EyeRate | Item::EyePll | Item::PowRef => Kind::Value,
            Item::SpecPeak
            | Item::SpecLimitSet
            | Item::SpecLimitClear
            | Item::EyeClear
            | Item::EyeAct
            | Item::IdentifyAct => Kind::Action,
            Item::ProtoWatch => Kind::Choice,
            // a finding is a row with its summary as the only option: tapping it applies it
            Item::IdFind(_) => Kind::Choice,
            Item::SpecOn
            | Item::SpecSrc
            | Item::SpecHarm
            | Item::EyeOn
            | Item::EyeSrc
            | Item::EyeB
            | Item::EyeRail
            | Item::PowOn
            | Item::PowV
            | Item::PowI
            | Item::PowVin
            | Item::PowClk => Kind::Choice,
            _ => return None,
        })
    }

    pub(in crate::ui) fn ana_label(it: Item) -> Option<&'static str> {
        Some(match it {
            Item::Open(MenuId::Spectrum) => "Spectrum",
            Item::Open(MenuId::Eye) => "Eye / jitter",
            Item::Open(MenuId::Power) => "Power analysis",
            Item::IdentifyAct => "Identify",
            Item::ProtoWatch => "Protocol watch",
            Item::SpecOn | Item::EyeOn | Item::PowOn => "View",
            Item::SpecSrc | Item::EyeSrc => "Source",
            Item::SpecSpan => "Span",
            Item::SpecHarm => "Harmonics",
            Item::SpecRbw => "RBW",
            Item::SpecPeak => "Centre on peak",
            Item::SpecLimitSet => "Limit from trace",
            Item::SpecLimitClear => "Clear limit",
            Item::EyeAct => "Auto Eye/Jitter",
            Item::EyeRate => "Bit rate",
            Item::EyeB => "Clock",
            Item::EyeRail => "Rail",
            Item::EyePll => "PLL bandwidth",
            Item::EyeClear => "Clear eye",
            Item::PowV => "Voltage",
            Item::PowI => "Current",
            Item::PowVin => "Input",
            Item::PowRef => "Reference",
            Item::PowClk => "Clock",
            Item::IdFind(k) => FIND_LABELS[k.min(7)],
            _ => return None,
        })
    }

    pub(in crate::ui) fn ana_value(&self, it: Item) -> Option<String> {
        let m = &self.m;
        Some(match it {
            Item::SpecOn => on_off(m.view == AView::Spectrum),
            Item::ProtoWatch => on_off(self.azr.watch),
            Item::EyeOn => on_off(m.view == AView::Eye),
            Item::PowOn => on_off(m.view == AView::Power),
            Item::SpecSrc => self.wave_name(m.spec_src),
            Item::EyeSrc => self.wave_name(m.eye_src),
            Item::PowV => self.wave_name(m.pw_v),
            Item::PowI => self.wave_name(m.pw_i),
            Item::SpecSpan if m.spec_span > 0.0 => si_short(m.spec_span, "Hz"),
            Item::SpecSpan if self.spec_follows() && self.azr.spec_stop > 0.0 => {
                format!("Auto {}", si_short(self.azr.spec_stop, "Hz"))
            }
            Item::SpecSpan => "Full".into(),
            Item::SpecHarm => panes::harm_names()[m.spec_harm.min(PANE_HARMS.len() - 1)].clone(),
            Item::SpecRbw => match &self.azr.spec {
                Some(s) if m.spec_rbw == 0.0 => format!("Auto {}", si_short(s.rbw, "Hz")),
                _ if m.spec_rbw == 0.0 => "Auto".into(),
                _ => si_short(m.spec_rbw, "Hz"),
            },
            Item::EyeRate => {
                if m.eye_from_record && m.eye_rate > 0.0 {
                    format!("{} from record", si_short(m.eye_rate, "b/s"))
                } else if m.eye_rate == 0.0 {
                    "Auto".into()
                } else {
                    si_short(m.eye_rate, "b/s")
                }
            }
            Item::EyeB => m.eye_b.map(|id| self.wave_name(id)).unwrap_or_else(|| "Off".into()),
            Item::EyeRail => m.eye_rail.map(|id| self.wave_name(id)).unwrap_or_else(|| "Off".into()),
            Item::EyePll => {
                if m.eye_pll_bw > 0.0 {
                    si_short(m.eye_pll_bw, "Hz")
                } else {
                    "auto".into()
                }
            }
            Item::PowVin => m.pw_vin.map(|id| self.wave_name(id)).unwrap_or_else(|| "Off".into()),
            Item::PowRef => m.pw_ref.map(|v| si_short(v, "V")).unwrap_or_else(|| "Top".into()),
            Item::PowClk => m.pw_clk.map(|id| self.wave_name(id)).unwrap_or_else(|| "Off".into()),
            Item::IdFind(k) => self.azr.findings.get(k).map_or(String::new(), |f| {
                // the whole text: the row's button draws it in the largest font that fits
                format!("CH{} {}", f.channels.first().map_or(0, |c| c + 1), f.summary)
            }),
            Item::SpecPeak
            | Item::SpecLimitSet
            | Item::SpecLimitClear
            | Item::EyeClear
            | Item::EyeAct
            | Item::IdentifyAct => String::new(),
            _ => return None,
        })
    }

    pub(in crate::ui) fn ana_options(&self, it: Item) -> Option<Vec<String>> {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect();
        Some(match it {
            Item::SpecOn | Item::EyeOn | Item::PowOn | Item::ProtoWatch => v(&["Off", "On"]),
            Item::SpecSrc | Item::EyeSrc | Item::PowV | Item::PowI => self.wave_names(),
            Item::EyeB | Item::EyeRail | Item::PowVin | Item::PowClk => self.wave_names_opt(),
            Item::SpecHarm => panes::harm_names(),
            Item::IdFind(_) => vec![self.ana_value(it).unwrap_or_default()],
            _ => return None,
        })
    }

    /// Adjusts an analyser item; false = not an analyser item.
    pub(in crate::ui) fn ana_adjust(&mut self, it: Item, d: i32) -> bool {
        if let Item::IdFind(k) = it {
            if let Some(f) = self.azr.findings.get(k).cloned() {
                self.apply_finding(&f);
                self.close_menu();
                self.toast(&format!("Applied: {}", f.summary));
            }
            return true;
        }
        if it == Item::ProtoWatch {
            self.azr.watch = !self.azr.watch;
            self.azr.watch_seen.clear();
            self.azr.watch_t = 0.0;
            return true;
        }
        if matches!(it, Item::SpecSrc | Item::EyeSrc | Item::PowV | Item::PowI) {
            let cur = self.source_item_value(it).unwrap_or(WaveId::Ch(0));
            let next = self.step_wave(cur, d);
            self.ana_set_source(it, Some(next));
            return true;
        }
        if matches!(it, Item::EyeB | Item::EyeRail | Item::PowVin | Item::PowClk) {
            let cur = self.source_item_value(it);
            let next = self.step_wave_opt(cur, d);
            self.ana_set_source(it, next);
            return true;
        }
        let view = crate::ui::analysers::toggle_view;
        // the ladders that remember where a press started (`ranges.rs`), worked out before `m` borrows the model
        let stepped = self.freq_step(it, d);
        let m = &mut self.m;
        match it {
            Item::SpecOn => view(m, AView::Spectrum),
            Item::EyeOn => view(m, AView::Eye),
            Item::PowOn => view(m, AView::Power),
            Item::SpecSpan => m.spec_span = stepped.unwrap_or(m.spec_span),
            Item::SpecRbw => m.spec_rbw = stepped.unwrap_or(m.spec_rbw),
            Item::SpecHarm => {
                m.spec_harm = cycle(m.spec_harm, PANE_HARMS.len(), d);
                self.azr.spec_stop = 0.0;
            }
            Item::EyeRate => {
                m.eye_rate = stepped.unwrap_or(m.eye_rate);
                m.eye_from_record = false;
            }
            Item::EyePll => m.eye_pll_bw = stepped.unwrap_or(m.eye_pll_bw),
            Item::PowRef => {
                let cur = m.pw_ref.unwrap_or(0.0);
                let next = step_ladder(cur, d);
                m.pw_ref = if next == 0.0 { None } else { Some(next) };
            }
            _ => return false,
        }
        self.ana_restart(it);
        true
    }

    /// After a change of the analyser's setting `it`: the averaging and the waterfall start again, the page updates. A
    /// setting of the Spectrum menu also drops the empty rows of the peak list.
    pub(in crate::ui) fn ana_restart(&mut self, it: Item) {
        self.spec_restart();
        if self.spectrum_items().contains(&it) {
            self.azr.peak_rows.fit();
        }
        if let Some(w) = &mut self.azr.wf {
            w.clear();
        }
        self.analyzer_update();
    }

    /// Runs an analyser action; false = not one.
    pub(in crate::ui) fn ana_activate(&mut self, it: Item) -> bool {
        match it {
            Item::SpecLimitSet => {
                let Some(sp) = &self.azr.spec else {
                    self.toast("Spectrum: no data on the source");
                    return true;
                };
                self.azr.limit = Some(spectrum::limit_from(sp, self.m.spec_margin, 8));
                (self.azr.limit_n, self.azr.limit_over, self.azr.limit_worst) = (0, 0, None);
                return true;
            }
            Item::SpecLimitClear => {
                if self.azr.limit.is_none() {
                    self.toast(super::NOTHING_TO_CLEAR);
                } else {
                    self.azr.limit = None;
                    self.toast("Limit cleared");
                }
                return true;
            }
            Item::SpecPeak => {
                if let Some(p) = self.strongest_line() {
                    self.m.spec_center = p.f;
                    if self.m.spec_span == 0.0 {
                        self.m.spec_span = (p.f / 5.0).max(1.0);
                    }
                    self.spec_restart();
                } else {
                    self.toast("No peak yet: open the spectrum first");
                }
            }
            Item::EyeClear => {
                if self.azr.eye.is_none() && self.azr.eye_res.is_none() {
                    self.toast(super::NOTHING_TO_CLEAR);
                } else {
                    self.azr.eye = None;
                    self.azr.eye_res = None;
                    self.azr.page = Default::default();
                    self.toast("Eye cleared");
                }
            }
            Item::EyeAct => {
                self.eye_make();
                return true;
            }
            Item::IdentifyAct => {
                self.identify_now();
                self.open_menu(MenuId::Identify);
            }
            _ => return false,
        }
        true
    }
}

impl Ui {
    /// The value a press of `d` gives the frequency and rate items that start from a setting they do not hold: Auto
    /// (0) steps from the value it shows (the span or resolution bandwidth it works out), a bit rate or bandwidth off
    /// the ladder from where it is, and a press back returns to the start.
    pub(in crate::ui) fn freq_step(&mut self, it: Item, d: i32) -> Option<f64> {
        let l = if it == Item::EyeRate {
            eng_ladder_list(ranges::EYE_RATE.0, ranges::EYE_RATE.1, false)
        } else {
            freq_ladder()[1..].to_vec()
        };
        let l = &l[..];
        let m = &self.m;
        let (cur, shown) = match it {
            Item::SpecSpan => (
                m.spec_span,
                if m.spec_span > 0.0 {
                    m.spec_span
                } else if self.spec_follows() && self.azr.spec_stop > 0.0 {
                    self.azr.spec_stop
                } else {
                    0.0
                },
            ),
            Item::SpecRbw => {
                (m.spec_rbw, if m.spec_rbw > 0.0 { m.spec_rbw } else { self.azr.spec.as_ref().map_or(0.0, |s| s.rbw) })
            }
            Item::EyeRate => (m.eye_rate, m.eye_rate),
            Item::EyePll => (m.eye_pll_bw, m.eye_pll_bw),
            _ => return None,
        };
        // an Auto with a value to show steps from that value; the rungs below the first of the table give the ends
        if shown <= 0.0 {
            // Auto with nothing to show: the first rung up, Auto stays when pressing down
            return Some(if d > 0 { self.ladder_move(it, l[0], d - 1, l) } else { 0.0 });
        }
        let (lo, hi) = match it {
            Item::EyePll => (ranges::EYE_PLL.0, ranges::EYE_PLL.1),
            _ => (l[0], *l.last().unwrap()),
        };
        let band: Vec<f64> = l.iter().copied().filter(|&x| x >= lo * 0.999 && x <= hi * 1.001).collect();
        let to = self.ladder_move(it, shown, d, &band);
        // down from the lowest rung of a setting with an Auto goes back to Auto
        Some(if cur > 0.0 && d < 0 && shown <= band[0] * 1.001 && to <= band[0] { 0.0 } else { to })
    }
}
