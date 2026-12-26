//! Publish a settled frame only while its circuit and request still own it.

use super::{CircuitId, Clock, Connection, DcCircuit, DcDrive, Frame, Port, Sample, timing};
use crate::{
    dc_solver::TransientState,
    spice_netlist::{Netlist, TransientInitialState},
};
use std::sync::{Arc, Weak};
use tiara_circuit::schematic_file::TransientIntegration;

mod stepped;
pub use stepped::SteppedVoltage;

/// Limit both the number of frames and the total readings sent in one update.
pub const MAX_BATCH_FRAMES: usize = 1024;
pub const MAX_BATCH_READINGS: usize = 65_536;
/// Bound work and memory per batch, including generator breakpoints.
pub const MAX_SOURCE_STEPS: u64 = 65_536;

/// Integration constraints shared by digital and analog sources.
/// Stops are absolute picosecond ticks and never become extra recorded frames.
#[derive(Debug)]
pub struct DriveSchedule {
    pub max_step_ps: u64,
    pub held: Vec<SteppedVoltage>,
    pub stops: Vec<u64>,
}

/// Analog integration between instrument ticks, independent of display rate.
#[derive(Debug, Clone, Copy)]
pub struct TransientOptions {
    pub initial_state: TransientInitialState,
    pub integration: Option<TransientIntegration>,
    pub max_step_seconds: Option<f64>,
}

#[derive(Debug)]
struct Snapshot {
    dc: DcCircuit,
    logic: Option<timing::TimingResult>,
    transient: Option<TransientOptions>,
}

impl Snapshot {
    fn digital(&self, net: u32, at_ps: u64) -> Result<Sample, String> {
        let edges = self
            .logic
            .as_ref()
            .filter(|logic| at_ps <= logic.end_ps && logic.next_ps.is_none_or(|next| at_ps < next))
            .and_then(|logic| logic.nets.get(&net))
            .ok_or_else(|| format!("No settled logic trace for net {net} at {at_ps} ps"))?;
        let index = edges.partition_point(|edge| edge.at_ps <= at_ps);
        edges[..index]
            .last()
            .map(|edge| Sample::Digital(edge.level))
            .ok_or_else(|| format!("No logic level yet for net {net}"))
    }
}

/// A host can execute a job off the UI thread, then publish its reply on the owner.
/// Replacing or dropping the acquisition invalidates all outstanding jobs.
#[derive(Debug)]
pub struct Acquisition {
    limit_ps: u64,
    circuit: CircuitId,
    snapshot: Arc<Snapshot>,
    pending: Option<Arc<()>>,
    frames: Arc<[Frame]>,
    history: Option<Arc<TransientState>>,
}

#[derive(Debug)]
pub struct AcquisitionJob {
    owner: Weak<()>,
    snapshot: Arc<Snapshot>,
    clock: Clock,
    history: Option<Arc<TransientState>>,
    ticks: Vec<u64>,
    drives: Vec<DcDrive>,
    probes: Vec<Connection>,
    sampled: Option<Sampled>,
}

struct Sampled {
    step_ps: u64,
    first: usize,
    held: Vec<SteppedVoltage>,
    stops: Vec<u64>,
    evaluate: Box<dyn Fn(u64) -> Result<Vec<DcDrive>, String> + Send>,
}

impl std::fmt::Debug for Sampled {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Sampled")
            .field("step_ps", &self.step_ps)
            .field("first", &self.first)
            .finish_non_exhaustive()
    }
}

impl Sampled {
    fn next_tick(&self, previous: u64, target: u64) -> u64 {
        let next = target.min(previous.saturating_add(self.step_ps));
        let i = self.stops.partition_point(|tick| *tick <= previous);
        self.stops.get(i).map_or(next, |&edge| next.min(edge))
    }

    fn update(&self, drives: &mut [DcDrive], tick: u64) -> Result<(), String> {
        let offset = self.first - self.held.len();
        for (drive, source) in drives[offset..self.first].iter_mut().zip(&self.held) {
            drive.element = source.at(tick);
        }
        let outputs = (self.evaluate)(tick)?;
        let prior = &mut drives[self.first..];
        if prior.len() != outputs.len()
            || prior.iter().zip(&outputs).any(|(old, new)| {
                old.connection != new.connection
                    || std::mem::discriminant(&old.element) != std::mem::discriminant(&new.element)
            })
        {
            return Err("Sampled drive connections changed during acquisition".into());
        }
        for (drive, new) in prior.iter_mut().zip(outputs) {
            drive.element = new.element;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct AcquisitionReply {
    owner: Weak<()>,
    history: Option<Arc<TransientState>>,
    result: Result<Arc<[Frame]>, String>,
}

impl AcquisitionReply {
    /// Borrow the solved window for worker-side processing before publication.
    ///
    /// This does not advance the clock. Only [`Acquisition::finish_batch`] can
    /// accept a reply, and it checks ownership again after processing.
    ///
    /// # Errors
    /// Reports a cancelled request or the solver error for an incomplete window.
    pub fn frames(&self) -> Result<&[Frame], String> {
        if self.owner.strong_count() == 0 {
            return Err("Stale instrument acquisition".into());
        }
        self.result.as_deref().map_err(Clone::clone)
    }
}

impl Acquisition {
    /// Start a fresh timeline for a circuit generation.
    ///
    /// # Errors
    /// Refuses unordered or out-of-range digital events.
    pub fn new(
        circuit: CircuitId,
        netlist: Netlist,
        logic: Option<timing::TimingResult>,
    ) -> Result<Self, String> {
        Self::start(circuit, netlist, logic, None)
    }

    /// Sparse operating points have no transient history or digital diagram.
    /// Their integer timestamps can extend beyond binary64 tick precision.
    ///
    /// # Errors
    /// Propagates instrument initialization errors.
    pub fn sparse_dc(circuit: CircuitId, netlist: Netlist) -> Result<Self, String> {
        let mut clock = Self::new(circuit, netlist, None)?;
        clock.limit_ps = super::dc_time::LAST_TICK;
        Ok(clock)
    }

    /// Integrate from time zero. Each request supplies the drives held from
    /// the previous accepted tick through the requested tick.
    ///
    /// # Errors
    /// Refuses invalid logic traces and timestep limits. The worker validates
    /// the integration method and circuit with the first set of drives.
    pub fn transient(
        circuit: CircuitId,
        netlist: Netlist,
        logic: Option<timing::TimingResult>,
        options: TransientOptions,
    ) -> Result<Self, String> {
        if options
            .max_step_seconds
            .is_some_and(|s| !s.is_finite() || s <= 0.0)
        {
            return Err("Invalid instrument transient step limit".into());
        }
        Self::start(circuit, netlist, logic, Some(options))
    }

    fn start(
        circuit: CircuitId,
        netlist: Netlist,
        logic: Option<timing::TimingResult>,
        transient: Option<TransientOptions>,
    ) -> Result<Self, String> {
        if let Some(trace) = &logic
            && (trace.end_ps > timing::LAST_TICK
                || trace.nets.values().any(|edges| {
                    edges.last().is_some_and(|edge| edge.at_ps > trace.end_ps)
                        || edges.windows(2).any(|pair| pair[0].at_ps >= pair[1].at_ps)
                }))
        {
            return Err("Invalid instrument logic timeline".into());
        }
        Ok(Self {
            limit_ps: super::LAST_TICK,
            circuit,
            snapshot: Arc::new(Snapshot {
                dc: DcCircuit::new(circuit, netlist),
                logic,
                transient,
            }),
            pending: None,
            frames: Arc::default(),
            history: None,
        })
    }

    /// Supply the complete set of enabled drives and probes for this tick.
    /// A newer request supersedes a pending one without changing the displayed frame.
    #[must_use]
    pub fn prepare(
        &mut self,
        at_ps: u64,
        drives: Vec<DcDrive>,
        probes: Vec<Connection>,
    ) -> AcquisitionJob {
        self.job(vec![at_ps], drives, probes)
    }

    /// Hold the same drives and probe connections over a sequence of absolute ticks.
    /// Invalid requests leave an outstanding job in place.
    ///
    /// # Errors
    /// Rejects empty or oversized batches and non-increasing or out-of-range ticks.
    pub fn prepare_batch(
        &mut self,
        ticks: &[u64],
        drives: Vec<DcDrive>,
        probes: Vec<Connection>,
    ) -> Result<AcquisitionJob, String> {
        let channels = drives.len() + probes.len();
        if ticks.is_empty()
            || ticks.len() > MAX_BATCH_FRAMES
            || channels == 0
            || channels > MAX_BATCH_READINGS / ticks.len()
        {
            return Err("Invalid instrument batch size".into());
        }
        let mut clock = self.clock();
        for &tick in ticks {
            clock.check_tick(tick)?;
            clock.last_ps = Some(tick);
        }
        Ok(self.job(ticks.to_vec(), drives, probes))
    }

    /// Combine held branches with time-dependent instrument outputs. The
    /// callback sees absolute picoseconds at the start and at every substep.
    /// Only requested ticks are published. Connections and element kinds
    /// must remain stable for the whole batch.
    ///
    /// # Errors
    /// Rejects invalid batches, non-transient clocks, invalid source settings
    /// and requests exceeding the bounded integration budget.
    pub fn prepare_sampled_batch(
        &mut self,
        ticks: &[u64],
        drives: Vec<DcDrive>,
        probes: Vec<Connection>,
        max_step_ps: u64,
        evaluate: impl Fn(u64) -> Result<Vec<DcDrive>, String> + Send + 'static,
    ) -> Result<AcquisitionJob, String> {
        self.prepare_stepped_batch(ticks, drives, probes, max_step_ps, Vec::new(), evaluate)
    }

    /// Include switched voltage outputs alongside continuously sampled sources.
    /// A step is held through the previous picosecond and applied at its edge.
    ///
    /// # Errors
    /// Rejects invalid or oversized schedules and invalid sampled batches.
    pub fn prepare_stepped_batch(
        &mut self,
        ticks: &[u64],
        drives: Vec<DcDrive>,
        probes: Vec<Connection>,
        max_step_ps: u64,
        held: Vec<SteppedVoltage>,
        evaluate: impl Fn(u64) -> Result<Vec<DcDrive>, String> + Send + 'static,
    ) -> Result<AcquisitionJob, String> {
        self.prepare_scheduled_batch(
            ticks,
            drives,
            probes,
            DriveSchedule {
                max_step_ps,
                held,
                stops: Vec::new(),
            },
            evaluate,
        )
    }

    /// Keep known analog corners and sample-and-hold boundaries even when the
    /// requested output frames straddle them. Validate before taking ownership.
    ///
    /// # Errors
    /// Rejects invalid drive schedules and batches over the integration budget.
    pub fn prepare_scheduled_batch(
        &mut self,
        ticks: &[u64],
        mut drives: Vec<DcDrive>,
        probes: Vec<Connection>,
        schedule: DriveSchedule,
        evaluate: impl Fn(u64) -> Result<Vec<DcDrive>, String> + Send + 'static,
    ) -> Result<AcquisitionJob, String> {
        let DriveSchedule {
            max_step_ps,
            held,
            mut stops,
        } = schedule;
        let options = self
            .snapshot
            .transient
            .ok_or("Sampled drives require a transient clock")?;
        // A validated positive step may be longer than the entire clock.
        let step_ps = options.max_step_seconds.map_or(max_step_ps, |limit| {
            max_step_ps.min(super::picoseconds(limit).unwrap_or(super::LAST_TICK))
        });
        if step_ps == 0 {
            return Err("Sampled drive step is below clock resolution".into());
        }
        let start = self.last().map_or(0, Frame::at_ps);
        let end = *ticks.last().ok_or("Missing instrument ticks")?;
        if stops.len() as u64 > MAX_SOURCE_STEPS || stops.iter().any(|&t| t <= start || t > end) {
            return Err("Invalid or oversized drive breakpoint schedule".into());
        }
        stops.extend(stepped::breakpoints(&held, start, end)?);
        stops.sort_unstable();
        stops.dedup();
        let mut previous = start;
        let mut budget_used = u64::try_from(stops.len()).map_err(|why| why.to_string())?;
        for &tick in ticks {
            budget_used =
                budget_used.saturating_add(tick.saturating_sub(previous).div_ceil(step_ps));
            if budget_used > MAX_SOURCE_STEPS {
                return Err(
                    "Too many waveform steps. Reduce time per division or generator frequency."
                        .into(),
                );
            }
            previous = tick;
        }
        let fixed = drives.len();
        drives.extend(held.iter().map(|source| DcDrive {
            connection: source.connection.clone(),
            element: source.at(start),
        }));
        let first = drives.len();
        drives.extend(evaluate(start)?);
        if drives.len() == fixed {
            return Err("No active sampled drives".into());
        }
        let mut job = self.prepare_batch(ticks, drives, probes)?;
        job.sampled = Some(Sampled {
            step_ps,
            first,
            held,
            stops,
            evaluate: Box::new(evaluate),
        });
        Ok(job)
    }

    fn clock(&self) -> Clock {
        Clock {
            limit_ps: self.limit_ps,
            circuit: self.circuit,
            last_ps: self.last().map(Frame::at_ps),
        }
    }

    fn job(
        &mut self,
        ticks: Vec<u64>,
        drives: Vec<DcDrive>,
        probes: Vec<Connection>,
    ) -> AcquisitionJob {
        let clock = self.clock();
        let owner = self.pending.insert(Arc::new(()));
        AcquisitionJob {
            owner: Arc::downgrade(owner),
            snapshot: Arc::clone(&self.snapshot),
            history: self.history.clone(),
            clock,
            ticks,
            drives,
            probes,
            sampled: None,
        }
    }

    /// Accept only the current job. A rejected reply cannot consume a newer job.
    ///
    /// # Errors
    /// Returns the solver error or rejects a cancelled or superseded reply.
    pub fn finish(&mut self, reply: AcquisitionReply) -> Result<&Frame, String> {
        self.finish_batch(reply)?;
        self.last().ok_or_else(|| "Missing instrument frame".into())
    }

    /// Publish all frames and the final storage state together. The returned
    /// frames can be serialized after releasing the workspace lock.
    ///
    /// # Errors
    /// Rejects the entire batch on a stale job or any failed reading.
    pub fn finish_batch(&mut self, reply: AcquisitionReply) -> Result<Arc<[Frame]>, String> {
        if !self
            .pending
            .as_ref()
            .is_some_and(|owner| Weak::ptr_eq(&reply.owner, &Arc::downgrade(owner)))
        {
            return Err("Stale instrument acquisition".into());
        }
        self.pending = None;
        self.frames = reply.result?;
        self.history = reply.history;
        Ok(Arc::clone(&self.frames))
    }

    #[must_use]
    pub fn last(&self) -> Option<&Frame> {
        self.frames.last()
    }

    /// Invalidate pending work while retaining the last settled frame.
    pub fn cancel(&mut self) {
        self.pending = None;
    }

    /// Stop acquisition and release every channel and the last tick.
    pub fn reset(&mut self) {
        self.cancel();
        self.frames = Arc::default();
        self.history = None;
    }
}

impl AcquisitionJob {
    /// Settle one DC tick outside the workspace lock. Return the complete
    /// replacement branch set after a regulation change, or `None` to accept
    /// the current point. Only the converged frame can advance the clock.
    #[must_use]
    pub fn execute_regulated(
        mut self,
        mut feedback: impl FnMut(&super::DcSolution) -> Result<Option<Vec<DcDrive>>, String>,
    ) -> AcquisitionReply {
        let result = self.settle(&mut feedback).map(|frame| Arc::from([frame]));
        AcquisitionReply {
            owner: self.owner,
            history: self.history,
            result,
        }
    }

    fn settle(
        &mut self,
        feedback: &mut impl FnMut(&super::DcSolution) -> Result<Option<Vec<DcDrive>>, String>,
    ) -> Result<Frame, String> {
        let [tick] = self.ticks.as_slice() else {
            return Err("DC regulation needs exactly one tick".into());
        };
        let tick = *tick;
        if self.snapshot.transient.is_some() || self.snapshot.logic.is_some() {
            return Err("DC regulation requires a DC circuit".into());
        }
        self.clock.check_tick(tick)?;
        for _ in 0..64 {
            if self.owner.strong_count() == 0 {
                return Err("Cancelled DC regulation".into());
            }
            if self.drives.len() + self.probes.len() > MAX_BATCH_READINGS {
                return Err("Too many regulated instrument connections".into());
            }
            let point = self.snapshot.dc.solve(&self.drives)?;
            let Some(drives) = feedback(&point)? else {
                return self.capture(tick, Some(&point));
            };
            self.drives = drives;
        }
        Err("DC instrument regulation did not converge after 64 solves".into())
    }

    #[must_use]
    pub fn execute(mut self) -> AcquisitionReply {
        let ticks = std::mem::take(&mut self.ticks);
        self.run(ticks)
    }

    fn run(mut self, ticks: impl IntoIterator<Item = u64>) -> AcquisitionReply {
        let result = ticks
            .into_iter()
            .map(|tick| self.collect(tick))
            .collect::<Result<Vec<_>, _>>()
            .map(Arc::from);
        AcquisitionReply {
            owner: self.owner,
            history: self.history,
            result,
        }
    }

    fn collect(&mut self, at_ps: u64) -> Result<Frame, String> {
        if self.owner.strong_count() == 0 {
            return Err("Cancelled instrument acquisition".into());
        }
        self.clock.check_tick(at_ps)?;
        let solution = if let Some(options) = self.snapshot.transient {
            Some(self.transient_sample(options, at_ps)?)
        } else if !self.drives.is_empty()
            || self
                .probes
                .iter()
                .any(|p| !matches!(p.port(), Port::Digital(_)))
        {
            Some(self.snapshot.dc.solve(&self.drives)?)
        } else {
            None
        };
        self.capture(at_ps, solution.as_ref())
    }

    fn capture(
        &mut self,
        at_ps: u64,
        solution: Option<&super::DcSolution>,
    ) -> Result<Frame, String> {
        let point = solution.map(super::DcSolution::point).transpose()?;
        let mut samples = Vec::with_capacity(self.drives.len() + self.probes.len());
        if let Some(solution) = solution {
            for drive in &self.drives {
                let value = solution
                    .terminal(drive.connection.channel())
                    .ok_or("Missing terminal reading")?;
                samples.push((&drive.connection, Sample::Terminal(value)));
            }
        }
        for probe in &self.probes {
            let value = match probe.port() {
                Port::Digital(net) => self.snapshot.digital(*net, at_ps)?,
                _ => point
                    .as_ref()
                    .ok_or("Missing analog solution")?
                    .instant(probe)?,
            };
            samples.push((probe, value));
        }
        self.clock.capture(at_ps, samples)
    }

    fn transient_sample(
        &mut self,
        options: TransientOptions,
        at_ps: u64,
    ) -> Result<super::DcSolution, String> {
        let mut previous = self.clock.last_ps.unwrap_or(0);
        loop {
            if self.owner.strong_count() == 0 {
                return Err("Cancelled instrument acquisition".into());
            }
            let tick = if let Some(sampled) = &self.sampled {
                if self.history.is_none() {
                    // Initialize stored energy from the actual output at t=0,
                    // even when the first requested sample is later.
                    0
                } else {
                    let tick = sampled.next_tick(previous, at_ps);
                    sampled.update(&mut self.drives, tick)?;
                    tick
                }
            } else {
                at_ps
            };
            // The simulation clock only permits exactly representable integers.
            #[allow(clippy::cast_precision_loss)]
            let seconds = tick as f64 / 1e12;
            let solution = self.snapshot.dc.sample_at(
                &self.drives,
                options,
                &mut self.history,
                seconds,
                self.sampled.as_ref().map(|state| state.first),
                || self.owner.strong_count() == 0,
            )?;
            if tick == at_ps {
                return Ok(solution);
            }
            previous = tick;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrument::{ChannelId, DcElement, InstrumentId};

    fn terminal(channel: u16, node: &str) -> Result<Connection, String> {
        let circuit = CircuitId(1);
        circuit.connect(
            ChannelId {
                instrument: InstrumentId {
                    circuit,
                    instance: 1,
                },
                channel,
            },
            Port::Terminals([Some(node.into()), Some("0".into())]),
        )
    }

    #[test]
    fn held_voltage_uses_hidden_edges_and_does_not_ramp_a_logic_step() -> Result<(), String> {
        let mut clock = Acquisition::transient(
            CircuitId(1),
            Netlist {
                lines: vec!["R1 in out 1k".into(), "C1 out 0 1u".into()],
                ..Netlist::default()
            },
            None,
            TransientOptions {
                initial_state: TransientInitialState::OperatingPoint,
                integration: None,
                max_step_seconds: Some(1e-6),
            },
        )?;
        let source = SteppedVoltage {
            connection: terminal(1, "in")?,
            levels: vec![
                (0, Some(0.)),
                (1_000_000_000, Some(1.)),
                (2_000_000_000, Some(0.)),
            ],
        };
        let probe = terminal(2, "out")?;
        let job = clock.prepare_stepped_batch(
            &[3_000_000_000],
            vec![],
            vec![probe.clone()],
            1_000_000,
            vec![source],
            |_| Ok(Vec::new()),
        )?;
        let frame = clock.finish(job.execute())?;
        let Some(Sample::Volts(volts)) = frame.sample(probe.channel()) else {
            return Err("Missing RC voltage".into());
        };
        // Charge for one RC and discharge for one more.
        let expected = (1. - (-1_f64).exp()) * (-1_f64).exp();
        assert!((volts - expected).abs() < 0.001, "observed {volts}");
        Ok(())
    }

    #[test]
    fn sampled_drive_substeps_follow_rc_ramp_and_rollback_on_error() -> Result<(), String> {
        use tiara_circuit::schematic_file::TransientIntegrationMethod;
        let mut clock = Acquisition::transient(
            CircuitId(1),
            Netlist {
                lines: vec!["R1 in out 1k".into(), "C1 out 0 1u".into()],
                ..Netlist::default()
            },
            None,
            TransientOptions {
                initial_state: TransientInitialState::OperatingPoint,
                integration: Some(TransientIntegration {
                    method: TransientIntegrationMethod::Trapezoidal,
                    order: 2,
                }),
                max_step_seconds: None,
            },
        )?;
        let probe = terminal(2, "out")?;
        let probes = vec![probe.clone()];
        let ramp = |tick: u64| {
            let t = f64::from(u32::try_from(tick).map_err(|why| why.to_string())?) * 1e-9;
            Ok(vec![DcDrive {
                connection: terminal(1, "in")?,
                element: DcElement::Volts(1.0 + t),
            }])
        };
        let current = clock.prepare_sampled_batch(
            &[1_000_000_000],
            vec![],
            probes.clone(),
            1_000_000,
            ramp,
        )?;
        assert!(
            clock
                .prepare_sampled_batch(&[1_000_000_000], vec![], probes.clone(), 1, ramp)
                .is_err()
        );
        let check = |frame: &Frame, time: f64| {
            let Some(Sample::Volts(output)) = frame.sample(probe.channel()) else {
                return Err("Missing capacitor sample".to_owned());
            };
            // u(t) = 1+t in units of RC. Therefore v(t) = t + exp(-t).
            assert!((output - time - (-time).exp()).abs() < 2e-6);
            Ok(())
        };
        check(clock.finish(current.execute())?, 1.0)?;
        let failing = clock.prepare_sampled_batch(
            &[2_000_000_000],
            vec![],
            probes.clone(),
            1_000_000,
            move |tick| {
                if tick > 1_500_000_000 {
                    return Err("Drive disconnected".into());
                }
                ramp(tick)
            },
        )?;
        let reply = failing.execute();
        assert!(
            reply
                .frames()
                .is_err_and(|e| e.contains("Drive disconnected"))
        );
        assert!(clock.finish(reply).is_err());
        assert_eq!(clock.last().map(Frame::at_ps), Some(1_000_000_000));
        let next =
            clock.prepare_sampled_batch(&[2_000_000_000], vec![], probes, 1_000_000, ramp)?;
        check(clock.finish(next.execute())?, 2.0)
    }

    #[test]
    fn sampled_drive_does_not_turn_a_held_voltage_edit_into_a_ramp() -> Result<(), String> {
        use tiara_circuit::schematic_file::TransientIntegrationMethod;
        let mut clock = Acquisition::transient(
            CircuitId(1),
            Netlist {
                lines: vec![
                    "R1 in out 1k".into(),
                    "C1 out 0 1u".into(),
                    "R2 aux 0 1k".into(),
                ],
                ..Netlist::default()
            },
            None,
            TransientOptions {
                initial_state: TransientInitialState::OperatingPoint,
                integration: Some(TransientIntegration {
                    method: TransientIntegrationMethod::Trapezoidal,
                    order: 2,
                }),
                max_step_seconds: None,
            },
        )?;
        let probe = terminal(3, "out")?;
        for (tick, level) in [(0, 0.0), (1_000_000_000, 5.0)] {
            let held = DcDrive {
                connection: terminal(1, "in")?,
                element: DcElement::Volts(level),
            };
            let reply = clock
                .prepare_sampled_batch(&[tick], vec![held], vec![probe.clone()], 1_000_000, |t| {
                    Ok(vec![DcDrive {
                        connection: terminal(2, "aux")?,
                        element: DcElement::Amperes(if t == 0 { 0.0 } else { 0.001 }),
                    }])
                })?
                .execute();
            let frame = clock.finish(reply)?;
            let Some(Sample::Volts(volts)) = frame.sample(probe.channel()) else {
                return Err("Missing capacitor sample".into());
            };
            assert!(level.mul_add((-1.0_f64).exp_m1(), volts).abs() < 1e-5);
        }
        Ok(())
    }

    #[test]
    fn sampled_and_held_drives_share_clock_and_refuse_changed_ports() -> Result<(), String> {
        let mut clock = Acquisition::transient(
            CircuitId(1),
            Netlist {
                lines: vec!["R1 in 0 100".into()],
                ..Netlist::default()
            },
            None,
            TransientOptions {
                initial_state: TransientInitialState::OperatingPoint,
                integration: None,
                max_step_seconds: None,
            },
        )?;
        let source = |tick| {
            Ok(vec![DcDrive {
                connection: terminal(1, "in")?,
                element: DcElement::Amperes(if tick == 0 { -0.03 } else { -0.06 }),
            }])
        };
        let shunt = DcDrive {
            connection: terminal(2, "in")?,
            element: DcElement::Ohms(50.0),
        };
        let probe = terminal(3, "in")?;
        let job = clock.prepare_sampled_batch(
            &[0, 1000],
            vec![shunt],
            vec![probe.clone()],
            1000,
            source,
        )?;
        for (frame, expected) in clock.finish_batch(job.execute())?.iter().zip([1.0, 2.0]) {
            let Some(Sample::Volts(volts)) = frame.sample(probe.channel()) else {
                return Err("Missing loaded voltage".into());
            };
            assert!((volts - expected).abs() < 1e-10);
        }
        let bad = clock.prepare_sampled_batch(&[2000], vec![], vec![], 1000, move |tick| {
            let mut drives = source(tick)?;
            if tick > 1000 {
                drives[0].connection = terminal(4, "in")?;
            }
            Ok(drives)
        })?;
        assert!(
            clock
                .finish(bad.execute())
                .is_err_and(|e| e.contains("changed"))
        );
        assert_eq!(clock.last().map(Frame::at_ps), Some(1000));
        Ok(())
    }

    #[test]
    fn pending_window_is_borrowed_before_commit_and_rejected_after_cancel() -> Result<(), String> {
        let mut clock = Acquisition::new(
            CircuitId(1),
            Netlist {
                lines: vec!["V1 in 0 3".into()],
                ..Netlist::default()
            },
            None,
        )?;
        let probe = terminal(1, "in")?;
        let window =
            |clock: &mut Acquisition| clock.prepare_batch(&[0, 1000], vec![], vec![probe.clone()]);
        let reply = window(&mut clock)?.execute();
        let frames = reply.frames()?;
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[1].at_ps(), 1000);
        assert_eq!(frames[0].sample(probe.channel()), Some(Sample::Volts(3.0)));
        assert!(clock.last().is_none());
        clock.cancel();
        assert!(reply.frames().is_err());
        assert!(clock.finish_batch(reply).is_err());
        let next = window(&mut clock)?.execute();
        let storage = next.frames()?.as_ptr();
        assert_eq!(clock.finish_batch(next)?.as_ptr(), storage);
        assert_eq!(clock.last().map(Frame::at_ps), Some(1000));
        Ok(())
    }

    #[test]
    fn regulated_dc_retries_one_tick_and_rolls_back_on_nonconvergence() -> Result<(), String> {
        let mut clock = Acquisition::new(
            CircuitId(1),
            Netlist {
                lines: vec!["R1 in 0 2".into()],
                ..Netlist::default()
            },
            None,
        )?;
        let lead = terminal(1, "in")?;
        let probe = terminal(2, "in")?;
        let supply = |element| DcDrive {
            connection: lead.clone(),
            element,
        };
        let cv = || vec![supply(DcElement::Volts(5.0))];
        let job = clock.prepare(0, cv(), vec![probe.clone()]);
        let closed = job.execute_regulated(|point| {
            let output = point.terminal(lead.channel()).ok_or("Missing source")?;
            Ok((-output.amperes > 1.0).then(|| vec![supply(DcElement::Amperes(-1.0))]))
        });
        assert_eq!(
            clock.finish(closed)?.sample(probe.channel()),
            Some(Sample::Volts(2.0))
        );
        let mut attempts = 0;
        let failed = clock.prepare(1, cv(), vec![]).execute_regulated(|_| {
            attempts += 1;
            Ok(Some(cv()))
        });
        assert!(
            clock
                .finish(failed)
                .is_err_and(|e| e.contains("did not converge"))
        );
        assert_eq!(attempts, 64);
        assert_eq!(clock.last().map(Frame::at_ps), Some(0));
        let pending = clock.prepare(1, cv(), vec![]);
        clock.cancel();
        let cancelled = pending.execute_regulated(|_| {
            attempts += 1;
            Ok(None)
        });
        assert!(clock.finish(cancelled).is_err());
        assert_eq!(attempts, 64);
        Ok(())
    }

    #[test]
    fn cancellation_between_frames_stops_the_worker_before_the_next_solve() -> Result<(), String> {
        let circuit = CircuitId(1);
        let mut host = Acquisition::new(
            circuit,
            Netlist {
                lines: vec!["R1 a 0 1k".into()],
                ..Netlist::default()
            },
            None,
        )?;
        let probe = circuit.connect(
            ChannelId {
                instrument: InstrumentId {
                    circuit,
                    instance: 1,
                },
                channel: 0,
            },
            Port::Terminals([Some("a".into()), Some("0".into())]),
        )?;
        let mut job = host.prepare_batch(&[0, 1, 2], vec![], vec![probe.clone()])?;
        let ticks = std::mem::take(&mut job.ticks);
        let mut visited = Vec::new();
        let reply = job.run(ticks.into_iter().inspect(|&tick| {
            visited.push(tick);
            if tick == 1 {
                host.cancel();
            }
        }));
        assert_eq!(visited, [0, 1]);
        assert!(matches!(&reply.result, Err(why) if why.contains("Cancelled")));
        assert!(host.finish_batch(reply).is_err());
        let retry = host
            .prepare_batch(&[0, 1, 2], vec![], vec![probe])?
            .execute();
        assert_eq!(host.finish_batch(retry)?.len(), 3);
        Ok(())
    }
}
