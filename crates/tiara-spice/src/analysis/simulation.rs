//! Synchronous simulation events. The immutable circuit supplies the topology.
//! Each execution owns its solver history and streams borrowed solutions.
use super::{C, Circuit, DcOverride, Error, Point, Sweep};
use crate::NoisePoint;
mod time;
pub use time::{Sampler, TimeSweep};

/// Bit assignments shared with the upstream simulation enumerators.
/// The analysis determines the interpretation of each low bit.
pub mod mask {
    pub const EXPORTS: u32 = 0x0000_ffff;
    pub const ACTIONS: u32 = 0xffff_0000;
    pub const OPERATING_POINT: u32 = 1;
    pub const SWEEP: u32 = 1;
    pub const TRANSIENT: u32 = 2;
    pub const SMALL_SIGNAL: u32 = 2;
    pub const NOISE: u32 = 4;
}

/// Each discriminant is a single action bit for [`Simulation::run`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Action {
    BeforeSetup = 0x0001_0000,
    AfterSetup = 0x0002_0000,
    BeforeValidation = 0x0004_0000,
    AfterValidation = 0x0008_0000,
    BeforeExecute = 0x0010_0000,
    AfterExecute = 0x0020_0000,
    BeforeUnsetup = 0x0040_0000,
    AfterUnsetup = 0x0080_0000,
    BeforeTemperature = 0x0100_0000,
    AfterTemperature = 0x0200_0000,
}

/// Configure one reusable analysis. Each sweep starts at its supplied position.
#[derive(Debug, Clone)]
pub enum Analysis<'s> {
    OperatingPoint,
    Dc {
        source: &'s str,
        sweep: Sweep,
    },
    Ac {
        frequencies: Sweep,
        drives: &'s [(&'s str, C)],
    },
    Noise {
        frequencies: Sweep,
        input: &'s str,
        output: [&'s str; 2],
    },
    Transient(TimeSweep<'s>),
}

/// Data is borrowed until the callback returns. Copy only the measurements needed.
#[derive(Debug, Clone, Copy)]
pub enum EventKind<'p, 'a> {
    Action(Action),
    OperatingPoint(&'p Point<'a, f64>),
    Sweep {
        value: f64,
        point: &'p Point<'a, f64>,
    },
    SmallSignal {
        hz: f64,
        point: &'p Point<'a, C>,
    },
    Noise(&'p NoisePoint<'a>),
    Transient {
        time: f64,
        point: &'p Point<'a, f64>,
    },
    /// A sampler's independent callback precedes the regular transient export.
    Sample {
        sampler: usize,
        time: f64,
        point: &'p Point<'a, f64>,
    },
}

impl EventKind<'_, '_> {
    /// Upstream yield flag, or `None` for a sampler callback independent of the mask.
    #[must_use]
    pub const fn flag(self) -> Option<u32> {
        Some(match self {
            Self::Action(action) => action as u32,
            Self::OperatingPoint(_) => mask::OPERATING_POINT,
            Self::Sweep { .. } => mask::SWEEP,
            Self::SmallSignal { .. } => mask::SMALL_SIGNAL,
            Self::Noise(_) => mask::NOISE,
            Self::Transient { .. } => mask::TRANSIENT,
            Self::Sample { .. } => return None,
        })
    }
}

/// Zero-based run and execution counters. Repeating increments only `pass`.
#[derive(Debug, Clone, Copy)]
pub struct Event<'p, 'a> {
    pub run: u64,
    pub pass: u32,
    pub kind: EventKind<'p, 'a>,
}

/// Lifecycle state visible to a simulation observer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimulationStatus {
    Idle,
    Setup,
    Validation,
    Running,
}

impl Event<'_, '_> {
    /// State at the point where the event is delivered. Setup, validation and
    /// teardown change state between their respective before and after events.
    #[must_use]
    pub const fn status(self) -> SimulationStatus {
        match self.kind {
            EventKind::Action(Action::BeforeSetup | Action::AfterUnsetup) => SimulationStatus::Idle,
            EventKind::Action(Action::AfterSetup | Action::BeforeValidation) => {
                SimulationStatus::Setup
            }
            EventKind::Action(Action::AfterValidation) => SimulationStatus::Validation,
            _ => SimulationStatus::Running,
        }
    }
}

#[derive(Debug)]
pub enum Control<'s> {
    Continue,
    /// During execution, request another pass without repeating setup or validation.
    Repeat,
    /// At `BeforeExecute` of an operating-point analysis only. Changes last one pass.
    Bias(Vec<DcOverride<'s>>),
}

/// A bound analysis. Exclusive access prevents overlapping runs on one instance.
#[derive(Debug)]
pub struct Simulation<'s, 'a> {
    circuit: &'s Circuit<'a>,
    analysis: Analysis<'s>,
    validated: bool,
    next_run: u64,
}

struct Dispatch<'f, 's, 'a> {
    observer: &'f mut dyn FnMut(Event<'_, 'a>) -> Result<Control<'s>, Error>,
    mask: u32,
    run: u64,
    pass: u32,
    repeat: bool,
    bias: Option<Vec<DcOverride<'s>>>,
}

impl<'a> Dispatch<'_, '_, 'a> {
    fn emit(&mut self, kind: EventKind<'_, 'a>) -> Result<(), Error> {
        if kind.flag().is_some_and(|bit| self.mask & bit == 0) {
            return Ok(());
        }
        let event = Event {
            run: self.run,
            pass: self.pass,
            kind,
        };
        match (kind, (self.observer)(event)?) {
            (_, Control::Continue) => {}
            (EventKind::Action(Action::BeforeExecute), Control::Bias(changes)) => {
                self.bias = Some(changes);
            }
            (_, Control::Repeat)
                if event.status() == SimulationStatus::Running
                    && !matches!(kind, EventKind::Action(Action::BeforeUnsetup)) =>
            {
                self.repeat = true;
            }
            _ => return Err(Error::InvalidValue("simulation event control".into())),
        }
        Ok(())
    }

    fn action(&mut self, action: Action) -> Result<(), Error> {
        self.emit(EventKind::Action(action))
    }
}

impl<'s, 'a> Simulation<'s, 'a> {
    #[must_use]
    pub const fn new(circuit: &'s Circuit<'a>, analysis: Analysis<'s>) -> Self {
        Self {
            circuit,
            analysis,
            validated: false,
            next_run: 0,
        }
    }

    /// Set up and validate the analysis, then execute it. Use [`mask::EXPORTS`]
    /// for ordinary exports or `u32::MAX` to also receive all lifecycle actions.
    /// Masking events never skips solving or sampling.
    ///
    /// # Errors
    /// Returns the first validation, solver or observer error. No later events
    /// are delivered for that run. Its private numerical state is discarded.
    pub fn run(
        &mut self,
        mask: u32,
        mut observer: impl FnMut(Event<'_, 'a>) -> Result<Control<'s>, Error>,
    ) -> Result<(), Error> {
        self.start(false, mask, &mut observer)
    }

    /// Reuse a validated analysis, skipping setup and validation. Numerical
    /// state, sweep iterators and sampler positions start fresh.
    ///
    /// # Errors
    /// Requires a prior successful validation. Propagates errors as in [`Self::run`].
    pub fn rerun(
        &mut self,
        mask: u32,
        mut observer: impl FnMut(Event<'_, 'a>) -> Result<Control<'s>, Error>,
    ) -> Result<(), Error> {
        self.start(true, mask, &mut observer)
    }

    fn start(
        &mut self,
        rerun: bool,
        mask: u32,
        observer: &mut dyn FnMut(Event<'_, 'a>) -> Result<Control<'s>, Error>,
    ) -> Result<(), Error> {
        if rerun && !self.validated {
            return Err(Error::InvalidValue("rerun before validation".into()));
        }
        let mut events = Dispatch {
            observer,
            mask,
            run: self.next_run,
            pass: 0,
            repeat: false,
            bias: None,
        };
        self.next_run = self
            .next_run
            .checked_add(1)
            .ok_or_else(|| Error::InvalidValue("simulation run count".into()))?;
        if !rerun {
            events.action(Action::BeforeSetup)?;
            self.validated = false;
            self.bind()?;
            events.action(Action::AfterSetup)?;
            events.action(Action::BeforeValidation)?;
            self.circuit.check_topology(&super::Drive::default())?;
            if let Analysis::Transient(config) = &self.analysis {
                config.validate()?;
            }
            self.validated = true;
            events.action(Action::AfterValidation)?;
        }
        loop {
            events.repeat = false;
            events.action(Action::BeforeExecute)?;
            if events.bias.is_some() && !matches!(self.analysis, Analysis::OperatingPoint) {
                return Err(Error::InvalidValue("bias outside operating point".into()));
            }
            // Device models already carry their effective temperature parameters.
            events.action(Action::BeforeTemperature)?;
            events.action(Action::AfterTemperature)?;
            self.execute(&mut events)?;
            events.action(Action::AfterExecute)?;
            if !events.repeat {
                break;
            }
            events.pass = events
                .pass
                .checked_add(1)
                .ok_or_else(|| Error::InvalidValue("simulation repeat count".into()))?;
        }
        events.action(Action::BeforeUnsetup)?;
        events.action(Action::AfterUnsetup)
    }

    fn bind(&self) -> Result<(), Error> {
        match &self.analysis {
            Analysis::OperatingPoint => {}
            Analysis::Dc { source, sweep } => {
                self.circuit.check_source(source)?;
                if sweep.len() == 0 {
                    return Err(Error::InvalidSweep);
                }
            }
            Analysis::Ac { drives, .. } => {
                self.circuit.excitations(drives)?;
            }
            Analysis::Noise { input, output, .. } => {
                self.circuit.check_source(input)?;
                for &node in output {
                    if !self.circuit.nodes.contains_key(node) {
                        return Err(Error::Unknown(node.into()));
                    }
                }
            }
            Analysis::Transient(config) => {
                self.circuit.excitations(&config.initial_drives()?)?;
            }
        }
        Ok(())
    }

    fn execute(&self, events: &mut Dispatch<'_, 's, 'a>) -> Result<(), Error> {
        let c = self.circuit;
        match &self.analysis {
            Analysis::OperatingPoint => {
                let point = c.op_at(events.bias.take().unwrap_or_default(), None)?;
                events.emit(EventKind::OperatingPoint(&point))?;
            }
            Analysis::Dc { source, sweep } => {
                for sample in c.dc(source, sweep.clone())? {
                    let (value, point) = sample?;
                    events.emit(EventKind::Sweep {
                        value,
                        point: &point,
                    })?;
                }
            }
            Analysis::Ac {
                frequencies,
                drives,
            } => {
                events.emit(EventKind::OperatingPoint(&c.op()?))?;
                for sample in c.ac_sweep(frequencies.clone(), drives) {
                    let (hz, point) = sample?;
                    events.emit(EventKind::SmallSignal { hz, point: &point })?;
                }
            }
            Analysis::Noise {
                frequencies,
                input,
                output,
            } => {
                if frequencies.len() == 0 {
                    return Ok(());
                }
                let analysis = c.noise(input, output[0], output[1])?;
                events.emit(EventKind::OperatingPoint(&c.op()?))?;
                for hz in frequencies.clone() {
                    let point = c.ac(hz, &[(input, C::from(1.))])?;
                    events.emit(EventKind::SmallSignal { hz, point: &point })?;
                    events.emit(EventKind::Noise(&analysis.at(hz)?))?;
                }
            }
            Analysis::Transient(config) => config.execute(c, events)?,
        }
        Ok(())
    }
}
