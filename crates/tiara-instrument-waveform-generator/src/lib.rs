//! Dual function generator with ideal timing and a resistive output stage.
//!
//! The [DG1022Z guide](https://au.rigol.com/Images/DG1000Z_UserGuide_EN_tcm7-2800.pdf)
//! provides the output impedance, load compensation, carrier limits and internal
//! sweep/burst behavior. Simulated trigger and gate inputs share the circuit clock.
//! Noise uses a repeatable, bounded sample stream. The model omits jitter,
//! DAC quantization and overload protection.
//! Output switches start off. Preserve only [Settings] between sessions.
//! [`Generator::couple`] links carrier parameters. [`Generator::track`] shares
//! one signal clock, while [`Generator::copy_channel`] snapshots settings only.

mod burst;
mod counter;
mod coupling;
mod edges;
mod entry;
mod modulation;
mod pair;
mod pulse;
mod settings;
mod sum;
mod sweep;
mod sync_output;
mod synthesis;
mod timing;
mod waveform;
pub use burst::{Burst, BurstKind, Idle};
pub use counter::{
    Counter, CounterControl, CounterCoupling, CounterDisplay, CounterMeasure, CounterPanel,
    CounterReading, CounterSettings, CounterState, CounterStatistics,
};
pub use coupling::{Axis, Coupling, Relation, RelationKind, Track};
pub use entry::Entry;
use modulation::Integral;
pub use modulation::{ModWave, Modulation, ModulationKind, Source};
pub use settings::{Channel, Mode, Settings, Shape};
pub use sum::Sum;
pub use sweep::{Sweep, SweepKind};
pub use sync_output::SyncOutput;
pub use synthesis::{Harmonic, Harmonics, NOISE_RATE_HZ, Selection};
use tiara_simulation::instrument::{ChannelId, Connection, DcDrive, DcElement, LAST_TICK, Port};
use timing::Run;
pub use timing::{State, Timing, Trigger};
pub use waveform::Preview;

/// Each output uses a fixed resistance, independent of the requested load.
pub const OUTPUT_OHMS: f64 = 50.0;

/// One instance on the shared circuit clock. Public channel indices start at zero.
///
/// Solver channel numbers 1 and 2 are the source branches, 11 and 12 the
/// corresponding parallel resistances of the Norton equivalent. Channel 3
/// is reserved for the non-loading [`Counter`] probe. Optional sync ports
/// 4 and 5 use the same output topology with shunts 14 and 15.
#[derive(Debug, Clone)]
pub struct Generator {
    connections: [Connection; 2],
    sync_connections: [Option<Connection>; 2],
    counter_enabled: bool,
    settings: Settings,
    configured: bool,
    integrals: [Integral; 2],
    enabled: [bool; 2],
    origins: [u64; 2],
    runs: [Run; 2],
    last_change: u64,
}

impl Generator {
    /// # Errors
    /// Requires terminal channels 1 and 2 on one instrument. Open leads are valid.
    pub fn new(connections: [Connection; 2]) -> Result<Self, String> {
        Self::validate_ports(&connections)?;
        Ok(Self {
            connections,
            sync_connections: [None, None],
            counter_enabled: false,
            settings: Settings::default(),
            configured: false,
            integrals: Default::default(),
            enabled: [false; 2],
            origins: [0; 2],
            runs: [Run::RESET; 2],
            last_change: 0,
        })
    }

    fn validate_ports(ports: &[Connection; 2]) -> Result<(), String> {
        if ports[0].channel().instrument != ports[1].channel().instrument
            || ports.iter().zip(1..=2).any(|(port, number)| {
                port.channel().channel != number || !matches!(port.port(), Port::Terminals(_))
            })
        {
            return Err("The generator requires terminal pairs on channels 1 and 2".into());
        }
        Ok(())
    }

    /// # Errors
    /// Refuses foreign ports. Rewired outputs are switched off.
    pub fn reconnect(&mut self, connections: [Connection; 2]) -> Result<(), String> {
        Self::validate_ports(&connections)?;
        if self.connections[0].channel().instrument != connections[0].channel().instrument {
            return Err("Cannot transfer a generator between instruments".into());
        }
        for (i, connection) in connections.iter().enumerate() {
            if self.connections[i] != *connection {
                self.switch(i, false, self.last_change);
            }
        }
        self.connections = connections;
        Ok(())
    }

    #[must_use]
    pub const fn connections(&self) -> &[Connection; 2] {
        &self.connections
    }

    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    #[must_use]
    pub const fn enabled(&self) -> [bool; 2] {
        self.enabled
    }

    /// A fresh device accepts a validated stored pair. Subsequent edits
    /// propagate active relations and cannot replace their configuration.
    /// Timing edits restart only the affected carrier. Changing amplitude,
    /// offset or load preserves the phase of a running output.
    ///
    /// # Errors
    /// Invalid controls or timestamps leave both channels unchanged.
    pub fn configure(&mut self, mut settings: Settings, at_ps: u64) -> Result<(), String> {
        self.check_time(at_ps)?;
        if self.configured {
            settings.propagate(&self.settings)?;
        }
        self.install(settings, at_ps)
    }

    fn check_time(&self, at_ps: u64) -> Result<(), String> {
        if at_ps > LAST_TICK || at_ps < self.last_change {
            return Err("Stale or out-of-range generator timestamp".into());
        }
        Ok(())
    }

    /// # Errors
    /// Requires a valid index and timestamp. Connect both leads before enabling.
    pub fn set_enabled(&mut self, channel: usize, enabled: bool, at_ps: u64) -> Result<(), String> {
        self.check_time(at_ps)?;
        let port = self
            .connections
            .get(channel)
            .ok_or("Unknown generator channel")?;
        if enabled && !matches!(port.port(), Port::Terminals([Some(a),Some(b)]) if a!=b) {
            return Err("Connect both generator leads to distinct nodes".into());
        }
        self.switch(channel, enabled, at_ps);
        self.last_change = at_ps;
        Ok(())
    }

    /// Start both waveforms at their configured phases on one tick.
    ///
    /// # Errors
    /// Requires a valid timestamp on this timeline.
    pub fn sync(&mut self, at_ps: u64) -> Result<(), String> {
        self.check_time(at_ps)?;
        self.origins = [at_ps; 2];
        self.runs = [Run::RESET; 2];
        self.last_change = at_ps;
        Ok(())
    }

    /// Disarm the outputs and restart the clock, preserving user settings.
    pub const fn reset(&mut self) {
        self.enabled = [false; 2];
        self.origins = [0; 2];
        self.runs = [Run::RESET; 2];
        self.last_change = 0;
    }

    #[must_use]
    pub fn preview(&self) -> [Preview; 2] {
        std::array::from_fn(|i| {
            let mut display = self.settings.channels[i].preview(&self.integrals[i]);
            if self.inverted(i) {
                for v in &mut display.volts {
                    *v = -*v;
                }
            }
            display
        })
    }

    /// Largest recommended step for transient integration. DC needs no limit.
    ///
    /// # Errors
    /// Refuses features faster than the simulator clock.
    pub fn max_step_ps(&self) -> Result<Option<u64>, String> {
        let interval = self
            .settings
            .channels
            .iter()
            .zip(self.enabled)
            .zip(self.runs)
            .filter(|((wave, enabled), run)| {
                *enabled && (wave.mode != Mode::Burst || run.started(wave))
            })
            .filter_map(|((channel, _), _)| channel.sample_interval())
            .chain((0..2).filter_map(|i| self.sync_clock(i)?.period.map(|period| period / 8.)))
            .reduce(f64::min);
        interval
            .map(|dt| {
                let ps = (dt * 1e12).floor();
                if ps < 1.0 {
                    return Err("Generator requires sub-picosecond samples".into());
                }
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                Ok((ps as u64).min(LAST_TICK))
            })
            .transpose()
    }

    /// Snapshot of active carrier and sync source pairs. Time comes from the
    /// acquisition, so a failed solve can retry the same tick without drift.
    ///
    /// # Errors
    /// Refuses invalid timestamps or electrical ports.
    pub fn drives(&self, at_ps: u64) -> Result<Vec<DcDrive>, String> {
        self.check_time(at_ps)?;
        let mut drives = Vec::with_capacity(4);
        for (i, source) in self.connections.iter().enumerate() {
            if !self.enabled[i] {
                continue;
            }
            // LAST_TICK bounds the exact integer range of binary64.
            #[allow(clippy::cast_precision_loss)]
            let elapsed = (at_ps - self.origins[i]) as f64 / 1e12;
            let volts =
                self.settings.channels[i].open_circuit(elapsed, &self.integrals[i], self.runs[i]);
            let volts = if self.inverted(i) { -volts } else { volts };
            push_source(&mut drives, source, volts)?;
            if let Some((sync, ttl)) = self.sync_drive(i, elapsed) {
                push_source(&mut drives, sync, ttl)?;
            }
        }
        Ok(drives)
    }
}

fn push_source(drives: &mut Vec<DcDrive>, source: &Connection, volts: f64) -> Result<(), String> {
    let id = source.channel();
    let shunt = id.instrument.circuit.connect(
        ChannelId {
            channel: id.channel + 10,
            ..id
        },
        source.port().clone(),
    )?;
    drives.push(DcDrive {
        connection: source.clone(),
        element: DcElement::Amperes(-volts / OUTPUT_OHMS),
    });
    drives.push(DcDrive {
        connection: shunt,
        element: DcElement::Ohms(OUTPUT_OHMS),
    });
    Ok(())
}

#[cfg(test)]
mod tests;
