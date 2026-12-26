//! A bench meter attaches to a pair of leads or an existing series branch.
//! Realistic voltage inputs load the shared network. Resistance measurements
//! run separately through the passive-network interference check.
use super::{
    AcquisitionJob, ChannelId, Connection, DcDrive, Device, Editor, Engine, Frame,
    InstrumentChannel, InstrumentId, InstrumentMode, InstrumentPort, InstrumentSession,
    NEXT_INSTANCE, Ordering, Rack,
};
use tiara_instrument_multimeter::{Meter, Mode, Settings, Unit};
use tiara_simulation::instrument::{METER_SAMPLES, picoseconds};

#[derive(Debug, Clone)]
pub(super) struct Bench {
    settings: Settings,
    pub(super) meter: Option<Meter>,
}

#[cfg(feature = "desktop")]
#[derive(serde::Serialize)]
pub(super) struct Panel {
    settings: Settings,
    held: bool,
    reading: tiara_instrument_multimeter::Reading,
    statistics: Option<tiara_instrument_multimeter::Statistics>,
    #[serde(skip_serializing_if = "Option::is_none")]
    continuity: Option<tiara_instrument_multimeter::Continuity>,
}

impl Bench {
    #[cfg(feature = "desktop")]
    pub(super) fn panel(&self) -> Panel {
        Panel {
            settings: self.settings,
            continuity: self.meter.as_ref().and_then(Meter::continuity),
            statistics: self.meter.as_ref().map(Meter::statistics),
            held: self.meter.as_ref().is_some_and(Meter::is_held),
            reading: self
                .meter
                .as_ref()
                .map_or(tiara_instrument_multimeter::Reading::Open, Meter::reading),
        }
    }

    pub(super) fn append(&self, probes: &mut Vec<Connection>, drives: &mut Vec<DcDrive>) {
        if let Some(meter) = &self.meter {
            if let Some(load) = meter.input_load() {
                drives.push(load);
            } else if !matches!(self.settings.mode.unit(), Unit::Ohms | Unit::Farads) {
                probes.push(meter.connection().clone());
            }
        }
    }

    #[cfg(feature = "desktop")]
    pub(super) fn hold(&mut self, channel: u16, hold: bool) -> Result<(), String> {
        let meter = self
            .meter
            .as_mut()
            .filter(|m| m.connection().channel().channel == channel)
            .ok_or("Select a connected multimeter channel")?;
        meter.set_hold(hold);
        if hold != meter.is_held() {
            return Err("Wait for a multimeter reading before holding".into());
        }
        Ok(())
    }
}

impl Device {
    fn bench_meter(
        rack: &Rack,
        id: InstrumentId,
        channels: &[InstrumentChannel],
        settings: Settings,
    ) -> Result<Self, String> {
        settings.validate()?;
        let passive = matches!(settings.mode.unit(), Unit::Ohms | Unit::Farads);
        if !matches!(
            (settings.mode, rack.mode),
            (
                Mode::Resistance | Mode::Continuity | Mode::Kelvin | Mode::Capacitance,
                InstrumentMode::Impedance
            ) | (Mode::DcAmperes | Mode::DcVolts, InstrumentMode::Dc)
                | (
                    Mode::AcAmperes
                        | Mode::DcAmperes
                        | Mode::AcVolts
                        | Mode::DcVolts
                        | Mode::Frequency
                        | Mode::Period,
                    InstrumentMode::Waveform
                )
        ) {
            return Err("Use impedance mode for passive tests, waveform for AC, or DC or waveform for DC readings".into());
        }
        let mut device = Self::default();
        let connect = |number, port: &InstrumentPort| {
            id.circuit.connect(
                ChannelId {
                    instrument: id,
                    channel: number,
                },
                port.resolve(rack.context.document())?,
            )
        };
        let meter = match channels {
            [] => None,
            [
                InstrumentChannel {
                    number: 1,
                    port: force @ InstrumentPort::Voltage(_),
                },
                InstrumentChannel {
                    number: 2,
                    port: sense @ InstrumentPort::Voltage(_),
                },
            ] if settings.mode == Mode::Kelvin => {
                let meter = Meter::kelvin(connect(1, force)?, connect(2, sense)?, settings)?;
                device.tests.push(meter.request()?);
                Some(meter)
            }
            _ if settings.mode == Mode::Kelvin => {
                return Err("Connect both force leads and both sense leads".into());
            }
            [
                InstrumentChannel {
                    number: 1,
                    port: port @ (InstrumentPort::Voltage(_) | InstrumentPort::SeriesMeter(_)),
                },
            ] => {
                let connection = connect(1, port)?;
                let meter = Meter::new(connection.clone(), settings)?;
                if passive {
                    device.tests.push(meter.request()?);
                } else {
                    device.probes.push(connection);
                }
                Some(meter)
            }
            _ => return Err("Use one HI/LO pair or one series current meter on channel 1".into()),
        };
        device.bench = Some(Bench { settings, meter });
        Ok(device)
    }
}

impl Rack {
    pub(super) fn update_bench(&mut self, frames: &[Frame]) -> Result<(), String> {
        if frames.len() >= 2 {
            self.update_meters(frames)?;
        }
        for meter in self
            .devices
            .values_mut()
            .filter_map(|d| d.bench.as_mut()?.meter.as_mut())
        {
            if frames.len() >= 2 || !meter.settings().mode.is_ac() {
                meter.update(frames)?;
            }
        }
        Ok(())
    }

    fn generator_interval(&self) -> Result<Option<u64>, String> {
        let mut hz = None;
        #[cfg(feature = "desktop")]
        for source in self.carriers() {
            let frequency = source.frequency_hz(self.waveform_ps())?;
            hz = Some(hz.map_or(frequency, |prior: f64| prior.min(frequency)));
        }
        for generator in self.devices.values().filter_map(|d| d.generator.as_ref()) {
            for (channel, enabled) in generator
                .settings()
                .channels
                .iter()
                .zip(generator.enabled())
            {
                if enabled && channel.shape != tiara_instrument_waveform_generator::Shape::Dc {
                    hz = Some(hz.map_or(channel.frequency_hz, |prior: f64| {
                        prior.min(channel.frequency_hz)
                    }));
                }
            }
        }
        hz.map(|f| picoseconds(f.recip() / f64::from(METER_SAMPLES)))
            .transpose()
    }
}

impl Editor {
    /// Attach or replace a multimeter. Empty channels leave the inputs open.
    ///
    /// # Errors
    /// Invalid settings, circuit owners and disconnected ports are refused
    /// without disturbing an existing connection.
    pub fn bind_bench_meter(
        &mut self,
        session: InstrumentSession,
        existing: Option<InstrumentId>,
        channels: &[InstrumentChannel],
        settings: Settings,
    ) -> Result<InstrumentId, String> {
        let rack = self.rack(session)?;
        let id = if let Some(id) = existing {
            if rack
                .devices
                .get(&id)
                .is_none_or(|device| device.bench.is_none())
            {
                return Err("Unknown multimeter".into());
            }
            id
        } else {
            InstrumentId {
                circuit: session.circuit,
                instance: NEXT_INSTANCE.fetch_add(1, Ordering::Relaxed),
            }
        };
        let device = Device::bench_meter(rack, id, channels, settings)?;
        rack.cancel()?;
        rack.devices.insert(id, device);
        rack.restart_live_scopes();
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(id)
    }

    /// Prepare a shared observation window for bench voltage and current.
    ///
    /// # Errors
    /// Refuses stale sessions, held or disconnected meters and invalid clocks.
    pub fn prepare_bench_window(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
    ) -> Result<AcquisitionJob, String> {
        let rack = self.rack(session)?;
        let meter = rack
            .devices
            .get(&id)
            .and_then(|d| d.bench.as_ref()?.meter.as_ref())
            .ok_or("Connect the multimeter leads")?;
        if meter.is_held() {
            return Err("Release multimeter Hold before acquiring".into());
        }
        self.prepare_waveform_meter_window(session)
    }

    pub(super) fn prepare_waveform_meter_window(
        &mut self,
        session: InstrumentSession,
    ) -> Result<AcquisitionJob, String> {
        let rack = self.rack(session)?;
        let Engine::Waveform(clock, waveform) = rack.engine.as_ref().ok_or("Pending setup")? else {
            return Err("Select waveform mode for voltage and current".into());
        };
        let step = match rack.generator_interval()? {
            Some(step) => step,
            None => waveform.interval.clone()?,
        };
        let start = clock.last().map_or(0, |frame| frame.at_ps() + step);
        let ticks: Vec<_> = (0..METER_SAMPLES)
            .map(|i| start + u64::from(i) * step)
            .collect();
        self.prepare_instrument_batch(session, &ticks)
    }
}

#[cfg(feature = "desktop")]
impl Editor {
    pub(super) fn control_meter_statistics(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: tiara_instrument_multimeter::StatisticsControl,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let meter = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.bench.as_mut()?.meter.as_mut())
            .ok_or("Connect a bench multimeter before changing statistics")?;
        meter.control_statistics(control);
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }
}
