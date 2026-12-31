//! Connections and instantaneous samples shared by virtual instruments.
//!
//! The host assigns instance numbers within a circuit generation. Display
//! labels can change or repeat without changing the route of a sample.

use std::collections::BTreeMap;

use crate::digital_solver::timing;
pub use timing::{PulseLevel, picoseconds};

/// Limit for digital events, transient waveforms and the default clock.
/// Sparse DC sessions opt into the longer [`dc_time`] range explicitly.
pub const LAST_TICK: u64 = timing::LAST_TICK;

mod acquisition;
pub mod can;
pub mod dc_time;
pub use acquisition::{
    Acquisition, AcquisitionJob, AcquisitionReply, DriveSchedule, MAX_BATCH_FRAMES,
    MAX_BATCH_READINGS, MAX_SOURCE_STEPS, SteppedVoltage, TransientOptions,
};
mod diode_test;
mod impedance;
pub use impedance::{ImpedanceError, ImpedanceMethod, ImpedanceTest};
mod drive;
pub use drive::{DcCircuit, DcDrive, DcElement, DcSolution, TerminalReading};
mod point;
pub use point::{
    NodalCurrents, NodalPoint, PointReading, dc_nodal_currents, result_currents,
    result_currents_external, split_ac_nodal_samples,
};
mod window;
pub use window::{Quantity, SampleWindow, sample_window};
mod quick;
pub use quick::{FrequencyCounter, QuickControl, QuickStatistics, Statistic};

/// One full cycle of the slowest undamped sine. Other waveforms use a
/// fixed 1 ms observation window. Exclude the repeated endpoint.
///
/// # Errors
/// Rejects frequencies outside the clock resolution or sampling bandwidth.
pub fn meter_interval_ps(deck: &crate::spice_netlist::Netlist) -> Result<u64, String> {
    use crate::independent_source::{Waveform, read};
    let mut frequencies = deck.lines.iter().filter_map(|line| {
        let Waveform::Sinusoidal(sine) = read(line).ok()?.waveform? else {
            return None;
        };
        Some(sine.harmonic()?.0)
    });
    let (low, high) = frequencies.next().map_or((1000.0, 1000.0), |first| {
        frequencies.fold((first, first), |(low, high), hz| {
            (low.min(hz), high.max(hz))
        })
    });
    let step = picoseconds(low.recip() / f64::from(METER_SAMPLES))?;
    if step == 0 || high >= low * f64::from(METER_SAMPLES) / 2.0 {
        return Err("Source frequency exceeds the quick meter sampling bandwidth".into());
    }
    Ok(step)
}

/// Sample the fastest periodic excitation for pulse width and edge timing.
///
/// # Errors
/// Rejects periods too short for the instrument clock.
pub fn counter_interval_ps(deck: &crate::spice_netlist::Netlist) -> Result<Option<u64>, String> {
    deck.lines
        .iter()
        .filter_map(|line| {
            crate::independent_source::read(line)
                .ok()?
                .waveform?
                .nominal_period()
        })
        .reduce(f64::min)
        .map(|period| {
            let step = picoseconds(period / f64::from(METER_SAMPLES))?;
            if step == 0 {
                return Err("Source frequency exceeds counter sampling resolution".into());
            }
            Ok(step)
        })
        .transpose()
}

pub const METER_SAMPLES: u32 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CircuitId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct InstrumentId {
    pub circuit: CircuitId,
    pub instance: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChannelId {
    pub instrument: InstrumentId,
    pub channel: u16,
}

/// Electrical addresses in the owning circuit's solver deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Port {
    /// Positive then negative. A disconnected lead is distinct from ground ("0").
    Terminals([Option<String>; 2]),
    /// Current follows the orientation of the named series branch.
    Branch(String),
    /// A net in the digital timing solver.
    Digital(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    channel: ChannelId,
    port: Port,
}

impl CircuitId {
    /// Bind one instrument channel to a port in this circuit.
    ///
    /// # Errors
    /// Rejects foreign channels and malformed SPICE node or branch names.
    pub fn connect(self, channel: ChannelId, port: Port) -> Result<Connection, String> {
        if channel.instrument.circuit != self {
            return Err("The instrument belongs to another circuit".into());
        }
        let invalid = |name: &String| name.is_empty() || name.contains(char::is_whitespace);
        match &port {
            Port::Terminals(pair) if pair.iter().flatten().any(invalid) => {
                return Err("Invalid instrument terminal".into());
            }
            Port::Branch(name) if invalid(name) => return Err("Invalid instrument branch".into()),
            _ => {}
        }
        Ok(Connection { channel, port })
    }
}

impl Connection {
    fn terminals(&self) -> Result<[Option<&str>; 2], String> {
        match &self.port {
            Port::Terminals(pair) => Ok(pair.each_ref().map(Option::as_deref)),
            _ => Err("A differential measurement needs two terminal positions".into()),
        }
    }

    #[must_use]
    pub const fn channel(&self) -> ChannelId {
        self.channel
    }

    #[must_use]
    pub const fn port(&self) -> &Port {
        &self.port
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sample {
    Volts(f64),
    Amperes(f64),
    Terminal(TerminalReading),
    Digital(PulseLevel),
}

impl Sample {
    const fn valid_for(self, port: &Port) -> bool {
        match (self, port) {
            (Self::Volts(value), Port::Terminals([Some(_), Some(_)]))
            | (Self::Amperes(value), Port::Branch(_)) => value.is_finite(),
            (Self::Terminal(reading), Port::Terminals([Some(_), Some(_)])) => {
                reading.volts.is_finite() && reading.amperes.is_finite()
            }
            (Self::Digital(_), Port::Digital(_)) => true,
            _ => false,
        }
    }
}

/// One settled instant. All channels in a frame share the same tick.
#[derive(Debug)]
pub struct Frame {
    at_ps: u64,
    samples: BTreeMap<ChannelId, Sample>,
}

impl Frame {
    #[must_use]
    pub const fn at_ps(&self) -> u64 {
        self.at_ps
    }

    #[must_use]
    pub fn sample(&self, channel: ChannelId) -> Option<Sample> {
        self.samples.get(&channel).copied()
    }

    /// Ordered by instrument instance and then channel within this circuit.
    pub fn readings(&self) -> impl Iterator<Item = (ChannelId, Sample)> + '_ {
        self.samples.iter().map(|(&id, &sample)| (id, sample))
    }
}

/// One clock per acquisition. Use [`picoseconds`] on absolute
/// simulator seconds, or pass digital event ticks directly.
#[derive(Debug)]
pub struct Clock {
    limit_ps: u64,
    circuit: CircuitId,
    last_ps: Option<u64>,
}

impl Clock {
    #[must_use]
    pub const fn new(circuit: CircuitId) -> Self {
        Self {
            circuit,
            limit_ps: LAST_TICK,
            last_ps: None,
        }
    }

    fn check_tick(&self, at_ps: u64) -> Result<(), String> {
        if at_ps > self.limit_ps || self.last_ps.is_some_and(|last| at_ps <= last) {
            return Err("Instrument time must advance within the simulation range".into());
        }
        Ok(())
    }

    /// Publish simultaneous readings only after every sample passes validation.
    ///
    /// # Errors
    /// Rejects repeated, out-of-order or out-of-range ticks, empty frames,
    /// duplicate or foreign channels and invalid samples. Failure leaves
    /// the tick available for a corrected frame.
    pub fn capture<'a>(
        &mut self,
        at_ps: u64,
        readings: impl IntoIterator<Item = (&'a Connection, Sample)>,
    ) -> Result<Frame, String> {
        self.check_tick(at_ps)?;
        let mut samples = BTreeMap::new();
        for (connection, value) in readings {
            let channel = connection.channel;
            if channel.instrument.circuit != self.circuit {
                return Err("The sample belongs to another circuit".into());
            }
            if !value.valid_for(&connection.port) {
                return Err("Invalid sample for instrument port".into());
            }
            if samples.insert(channel, value).is_some() {
                return Err("Duplicate instrument channel in sample frame".into());
            }
        }
        if samples.is_empty() {
            return Err("An instrument frame needs at least one sample".into());
        }
        self.last_ps = Some(at_ps);
        Ok(Frame { at_ps, samples })
    }
}

#[cfg(test)]
mod tests;
