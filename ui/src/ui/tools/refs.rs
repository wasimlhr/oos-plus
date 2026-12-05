// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! The reference slots as the menus and SCPI see them: their files (export, import, load), and per slot whether
//! it is shown, its source, scale, offset, colour and label. A new setting of a reference slot goes here.

use super::*;

/// The Reference page as the screen keeps it (ADR 0062).
#[derive(Default)]
pub(in crate::ui) struct RefPage {
    /// the reference the Slot rows work on
    pub sel: usize,
    /// the channel Save copies into the slot while the slot is empty (Item::RefSrc, `:REFerence:SOURce`)
    pub src: usize,
    /// the math channel Save copies instead of a channel (`:REFerence:SOURce MATH1`): its result as it is now, a
    /// record to give to the Eye or a decoder
    pub math: Option<usize>,
    /// the files the Import slot picker is showing
    pub files: Vec<std::path::PathBuf>,
}

impl Ui {
    /// File of a reference slot, beside the setups.
    fn ref_path(&self) -> std::path::PathBuf {
        self.setup_path().with_file_name(format!("ref{}.csv", self.ref_page.sel + 1))
    }

    /// Waveforms Import slot can open: the slot's own files, then Storage. Same extensions as `load`.
    pub(in crate::ui) fn ref_wave_candidates(&self) -> Vec<std::path::PathBuf> {
        let slot = self.ref_page.sel + 1;
        let mut v = Vec::new();
        let mut add = |p: std::path::PathBuf| {
            if p.is_file() && !v.iter().any(|q| q == &p) {
                v.push(p);
            }
        };
        if let Some(dir) = self.setup_path().parent() {
            for ext in crate::store::WAVE_EXTS {
                add(dir.join(format!("ref{}.{ext}", slot)));
            }
        }
        if let Ok(rd) = std::fs::read_dir(self.save_dir()) {
            let mut files: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
            files.sort();
            for p in files {
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                if crate::store::WAVE_EXTS.iter().any(|e| *e == ext) {
                    add(p);
                }
            }
        }
        // a stick: its waveform files wherever they lie, three folders deep, and not only those in the folder the
        // scope saves to (the owner, from the unit: a stick was in and nothing on it could be opened)
        if self.stick.mounted {
            if let Some(stick) = std::path::Path::new(crate::store::USB_DIR).parent() {
                for p in crate::store::wave_files_under(stick, 3, crate::store::STICK_FILES) {
                    add(p);
                }
            }
        }
        v
    }

    /// The reference of the Slot row as CSV: Time (s),Volts.
    pub(in crate::ui) fn ref_export(&mut self) {
        self.ref_export_to(None)
    }

    /// `ref_export` to a file of the caller (SCPI `:REFerence:EXPort "path"`), or beside the setups.
    pub(in crate::ui) fn ref_export_to(&mut self, path: Option<std::path::PathBuf>) {
        let Some(r) = &self.refs[self.ref_page.sel] else { return self.toast("That slot is empty") };
        let mut t = String::from("Time (s),Volts\n");
        for (k, v) in r.v.iter().enumerate() {
            t.push_str(&format!("{:.12e},{}\n", r.t0 + k as f64 * r.dt, v));
        }
        let p = path.unwrap_or_else(|| self.ref_path());
        let res = crate::store::write(&p, t.as_bytes());
        self.toast_saved(&p, res);
    }

    /// Opens a captured waveform into the selected R slot.
    pub(in crate::ui) fn ref_import(&mut self) {
        let slot = self.ref_page.sel + 1;
        if let Some(dir) = self.setup_path().parent() {
            for ext in crate::store::WAVE_EXTS {
                let p = dir.join(format!("ref{}.{ext}", slot));
                if p.is_file() {
                    return self.ref_load_path(&p);
                }
            }
        }
        self.ref_page.files = self.ref_wave_candidates();
        match self.ref_page.files.len() {
            0 => self.toast("No CSV, BIN, WFM, TRC, ISF, TR0 or WFMX in storage"),
            1 => {
                let p = self.ref_page.files[0].clone();
                self.ref_load_path(&p);
            }
            _ => self.open_picker(Item::RefImport),
        }
    }

    /// Studio "Load file…" into slot R<n>: the desktop build opens its native file explorer (the destination is the
    /// slot), the scope lists the waveform files of its storage and loads the one that is tapped.
    pub(in crate::ui) fn studio_load_file(&mut self, slot: usize) {
        self.ref_page.sel = slot.min(NREF - 1);
        if self.workspace.desktop_panel.is_some() {
            self.cancel_bus_candidate(true);
            self.workflow_epoch = self.workflow_epoch.wrapping_add(1);
            self.close_menu();
            self.load_slot_ask = false;
            self.load_destination = Some(self.ref_page.sel);
            self.open_wave_request = true;
            return;
        }
        self.ref_page.files = self.ref_wave_candidates();
        if self.ref_page.files.is_empty() {
            self.toast("No CSV, BIN, WFM, TRC, ISF, TR0 or WFMX in storage");
        } else {
            self.open_picker(Item::RefImport);
        }
    }

    /// Reference > Load file: a waveform file into the Slot row's reference. The desktop build asks with its file
    /// dialog; the scope has none and takes the file from storage, as Import slot does.
    pub(in crate::ui) fn ref_load(&mut self) {
        #[cfg(windows)]
        self.request_waveform_into(self.ref_page.sel);
        #[cfg(not(windows))]
        self.ref_import();
    }

    pub(in crate::ui) fn ref_load_path(&mut self, path: &std::path::Path) {
        match self.ref_load_quiet(path) {
            Ok(left_out) => {
                self.toast(&format!("R{} loaded from {}", self.ref_page.sel + 1, crate::store::file_name(path)));
                self.toast_left_out(&left_out);
            }
            Err(error) => self.toast(&error),
        }
    }

    /// The Slot row: R1 is 0.
    pub(crate) fn ref_slot(&self) -> usize {
        self.ref_page.sel
    }

    pub(crate) fn ref_slot_set(&mut self, slot: usize) -> bool {
        if slot >= NREF {
            return false;
        }
        self.ref_page.sel = slot;
        true
    }

    /// Whether the selected slot is drawn. None when it is empty.
    #[cfg(test)]
    pub(crate) fn ref_shown(&self) -> Option<bool> {
        self.refs.get(self.ref_page.sel).and_then(|r| r.as_ref()).map(|r| r.on)
    }

    pub(crate) fn ref_show_set(&mut self, on: bool) -> bool {
        let Some(r) = self.refs.get_mut(self.ref_page.sel).and_then(|r| r.as_mut()) else { return false };
        r.on = on;
        true
    }

    /// Whether slot `slot` is drawn. None when it is empty or out of range.
    pub(crate) fn ref_shown_slot(&self, slot: usize) -> Option<bool> {
        self.refs.get(slot).and_then(|r| r.as_ref()).map(|r| r.on)
    }

    pub(crate) fn ref_show_slot(&mut self, slot: usize, on: bool) -> bool {
        if self.refs.get(slot).is_none_or(Option::is_none) {
            return false;
        }
        self.ref_page.sel = slot;
        self.ref_show_set(on)
    }

    /// Channel a `:REFerence:SAVE` of this slot copies. A saved slot remembers its own source.
    pub(crate) fn ref_source_of(&self, slot: usize) -> usize {
        self.refs.get(slot).and_then(|r| r.as_ref()).map(|r| r.src).unwrap_or(if slot == self.ref_page.sel {
            self.ref_page.src
        } else {
            0
        })
    }

    /// The math channel the selected slot saves, when its source is one (`ref_math_set`).
    pub(crate) fn ref_math_of(&self, slot: usize) -> Option<usize> {
        self.ref_page.math.filter(|_| slot == self.ref_page.sel)
    }

    /// A save of `slot` copies the result of math channel `k` (not an FFT, which is no record in time).
    pub(crate) fn ref_math_set(&mut self, slot: usize, k: usize) -> bool {
        if slot >= NREF || k >= NMATH || matches!(self.m.math_ch(k).op, MathOp::Off | MathOp::Fft) {
            return false;
        }
        self.ref_page.sel = slot;
        self.ref_page.math = Some(k);
        true
    }

    pub(crate) fn ref_source_set(&mut self, slot: usize, ch: usize) -> bool {
        if slot >= NREF || ch >= n_ch() {
            return false;
        }
        self.ref_page.sel = slot;
        self.ref_page.math = None;
        self.ref_page.src = ch;
        if let Some(r) = self.refs.get_mut(slot).and_then(|r| r.as_mut()) {
            r.src = ch;
        }
        true
    }

    pub(crate) fn ref_vscale(&self, slot: usize) -> Option<f32> {
        self.refs.get(slot).and_then(|r| r.as_ref()).map(|r| r.vpd)
    }

    pub(crate) fn ref_vscale_set(&mut self, slot: usize, vpd: f32) -> bool {
        self.ref_edit(slot, vpd.is_finite() && vpd > 0.0, |r| r.vpd = vpd)
    }

    pub(crate) fn ref_voffset(&self, slot: usize) -> Option<f32> {
        self.refs.get(slot).and_then(|r| r.as_ref()).map(|r| r.offset)
    }

    pub(crate) fn ref_voffset_set(&mut self, slot: usize, offset: f32) -> bool {
        self.ref_edit(slot, offset.is_finite(), |r| r.offset = offset)
    }

    pub(crate) fn ref_color(&self, slot: usize) -> Option<usize> {
        self.refs.get(slot).and_then(|r| r.as_ref()).map(|r| r.color)
    }

    pub(crate) fn ref_color_set(&mut self, slot: usize, color: usize) -> bool {
        self.ref_edit(slot, color < REF_COLORS.len(), |r| r.color = color)
    }

    /// `:REFerence:RESet`: offset back to zero, scale back to the source channel.
    pub(crate) fn ref_reset_scale(&mut self, slot: usize) -> bool {
        if slot >= NREF {
            return false;
        }
        let Some(src) = self.refs.get(slot).and_then(|r| r.as_ref()).map(|r| r.src) else { return false };
        let vpd = self.m.ch[src.min(n_ch() - 1)].volts_per_div();
        {
            let Some(r) = self.refs.get_mut(slot).and_then(|r| r.as_mut()) else { return false };
            r.offset = 0.0;
            r.vpd = vpd.max(1e-9);
        }
        self.measure_refs();
        true
    }

    pub(crate) fn ref_label(&self, slot: usize) -> Option<String> {
        self.refs.get(slot).and_then(|r| r.as_ref()).map(|r| r.label.clone())
    }

    pub(crate) fn ref_label_set(&mut self, slot: usize, label: String) -> bool {
        self.ref_edit(slot, true, |r| r.label = label)
    }

    /// With a `valid` value and a reference in `slot`: selects the slot, changes the reference with `set`, true.
    fn ref_edit(&mut self, slot: usize, valid: bool, set: impl FnOnce(&mut RefWave)) -> bool {
        if slot >= NREF || !valid {
            return false;
        }
        let Some(r) = self.refs.get_mut(slot).and_then(|r| r.as_mut()) else { return false };
        self.ref_page.sel = slot;
        set(r);
        true
    }

    /// One slot emptied (the chip action "Clear slot").
    pub(crate) fn ref_clear_slot(&mut self, i: usize) {
        if i < NREF {
            self.refs[i] = None;
            self.ref_drop_measurements(Some(i));
        }
        self.measure_refs();
        self.analyzer_update();
        self.relayout();
    }

    /// Empties every reference slot, the same as Clear all.
    pub(crate) fn ref_clear_all(&mut self) {
        self.refs = std::array::from_fn(|_| None);
        self.ref_drop_measurements(None);
        self.measure_refs();
        self.analyzer_update();
    }

    /// The readouts of a cleared slot (`None`: of every slot) go with it: an import adds Vpp, Freq, RMS and Rise of its
    /// first slot, and those rows stayed as "----" after the clear (unit 2026-11-16). The catalogue's rows too (Eye
    /// Height, Bit High, ...), which stayed as "R1 empty", and a source that was the slot.
    fn ref_drop_measurements(&mut self, slot: Option<usize>) {
        let gone = |w: &WaveId| matches!(w, WaveId::Ref(i) if slot.is_none_or(|s| s == *i));
        let before = self.m.meas.len() + self.m.meas2.len() + self.m.cat.len();
        self.m.meas.retain(|(_, w)| !gone(w));
        self.m.meas2.retain(|(_, a, b)| !gone(a) && !gone(b));
        self.m.cat.retain(|&(id, a, b, c, d)| {
            let sources = [a, b, c, d];
            crate::ui::meascatalog::cat_from(id)
                .is_none_or(|def| !crate::ui::meascatalog::catalog_roles(def).iter().any(|&r| gone(&sources[r])))
        });
        for src in [&mut self.sources.a, &mut self.sources.b] {
            if gone(src) {
                *src = WaveId::Ch(0);
            }
        }
        if before != self.m.meas.len() + self.m.meas2.len() + self.m.cat.len() {
            self.clear_measurement_statistics();
        }
        self.ensure_meas_own();
    }

    /// Writes the Source channel into the selected slot.
    pub(crate) fn ref_save_slot(&mut self) -> Result<(), String> {
        if let Some(k) = self.ref_page.math {
            return self.ref_save_math(k);
        }
        let c = self.ref_page.src;
        let rec = self.last[0].clone();
        let Some(r) = rec.as_ref().filter(|r| c < r.ch.len() && !r.ch[c].is_empty()) else {
            return Err("source channel has no data".into());
        };
        let (v, dt) = self.meas_wave(r, c);
        if v.len() < 2 || !(dt > 0.0) {
            return Err("source channel has no data".into());
        }
        let w = self.ref_of_channel(r, c, v, dt);
        self.ref_put(self.ref_page.sel, w);
        Ok(())
    }

    /// The result of math channel `k` into the selected slot, at the math record's own interval, with the channel's
    /// scale and offset. A reference is a stored record, so what the Eye or a decoder reads from it does not follow the
    /// next acquisition: save again after one.
    fn ref_save_math(&mut self, k: usize) -> Result<(), String> {
        let Some((v, dt, t0)) = self.math_view(k) else {
            return Err("math result is not ready (off, an FFT, or still computing)".into());
        };
        if v.len() < 2 || !(dt > 0.0) {
            return Err("math result has no data".into());
        }
        let c = self.m.math_ch(k);
        let scales = math_scales();
        let input = self.math_record(k).ok().flatten().map_or(Default::default(), |s| s.input);
        let w = RefWave {
            input,
            src: 0,
            color: 0,
            label: format!("M{}", k + 1),
            t0,
            dt,
            v,
            vpd: scales[c.scale.min(scales.len() - 1)] as f32,
            offset: c.offset,
            on: true,
        };
        let slot = self.ref_page.sel;
        self.ref_put(slot, w);
        self.m.deskew_ref[slot] = 0.0; // a math result carries the deskew of its sources already
        Ok(())
    }

    /// The math channel whose result reference slot `slot` holds a copy of (`ref_math_slot`), if it does.
    pub(crate) fn ref_math_index(&self, slot: usize) -> Option<usize> {
        let w = self.refs.get(slot)?.as_ref()?;
        let k: usize = w.label.strip_prefix('M')?.parse().ok()?;
        (w.src == 0 && (1..=crate::math::NMATH).contains(&k)).then(|| k - 1)
    }

    /// The hidden copy a measurement or cursor made of a math channel (`ref_math_slot`) follows the math result: after an
    /// acquisition it holds the new one, so the row reads the trace now and not the one it was made from. A copy the user
    /// shows is a stored snapshot and stays as it was saved. True when a copy took a new result.
    pub(in crate::ui) fn ref_math_follow(&mut self) -> bool {
        let mut moved = false;
        for slot in 0..NREF {
            let Some(k) = self.ref_math_index(slot).filter(|_| self.refs[slot].as_ref().is_some_and(|w| !w.on)) else {
                continue;
            };
            let Some((v, dt, t0)) = self.math_view(k).filter(|(v, dt, _)| v.len() >= 2 && *dt > 0.0) else { continue };
            if let Some(w) = self.refs[slot].as_mut().filter(|w| !std::sync::Arc::ptr_eq(&w.v, &v)) {
                (w.v, w.dt, w.t0) = (v, dt, t0);
                moved = true;
            }
        }
        moved
    }

    /// The slot that holds a copy of math channel `k`, if one does (it is not made: a query must not change the refs).
    pub(crate) fn ref_math_held(&self, k: usize) -> Option<usize> {
        let label = format!("M{}", k + 1);
        self.refs.iter().position(|r| r.as_ref().is_some_and(|w| w.label == label && w.src == 0))
    }

    /// Math channel `k`'s result as a reference a cursor can read: the slot that already holds a copy of it, else the
    /// first free one, filled the way Save does (`ref_save_math`). Err when the result is not ready or every slot is
    /// taken by something else.
    pub(crate) fn ref_math_slot(&mut self, k: usize) -> Result<usize, String> {
        let label = format!("M{}", k + 1);
        let held = self.refs.iter().position(|r| r.as_ref().is_some_and(|w| w.label == label && w.src == 0));
        let Some(slot) = held.or_else(|| self.refs.iter().position(Option::is_none)) else {
            return Err("every reference slot is in use".into());
        };
        // a copy made only so that a measurement or a cursor can read the math trace stays hidden: shown, it draws an
        // R<n> nobody asked for and makes Studio offer SIM (`sim_shown_refs`); a copy the user already shows stays shown
        let shown = held.and_then(|s| self.refs[s].as_ref()).is_some_and(|w| w.on);
        let keep = std::mem::replace(&mut self.ref_page.sel, slot);
        let done = self.ref_save_math(k);
        self.ref_page.sel = keep;
        if let Some(w) = self.refs[slot].as_mut().filter(|_| done.is_ok()) { w.on = shown; }
        done.map(|()| slot)
    }

    /// The reference of channel `c` of record `r`: its samples `v` at interval `dt` (`meas_wave`), starting where the
    /// record or, for a raw read longer than the screen's, the raw record starts; the channel's scale and offset.
    pub(in crate::ui) fn ref_of_channel(&self, r: &Record, c: usize, v: Vec<f32>, dt: f64) -> RefWave {
        let t0 = if v.len() > r.ch[c].len() { r.raw.as_ref().map(|x| x.t0).unwrap_or(r.t0) } else { r.t0 };
        RefWave {
            input: self.wave_input(r, WaveId::Ch(c)),
            src: c,
            color: 0,
            label: String::new(),
            t0,
            dt,
            v: v.into(),
            vpd: self.m.ch[c].volts_per_div(),
            offset: self.m.ch[c].offset,
            on: true,
        }
    }

    /// `w` into reference slot `slot`, with the deskew of its channel; the measurements and analysers follow.
    pub(in crate::ui) fn ref_put(&mut self, slot: usize, w: RefWave) {
        self.m.deskew_ref[slot] = self.m.deskew_ch[w.src];
        self.refs[slot] = Some(w);
        self.measure_refs();
        self.analyzer_update();
    }

    /// `refN` beside the setups, in `WAVE_EXTS` order. The first file that is there is the one loaded.
    pub(crate) fn ref_import_slot(&mut self) -> Result<(), String> {
        let slot = self.ref_page.sel + 1;
        let Some(dir) = self.setup_path().parent().map(|d| d.to_path_buf()) else {
            return Err(format!("missing ref{slot}"));
        };
        for ext in crate::store::WAVE_EXTS {
            let p = dir.join(format!("ref{slot}.{ext}"));
            if p.is_file() {
                return self.ref_load_file(&p);
            }
        }
        Err(format!("missing ref{slot} waveform"))
    }

    /// Loads a waveform into the selected slot.
    /// A relative path is beside the setups. A missing file starts with `missing `.
    pub(crate) fn ref_load_named(&mut self, path: &str) -> Result<(), String> {
        let raw = path.trim().trim_matches('"');
        if raw.is_empty() {
            return Err("no file".into());
        }
        let p = std::path::Path::new(raw);
        let p = if p.is_absolute() {
            p.to_path_buf()
        } else {
            // beside the setups, as ever; else in the save folder, where a waveform or a reference saved under a name
            // lies (`:REFerence:EXPort "a.csv"` then `:REFerence:LOAD "a.csv"` did not find its own file)
            let beside = self.setup_path().parent().map(|d| d.join(p)).unwrap_or_else(|| p.to_path_buf());
            let saved = self.save_dir().join(p);
            if !beside.exists() && saved.exists() {
                saved
            } else {
                beside
            }
        };
        self.ref_load_file(&p)
    }

    /// Loads the file `p` into the selected slot; its message names what of the file was not read.
    fn ref_load_file(&mut self, p: &std::path::Path) -> Result<(), String> {
        let left_out = self.ref_load_quiet(p)?;
        self.toast_left_out(&left_out);
        Ok(())
    }

    /// `ref_load_file` for a caller with a message of its own: what was not read (`store::parse_wave_noted`).
    fn ref_load_quiet(&mut self, p: &std::path::Path) -> Result<String, String> {
        let bytes = crate::store::read_waveform_file(p)?;
        // read where it lies: a waveform kept in two files finds its other file beside it
        let (traces, left_out) = crate::store::parse_wave_at(&bytes, p)?;
        self.commit_waveform_traces(traces, &crate::store::file_name(p), false)?;
        Ok(left_out)
    }
}
