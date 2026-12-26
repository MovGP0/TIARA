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
    secondary: Option<tiara_instrument_multimeter::Reading>,
    schedule: Option<tiara_instrument_multimeter::Schedule>,
    statistics: Option<tiara_instrument_multimeter::Statistics>,
    #[serde(skip_serializing_if = "Option::is_none")]
    continuity: Option<tiara_instrument_multimeter::Continuity>,
}

impl Bench {
    #[cfg(feature = "desktop")]
    pub(super) fn panel(&self) -> Panel {
        Panel {
            settings: self.settings,
            secondary: self.meter.as_ref().and_then(Meter::secondary),
            schedule: self.meter.as_ref().map(Meter::schedule),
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
            if self.settings.mode == Mode::Diode {
                return;
            }
            if matches!(self.settings.mode.unit(), Unit::Ohms | Unit::Farads) {
                return;
            }
            let load = meter.input_load();
            for input in std::iter::once(meter.connection()).chain(meter.other_input()) {
                if load.as_ref().is_none_or(|d| d.connection != *input) {
                    probes.push(input.clone());
                }
            }
            drives.extend(load);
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

fn check_mode(settings: Settings, mode: InstrumentMode) -> Result<(), String> {
    settings.validate()?;
    if !matches!(
        (settings.mode, mode),
        (
            Mode::Resistance | Mode::Continuity | Mode::Kelvin | Mode::Capacitance | Mode::Diode,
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
    if matches!(mode, InstrumentMode::Dc)
        && settings
            .secondary
            .is_some_and(|secondary| !matches!(secondary, Mode::DcVolts | Mode::DcAmperes))
    {
        return Err("AC and frequency readings require a waveform session".into());
    }
    Ok(())
}

impl Device {
    fn bench_meter(
        rack: &Rack,
        id: InstrumentId,
        channels: &[InstrumentChannel],
        settings: Settings,
    ) -> Result<Self, String> {
        check_mode(settings, rack.mode)?;
        let passive = matches!(settings.mode.unit(), Unit::Ohms | Unit::Farads);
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
            [
                InstrumentChannel {
                    number: 1,
                    port: first @ (InstrumentPort::Voltage(_) | InstrumentPort::SeriesMeter(_)),
                },
                InstrumentChannel {
                    number: 2,
                    port: second @ (InstrumentPort::Voltage(_) | InstrumentPort::SeriesMeter(_)),
                },
            ] if settings.cross_port() => {
                let meter = Meter::paired(connect(1, first)?, connect(2, second)?, settings)?;
                device.probes.push(meter.connection().clone());
                device.probes.extend(meter.other_input().cloned());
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
        let mut meter = meter;
        // Toggling the second display does not disconnect the physical input.
        if let Some(old) = rack
            .devices
            .get(&id)
            .and_then(|d| d.bench.as_ref()?.meter.as_ref())
            && let Some(new) = meter.as_mut()
            && old.connection() == new.connection()
            && (!settings.cross_port() || old.other_input() == new.other_input())
            && old.settings().secondary != settings.secondary
            && (Settings {
                secondary: settings.secondary,
                ..old.settings()
            }) == settings
            && rack.devices[&id].tests == device.tests
        {
            *new = old.clone();
            new.configure(settings)?;
        }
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
            meter.observe(frames)?;
        }
        Ok(())
    }

    pub(super) fn next_bench_trigger(&self, last_ps: u64) -> Option<u64> {
        self.devices
            .values()
            .filter_map(|d| d.bench.as_ref()?.meter.as_ref()?.next_trigger())
            // A new or overdue meter (e.g. after Hold) joins the next
            // scheduled window instead of shifting its peers by one step.
            .filter(|&at| at > last_ps)
            .min()
    }

    fn generator_interval(&self) -> Result<Option<u64>, String> {
        let mut hz = None;
        #[cfg(feature = "desktop")]
        for source in self.carriers() {
            if let Some(frequency) = source.lowest_hz(self.waveform_ps())? {
                hz = Some(hz.map_or(frequency, |prior: f64| prior.min(frequency)));
            }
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
        if meter.next_trigger().is_none() {
            return Err("Release Hold or arm Single before acquiring".into());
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
        let mut start = clock.last().map_or(0, |frame| frame.at_ps() + step);
        // Only a rack of meters may skip the interval between conversions.
        // Live generators, scopes and other instruments need continuous steps.
        if rack.devices.values().all(|d| d.bench.is_some())
            && let Some(due) = rack.next_bench_trigger(clock.last().map_or(0, Frame::at_ps))
        {
            start = start.max(due);
        }
        let ticks: Vec<_> = (0..METER_SAMPLES)
            .map(|i| start + u64::from(i) * step)
            .collect();
        self.prepare_instrument_batch(session, &ticks)
    }
}

#[cfg(feature = "desktop")]
impl Editor {
    pub(super) fn trigger_meter(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        arm: bool,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        rack.devices
            .get_mut(&id)
            .and_then(|d| d.bench.as_mut()?.meter.as_mut())
            .ok_or("Connect the multimeter before triggering")?
            .trigger(arm)?;
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }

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
