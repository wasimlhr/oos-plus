// SPDX-License-Identifier: GPL-2.0-or-later
//! Bounded pair readouts: metadata-only waiters, one job holding shared analyses.
use super::analysis::RefMeasureKey;
use super::tools::{PairKind, MEAS_MAX, PAIRS};
use super::worker::Worker;
use super::*;
use oos_dsp::measure::{
    delay_opts, hold_time_opts, phase_opts, setup_hold_violations_opts, setup_time_opts, skew_opts, Analysis, EdgeSel,
    PairOpts, SearchDir, ToSel,
};
use std::{collections::VecDeque, sync::Arc};

const DIRECT_EDGES: usize = 8_192;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Key {
    kind: usize,
    a: WaveId,
    b: WaveId,
    ai: (RefMeasureKey, usize),
    bi: (RefMeasureKey, usize),
    setup: u64,
    hold: u64,
    /// the row's edge pairing and window (from, to, direction, window)
    pairing: [u64; 3],
}
struct Job {
    key: Key,
    opts: PairOpts,
    a: Arc<Analysis>,
    b: Arc<Analysis>,
    ta: f64,
    tb: f64,
}
#[derive(Default)]
pub(super) struct State {
    cache: VecDeque<(Key, f64)>,
    pending: VecDeque<Key>,
    worker: Option<Worker<Job, (Key, f64)>>,
    submitted: usize,
}

// Only the two mid-edge vectors are needed by pair maths. Copies stay off the
// event thread for long records; jobs retain shared input until they complete.
fn shifted(a: &Analysis, t0: f64) -> Analysis {
    Analysis {
        valid: a.valid,
        rises: a.rises.iter().map(|time| time + t0).collect(),
        falls: a.falls.iter().map(|time| time + t0).collect(),
        ..Default::default()
    }
}
// Setup and hold: A is the data, B the clock (the tiles and SCPI say so); the dsp functions take the clock first.
fn compute(job: &Job) -> f64 {
    let (_, kind, _, _) = PAIRS[job.key.kind];
    let (a, b) = (shifted(&job.a, job.ta), shifted(&job.b, job.tb));
    let o = &job.opts;
    match kind {
        PairKind::Delay => delay_opts(&a, &b, o),
        PairKind::Phase => phase_opts(&a, &b, o),
        PairKind::Skew => skew_opts(&a, &b, o),
        PairKind::Setup | PairKind::SetupBoth => setup_time_opts(&b, &a, o),
        PairKind::Hold | PairKind::HoldBoth => hold_time_opts(&b, &a, o),
        PairKind::SetupAndHold | PairKind::SetupAndHoldBoth => {
            setup_hold_violations_opts(&b, &a, f64::from_bits(job.key.setup), f64::from_bits(job.key.hold), o)
        }
    }
}
/// The edge choice of a pair row as a number for a cache key.
fn pairing_bits(o: &PairOpts) -> [u64; 3] {
    let from = match o.from {
        EdgeSel::Rise => 0u64,
        EdgeSel::Fall => 1,
        EdgeSel::Both => 2,
    };
    let to = match o.to {
        ToSel::Rise => 0u64,
        ToSel::Fall => 1,
        ToSel::Both => 2,
        ToSel::Same => 3,
        ToSel::Opposite => 4,
    };
    let dir = (o.dir == SearchDir::Last) as u64;
    [
        from | to << 4 | dir << 8 | (o.min.is_some() as u64) << 9 | (o.max.is_some() as u64) << 10,
        o.min.unwrap_or(0.0).to_bits(),
        o.max.unwrap_or(0.0).to_bits(),
    ]
}
fn open_worker() -> Worker<Job, (Key, f64)> {
    Worker::spawn("measurement-pairs", |job: Job| {
        let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compute(&job))).unwrap_or(f64::NAN);
        (job.key, value)
    })
    .expect("start bounded pair worker")
}
impl State {
    fn put(&mut self, key: Key, value: f64) {
        self.cache.retain(|(old, _)| *old != key);
        self.cache.push_front((key, value));
        self.cache.truncate(MEAS_MAX);
        self.pending.retain(|old| *old != key);
    }
}
impl Ui {
    /// The edges a pair row pairs: the edge flags of the reading, then the settings of the row.
    pub(super) fn pair_opts(&self, kind: usize, a: WaveId, b: WaveId) -> PairOpts {
        let kind = kind.min(PAIRS.len() - 1);
        let (_, pk, ea, eb) = PAIRS[kind];
        let mut o = match pk {
            PairKind::SetupBoth | PairKind::HoldBoth | PairKind::SetupAndHoldBoth => {
                PairOpts { from: EdgeSel::Both, to: ToSel::Both, dir: SearchDir::First, min: None, max: None }
            }
            PairKind::Setup | PairKind::Hold | PairKind::SetupAndHold => {
                PairOpts { to: ToSel::Both, ..PairOpts::rise_fall(ea, eb) }
            }
            _ => PairOpts::rise_fall(ea, eb),
        };
        let c = self.m.row_cfg(RowKey::Pair(kind, a, b)).unwrap_or_default();
        if let Some(x) = c.from {
            o.from = [EdgeSel::Rise, EdgeSel::Fall, EdgeSel::Both][x.min(2) as usize];
        }
        if let Some(x) = c.to {
            o.to = [ToSel::Rise, ToSel::Fall, ToSel::Both, ToSel::Same, ToSel::Opposite][x.min(4) as usize];
        }
        if let Some(x) = c.dir {
            o.dir = if x == 1 { SearchDir::Last } else { SearchDir::First };
        }
        (o.min, o.max) = (c.wmin.or(o.min), c.wmax.or(o.max));
        o
    }
    fn pair_key(&self, kind: usize, a: WaveId, b: WaveId) -> Option<Key> {
        Some(Key {
            kind: kind.min(PAIRS.len() - 1),
            a,
            b,
            ai: self.measurement_identity(a)?,
            bi: self.measurement_identity(b)?,
            setup: self.m.meas_tsetup.to_bits(),
            hold: self.m.meas_thold.to_bits(),
            pairing: pairing_bits(&self.pair_opts(kind, a, b)),
        })
    }
    pub(super) fn cached_pair(&self, kind: usize, a: WaveId, b: WaveId) -> f64 {
        let (Some((aa, ta)), Some((bb, tb))) = (self.meas_analysis(a), self.meas_analysis(b)) else { return f64::NAN };
        let Some(key) = self.pair_key(kind, a, b) else { return f64::NAN };
        let mut state = self.azr.measure_pairs.borrow_mut();
        if let Some((_, value)) = state.cache.iter().find(|(old, _)| *old == key) {
            return *value;
        }
        let job = Job { key, opts: self.pair_opts(kind, a, b), a: aa, b: bb, ta, tb };
        if job.a.rises.len() + job.a.falls.len() + job.b.rises.len() + job.b.falls.len() <= DIRECT_EDGES {
            let value = compute(&job);
            state.put(key, value);
            return value;
        }
        if !state.pending.contains(&key) {
            state.pending.push_back(key);
            while state.pending.len() > MEAS_MAX {
                state.pending.pop_front();
            }
        }
        if state.worker.get_or_insert_with(open_worker).submit(job).is_ok() {
            state.submitted += 1;
        }
        f64::NAN
    }
    pub(super) fn pair_measurement_computing(&self, kind: usize, a: WaveId, b: WaveId) -> bool {
        let Some(key) = self.pair_key(kind, a, b) else { return false };
        self.azr.measure_pairs.borrow().pending.contains(&key)
    }
    pub(super) fn pair_measurement_busy(&self) -> bool {
        self.azr.measure_pairs.borrow().pending.iter().any(|key| self.pair_key(key.kind, key.a, key.b) == Some(*key))
    }
    pub(super) fn poll_pair_measurements(&mut self) {
        let mut completed = Vec::new();
        {
            let mut state = self.azr.measure_pairs.borrow_mut();
            if let Some(worker) = state.worker.as_mut() {
                while let Ok(result) = worker.poll() {
                    completed.push(result);
                }
            }
        }
        let mut changed = false;
        for (key, value) in completed {
            if self.pair_key(key.kind, key.a, key.b) == Some(key) {
                self.azr.measure_pairs.borrow_mut().put(key, value);
                changed = true;
            }
        }
        let next = {
            let mut state = self.azr.measure_pairs.borrow_mut();
            state.pending.retain(|key| self.pair_key(key.kind, key.a, key.b) == Some(*key));
            state.pending.front().copied()
        };
        if let Some(key) = next {
            let _ = self.cached_pair(key.kind, key.a, key.b);
        }
        // the phosphor maps stay (`poll_reference_measurements`)
        if changed {
            self.finish_deferred_capture_statistics();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn fixture() -> Ui {
        let mut ui = Ui::new(Source::Demo { t: 0.0 });
        ui.m.ch.iter_mut().for_each(|ch| ch.on = false);
        ui.m.run = RunState::Stop;
        ui.m.meas_full_record = true;
        ui.m.meas.clear();
        ui.m.meas2 = vec![(0, WaveId::Ref(0), WaveId::Ref(1))];
        let values: Vec<f32> = (0..400_000).map(|i| if i % 40 < 20 { -0.5 } else { 0.5 }).collect();
        for i in 0..2 {
            ui.refs[i] = Some(RefWave {
                input: Default::default(),
                src: 0,
                color: i,
                label: String::new(),
                t0: 0.001 + i as f64 * 3e-9,
                dt: 1e-9,
                v: (values.clone()).into(),
                vpd: 0.2,
                offset: 0.0,
                on: true,
            });
        }
        for _ in 0..=2 {
            ui.measure_refs();
            ui.poll_reference_measurements();
            if ui.meas_analysis(WaveId::Ref(0)).is_some() && ui.meas_analysis(WaveId::Ref(1)).is_some() {
                return ui;
            }
            assert!(ui.wait_reference_job(), "no job for pending reference");
        }
        panic!("reference analyses did not finish");
    }
    fn wait(ui: &mut Ui, kind: usize) -> f64 {
        for _ in 0..=MEAS_MAX + NREF {
            ui.poll_reference_measurements();
            let value = ui.pair_at(kind, WaveId::Ref(0), WaveId::Ref(1));
            if !ui.pair_measurement_computing(kind, WaveId::Ref(0), WaveId::Ref(1)) && value.is_finite() {
                return value;
            }
            if !ui.wait_reference_job() {
                let mut state = ui.azr.measure_pairs.borrow_mut();
                let worker = state.worker.as_mut().expect("pair worker");
                assert!(worker.busy(), "no job for pending pair");
                worker.wait_ready().expect("pair completion event");
            }
        }
        panic!("pair measurement did not finish");
    }
    #[test]
    fn large_pair_is_background_cached_in_physical_time_and_full_pan_does_not_resubmit() {
        let mut ui = fixture();
        let before = ui.measurement_statistics_snapshot_for_test();
        let (worker, jobs, results) = Worker::manual();
        ui.azr.measure_pairs.borrow_mut().worker = Some(worker);
        assert!(ui.pair_at(0, WaveId::Ref(0), WaveId::Ref(1)).is_nan());
        for _ in 0..100 {
            assert!(ui.pair_at(0, WaveId::Ref(0), WaveId::Ref(1)).is_nan());
        }
        assert!(ui.measurement_busy());
        assert!(ui.meas_rows()[0].computing);
        assert_eq!(ui.azr.measure_pairs.borrow().submitted, 1);
        let job = jobs.recv_timeout(Duration::from_secs(60)).expect("pair job submitted");
        results.send((job.key, compute(&job))).unwrap();
        let value = wait(&mut ui, 0);
        assert!((value - 3e-9).abs() < 1e-15, "{value}");
        ui.m.delay = 123.0;
        assert_eq!(ui.pair_at(0, WaveId::Ref(0), WaveId::Ref(1)), value);
        assert_eq!(ui.azr.measure_pairs.borrow().submitted, 1);
        assert_eq!(ui.measurement_statistics_snapshot_for_test(), before);
        assert_eq!((ui.m.run, ui.replay.captures), (RunState::Stop, 0));
    }
    #[test]
    fn pair_result_rejects_stale_setup_hold_settings_and_source_reload() {
        let mut ui = fixture();
        ui.m.meas_thold = 4e-9;
        assert!(ui.fact_setup_hold(WaveId::Ref(0), WaveId::Ref(1)).is_nan());
        ui.m.meas_thold = 1e-9;
        assert_eq!(wait(&mut ui, 14), 0.0);
        ui.refs[1].as_mut().unwrap().t0 += 5e-9;
        let value = wait(&mut ui, 0);
        assert!((value - 8e-9).abs() < 1e-15, "{value}");
        assert!(ui.azr.measure_pairs.borrow().cache.len() <= MEAS_MAX);
    }
    #[test]
    fn setup_and_hold_take_the_data_from_a_and_the_clock_from_b() {
        // as the tiles say: B (the clock) moves 3 ns after each edge of A (the data), which holds for 20 ns
        let mut ui = fixture();
        // the 17 ns hold is outside the fork's default setup/hold range (SETUP_HOLD_WINDOW, 10 ns): setup only
        for (kind, want) in [(12, 3e-9), (15, 3e-9)] {
            let value = wait(&mut ui, kind);
            assert!((value - want).abs() < 1e-12, "{} {value}", PAIRS[kind].0);
        }
        ui.m.meas_tsetup = 2e-9;
        ui.m.meas_thold = 16e-9;
        assert_eq!(wait(&mut ui, 14), 0.0);
        ui.m.meas_tsetup = 4e-9;
        assert!(wait(&mut ui, 14) > 0.0);
    }
}
