// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! oos-plus: a STOP waits for its whole stored record when the thread reads it (`Shared::stop_whole`,
//! `Stop::whole_until`), so that a `*OPC?` after the STOP and a RAW read get every native sample. Called from the
//! RUN/STOP edges of `acquire.rs`. Also whether a STOP reads the stored record again at all (`stop_replay_ok`), out of
//! acquire.rs, which the ratchet holds under 2000 lines.

use super::*;

/// Whether the raw record `r` holds the whole acquisition: samples, not min/max pairs, and every point of the memory
/// (`Frame::acq`). A view read again from the memory then holds nothing it does not; a window of a deep record does not.
pub(super) fn raw_whole(r: &Record) -> bool {
    r.raw.as_ref().is_some_and(|x| {
        let len = x.frame.ch.iter().map(Vec::len).max().unwrap_or(0);
        !x.frame.envelope && x.frame.dt > 0.0 && len > 0 && len >= x.frame.acq.1
    })
}

impl Ui {
    /// STOP, the final frame in place: from here the STOP waits for the whole stored record when the thread reads it
    /// (`stop_whole_tick`).
    pub(super) fn stop_whole_begin(&mut self) {
        self.stop.whole_until = Some(self.now + STOP_WHOLE_WAIT);
        self.stop_whole_tick();
    }

    /// STOP: a whole record of every native sample is still to come from the thread (`Shared::stop_whole`): the views
    /// are read again, the record of the STOP does not hold the whole acquisition yet, and the thread has said it reads
    /// it (or has not said anything for this STOP yet).
    pub(super) fn stop_whole_waits(&self) -> bool {
        self.m.run == RunState::Stop
            && self.stop_replay_ok()
            // the record of the STOP, or before the views took it (`stop_replay`), the record it will be
            && !self.stop.raw.as_ref().or(self.last[0].as_ref()).is_some_and(raw_whole)
            && self.src.hw_stop_whole(self.stop.final_req) != Some(false)
    }

    /// STOP waiting for its whole record (`Stop::whole_until`): the STOP's operation ends when it is in place or none
    /// comes; at the time limit the wait ends unanswered, and a `*OPC?` still waiting is cancelled (-410), as at the
    /// final frame.
    pub(super) fn stop_whole_tick(&mut self) {
        let Some(t) = self.stop.whole_until else { return };
        if !self.stop_whole_waits() {
            self.stop.whole_until = None;
            self.scpi_finish_operation(OperationToken::Stop(self.stop.final_req));
        } else if self.now > t {
            self.stop.whole_until = None;
        }
    }

    /// The screen refuses records of the hardware: a protocol trigger in Normal or Single (the hardware fires on every
    /// edge of the line, the decoder decides) or a zone trigger tested in software. Then the newest frame in the ring at
    /// a STOP is, as a rule, one that was refused, not the record shown: it must not be read again in its place. With
    /// the zone trigger of the hardware (`zone_hw_active`) every frame in the ring has passed, and the STOP reads it.
    fn records_refused(&self) -> bool {
        let zones = self.m.zones.iter().any(|z| z.usable()) && !self.zone_hw_active();
        (self.m.trig_type == TrigType::Bus && self.m.trig_mode != TrigMode::Auto) || zones
    }

    /// Whether the records after a STOP are read again from the stored record (`stop_replay`).
    pub(super) fn stop_replay_ok(&self) -> bool {
        self.src.is_hw()
            && board().slow_mode(&self.m) == crate::board::Slow::Off
            && !self.m.la_on()
            && self.m.segments == 0
            && self.history.pos.is_none()
            && !self.records_refused()
            && !self.loaded_record
            && self.last[0].as_ref().is_some_and(|r| r.raw.is_some())
    }
}
