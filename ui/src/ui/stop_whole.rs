// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! oos-plus: a STOP waits for its whole stored record when the thread reads it (`Shared::stop_whole`,
//! `Stop::whole_until`), so that a `*OPC?` after the STOP and a RAW read get every native sample. Called from the
//! RUN/STOP edges of `acquire.rs`.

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
}
