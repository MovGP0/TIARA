//! Publish a settled frame only while its circuit and request still own it.

use super::{CircuitId, Clock, Connection, DcCircuit, DcDrive, Frame, Port, Sample, timing};
use crate::{
    dc_solver::TransientState,
    spice_netlist::{Netlist, TransientInitialState},
};
use std::sync::{Arc, Weak};
use tiara_circuit::schematic_file::TransientIntegration;

/// Limit both the number of frames and the total readings sent in one update.
pub const MAX_BATCH_FRAMES: usize = 1024;
pub const MAX_BATCH_READINGS: usize = 65_536;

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
}

#[derive(Debug)]
pub struct AcquisitionReply {
    owner: Weak<()>,
    history: Option<Arc<TransientState>>,
    result: Result<Arc<[Frame]>, String>,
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
        if let Some(trace) = &logic {
            if trace.end_ps > timing::LAST_TICK
                || trace.nets.values().any(|edges| {
                    edges.last().is_some_and(|edge| edge.at_ps > trace.end_ps)
                        || edges.windows(2).any(|pair| pair[0].at_ps >= pair[1].at_ps)
                })
            {
                return Err("Invalid instrument logic timeline".into());
            }
        }
        Ok(Self {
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

    fn clock(&self) -> Clock {
        Clock {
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
            // check_tick restricts the integer to the exact binary64 range.
            #[allow(clippy::cast_precision_loss)]
            let seconds = at_ps as f64 / 1e12;
            Some(self.snapshot.dc.sample_at(
                &self.drives,
                options,
                &mut self.history,
                seconds,
                || self.owner.strong_count() == 0,
            )?)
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
        let point = solution
            .as_ref()
            .map(super::DcSolution::point)
            .transpose()?;
        let mut samples = Vec::with_capacity(self.drives.len() + self.probes.len());
        if let Some(solution) = &solution {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrument::{ChannelId, InstrumentId};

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
