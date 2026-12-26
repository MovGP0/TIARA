//! Timed patterns replace only editable input drivers. Pattern and analyzer
//! tasks share immutable circuit data, with ownership checked before publish.
use super::{
    Acquisition, Arc, BTreeMap, CircuitId, Connection, Device, Editor, Engine, Frame, InstrumentId,
    InstrumentMode, InstrumentSession, Rack, Terminal,
};
use serde::{Deserialize, Serialize};
use std::sync::Weak;
use tiara_circuit::{
    netlist,
    schematic_document::{Document, WireKind},
    spice_netlist::Netlist,
};
use tiara_instrument_pattern_generator::{Settings, Trigger};
use tiara_simulation::{
    digital_solver::timing,
    instrument::{MAX_BATCH_FRAMES, MAX_BATCH_READINGS, Port},
};

type Nets = [Option<u32>; 16];
pub(super) mod analyzer;
mod pod;

#[derive(Debug, Clone, Serialize)]
pub(super) struct Input {
    net: u32,
    name: String,
    terminal: Terminal,
}

#[derive(Debug)]
struct Source {
    document: Document,
    classes: BTreeMap<String, String>,
}

#[derive(Debug)]
pub(super) struct Circuit {
    pub(super) clock: Acquisition,
    pub(super) inputs: Vec<Input>,
    source: Arc<Source>,
    pending: Option<Arc<()>>,
    last: Option<u64>,
}

impl Circuit {
    pub(super) fn new(
        id: CircuitId,
        document: Document,
        classes: BTreeMap<String, String>,
        trace: timing::TimingResult,
    ) -> Result<Self, String> {
        let inputs = netlist::nets(&document)
            .iter()
            .filter_map(|net| {
                let name = trace.inputs.get(&net.number)?;
                let terminal = document
                    .wires()
                    .iter()
                    .find(|wire| wire.kind == WireKind::Wire && net.holds(wire.from))
                    .map(|wire| Terminal::Wire(wire.id))
                    .or_else(|| {
                        net.pins.iter().find_map(|(part, pin)| {
                            let visible =
                                document.parts().iter().any(|p| p.id == *part && !p.hidden);
                            visible.then(|| Terminal::Pin {
                                part: *part,
                                name: pin.clone(),
                            })
                        })
                    })?;
                Some(Input {
                    net: net.number,
                    name: name.clone(),
                    terminal,
                })
            })
            .collect();
        let clock = Acquisition::new(id, Netlist::default(), Some(trace))?;
        Ok(Self {
            clock,
            inputs,
            source: Arc::new(Source { document, classes }),
            pending: None,
            last: None,
        })
    }

    pub(super) fn last_ps(&self) -> Option<u64> {
        self.last.or_else(|| self.clock.last().map(Frame::at_ps))
    }

    pub(super) fn cancel(&mut self) {
        self.pending = None;
        self.clock.cancel();
    }

    fn reset(&mut self) {
        self.pending = None;
        self.last = None;
        self.clock.reset();
    }
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct Pattern {
    pub(super) settings: Box<Settings>,
    running: bool,
    events: Vec<f64>,
    #[serde(skip)]
    nets: [Option<u32>; 18],
    #[serde(skip)]
    voltage: bool,
    #[serde(skip)]
    origin_ps: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Settings(Box<Settings>),
    Trigger { source: Trigger, seconds: f64 },
    Run,
    Stop,
    Reset,
}

impl Device {
    fn logic_nets<const N: usize>(&self) -> Result<[Option<u32>; N], String> {
        let mut nets = [None; N];
        for lead in &self.probes {
            let channel = usize::from(lead.channel().channel);
            let (true, Port::Digital(net)) = ((1..=N).contains(&channel), lead.port()) else {
                return Err(format!("Use logic channels 1 through {N}"));
            };
            nets[channel - 1] = Some(*net);
        }
        Ok(nets)
    }

    pub(super) fn attach_pattern(
        &mut self,
        rack: &Rack,
        settings: Box<Settings>,
    ) -> Result<(), String> {
        settings.validate()?;
        let voltage = matches!(rack.mode, InstrumentMode::Waveform);
        let nets = if voltage {
            self.pod_channels()?
        } else {
            let circuit = rack.logic()?;
            let nets = self.logic_nets()?;
            for &net in nets.iter().flatten() {
                if !circuit.inputs.iter().any(|i| i.net == net) {
                    return Err(format!("N{net} is not an editable pulse input"));
                }
            }
            nets
        };
        self.pattern = Some(Box::new(Pattern {
            settings,
            running: false,
            events: Vec::new(),
            nets,
            voltage,
            origin_ps: 0,
        }));
        Ok(())
    }
}

impl Pattern {
    fn outputs(&self) -> impl Iterator<Item = u32> + '_ {
        self.nets
            .iter()
            .enumerate()
            .filter_map(|(index, net)| net.filter(|_| self.settings.drives(index)))
    }
}

impl Editor {
    pub(super) fn control_pattern(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let mut pattern = rack
            .devices
            .get(&id)
            .and_then(|d| d.pattern.clone())
            .ok_or("Unknown pattern generator")?;
        if !matches!(control, Control::Trigger { .. }) {
            pattern.events.clear();
            pattern.origin_ps = rack.waveform_ps();
        }
        match control {
            Control::Trigger { source, seconds } => {
                if !pattern.running {
                    return Err("Arm the pattern generator before triggering".into());
                }
                if pattern.events.len() >= 4096 {
                    return Err("Rearm after 4096 simulated burst events".into());
                }
                pattern
                    .settings
                    .check_event(source, pattern.events.last().copied(), seconds)?;
                if pattern.voltage
                    && timing::picoseconds(seconds)?
                        < rack.waveform_ps().saturating_sub(pattern.origin_ps)
                {
                    return Err(
                        "The voltage clock has passed that event. Rearm or enter a later time"
                            .into(),
                    );
                }
                pattern.events.push(seconds);
            }
            Control::Settings(mut settings) => {
                settings.pod.link_edit(pattern.settings.pod);
                settings.validate()?;
                if pattern.voltage && !settings.pod.enabled(settings.protocol) {
                    pattern.running = false;
                }
                pattern.settings = settings;
            }
            Control::Run => pattern.running = true,
            Control::Stop | Control::Reset => pattern.running = false,
        }
        if pattern.running && pattern.voltage {
            rack.check_pod(id, &pattern)?;
        } else if pattern.running {
            let mut used = std::collections::BTreeSet::new();
            for (_, d) in rack.devices.iter().filter(|(other, _)| **other != id) {
                if let Some(other) = d.pattern.as_ref().filter(|p| p.running) {
                    used.extend(other.outputs());
                }
            }
            if pattern.outputs().next().is_none() {
                return Err("Connect and enable a pattern output".into());
            }
            for net in pattern.outputs() {
                if !used.insert(net) {
                    return Err(format!("Multiple pattern outputs drive N{net}"));
                }
            }
        }
        rack.devices
            .get_mut(&id)
            .ok_or("Unknown pattern generator")?
            .pattern = Some(pattern);
        if matches!(rack.mode, InstrumentMode::Waveform) {
            rack.restart_live_scopes();
            rack.cancel()?;
        }
        rack.reset_logic();
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }
}

pub struct Job {
    owner: Weak<()>,
    source: Arc<Source>,
    circuit: CircuitId,
    ideal: bool,
    end_seconds: f64,
    patterns: Vec<Pattern>,
    ticks: Vec<u64>,
    probes: Vec<Connection>,
    analyzers: Vec<(InstrumentId, Box<analyzer::Analyzer>)>,
}

enum Output {
    Frames(Arc<[Frame]>),
    Sweep(u64, Vec<(InstrumentId, Box<analyzer::Analyzer>)>),
}

pub struct Completed {
    owner: Weak<()>,
    result: Result<Output, String>,
}

impl Rack {
    pub(super) fn logic(&self) -> Result<&Circuit, String> {
        match &self.engine {
            Some(Engine::Logic(c)) => Ok(c),
            _ => Err("Select a digital instrument session".into()),
        }
    }

    pub(super) fn reset_logic(&mut self) {
        for analyzer in self
            .devices
            .values_mut()
            .filter_map(|d| d.analyzer.as_deref_mut())
        {
            analyzer.invalidate();
        }
        if let Some(Engine::Logic(c)) = &mut self.engine {
            c.reset();
        }
    }

    pub(super) fn has_patterns(&self) -> bool {
        self.devices
            .values()
            .any(|d| d.pattern.as_ref().is_some_and(|p| p.running))
    }

    pub(super) fn prepare_logic(&mut self, ticks: &[u64]) -> Result<Job, String> {
        let InstrumentMode::Digital { end_seconds, .. } = self.mode else {
            return Err("Use digital mode for logic inputs".into());
        };
        let probes: Vec<_> = self
            .devices
            .values()
            .flat_map(|d| d.probes.iter().cloned())
            .collect();
        let last = self.logic()?.last_ps();
        if ticks.is_empty()
            || ticks.len() > MAX_BATCH_FRAMES
            || probes.is_empty()
            || probes.len() > MAX_BATCH_READINGS / ticks.len()
            || last.is_some_and(|t| t >= ticks[0])
            || ticks.windows(2).any(|p| p[0] >= p[1])
            || ticks[ticks.len() - 1] > timing::picoseconds(end_seconds)?
        {
            return Err("Invalid digital instrument batch or timeline".into());
        }
        let mut job = self.logic_job(end_seconds)?;
        job.ticks = ticks.to_vec();
        job.probes = probes;
        Ok(job)
    }

    fn logic_job(&mut self, end_seconds: f64) -> Result<Job, String> {
        let InstrumentMode::Digital { ideal, .. } = self.mode else {
            return Err("Select digital mode".into());
        };
        let patterns = self
            .devices
            .values()
            .filter_map(|d| d.pattern.as_deref().filter(|p| p.running).cloned())
            .collect();
        let Some(Engine::Logic(c)) = &mut self.engine else {
            return Err("Missing digital circuit".into());
        };
        c.cancel();
        let owner = Arc::new(());
        let job = Job {
            owner: Arc::downgrade(&owner),
            source: c.source.clone(),
            circuit: self.session.circuit,
            ideal,
            end_seconds,
            patterns,
            ticks: Vec::new(),
            probes: Vec::new(),
            analyzers: Vec::new(),
        };
        c.pending = Some(owner);
        Ok(job)
    }
}

impl Job {
    fn trace(&self) -> Result<timing::TimingResult, String> {
        let mut waves = timing::Waveforms::new();
        let mut remaining = 1_000_000_usize;
        for pattern in &self.patterns {
            if self.owner.strong_count() == 0 {
                return Err("Digital acquisition cancelled".into());
            }
            for (net, edges) in
                pattern
                    .settings
                    .scheduled(pattern.nets, self.end_seconds, &pattern.events)?
            {
                remaining = remaining
                    .checked_sub(edges.len())
                    .ok_or("Too many pattern edges")?;
                if waves.insert(net, edges).is_some() {
                    return Err(format!("Multiple pattern outputs drive N{net}"));
                }
            }
        }
        timing::analyze_with_inputs(
            &self.source.document,
            &|kind| self.source.classes.get(kind).cloned(),
            self.end_seconds,
            self.ideal,
            &waves,
        )
    }

    fn run(mut self) -> Result<Output, String> {
        let trace = self.trace()?;
        if !self.analyzers.is_empty() {
            let mut remaining = MAX_BATCH_READINGS;
            for (_, analyzer) in &mut self.analyzers {
                analyzer.update(&trace, &mut remaining)?;
            }
            return Ok(Output::Sweep(trace.end_ps, self.analyzers));
        }
        let mut clock = Acquisition::new(self.circuit, Netlist::default(), Some(trace))?;
        let job = clock.prepare_batch(&self.ticks, Vec::new(), self.probes)?;
        clock.finish_batch(job.execute()).map(Output::Frames)
    }

    pub(super) fn execute(self) -> Completed {
        Completed {
            owner: self.owner.clone(),
            result: self.run(),
        }
    }
}

impl Completed {
    pub(super) fn accept(self, rack: &mut Rack) -> Result<Option<Arc<[Frame]>>, String> {
        let Some(Engine::Logic(c)) = &mut rack.engine else {
            return Err("Missing digital circuit".into());
        };
        if !c
            .pending
            .as_ref()
            .is_some_and(|owner| self.owner.ptr_eq(&Arc::downgrade(owner)))
        {
            return Err("Stale digital acquisition".into());
        }
        c.pending = None;
        match self.result? {
            Output::Frames(frames) => {
                c.last = frames.last().map(Frame::at_ps);
                Ok(Some(frames))
            }
            Output::Sweep(end, analyzers) => {
                c.last = Some(end);
                for (id, analyzer) in analyzers {
                    rack.devices
                        .get_mut(&id)
                        .ok_or("Logic analyzer removed")?
                        .analyzer = Some(analyzer);
                }
                Ok(None)
            }
        }
    }
}
