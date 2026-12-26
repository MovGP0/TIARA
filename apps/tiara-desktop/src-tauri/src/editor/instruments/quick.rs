//! Quick meters share one transient clock and one loaded circuit.
use super::{
    AcquisitionJob, ChannelId, Device, Editor, Engine, Frame, InstrumentPort, InstrumentSession,
    Rack,
};
use tiara_circuit::{
    schematic_document::{Document, Id},
    spice_netlist::{ProbeKind, schematic_probes},
};
use tiara_instrument_ammeter as ammeter;
use tiara_instrument_voltmeter as voltmeter;
use tiara_simulation::instrument::{METER_SAMPLES, Port};

#[derive(Debug, serde::Serialize)]
pub(in crate::editor) struct QuickInfo {
    id: Id,
    device: &'static str,
    positive: Option<String>,
    reference: Option<String>,
    branch: Option<String>,
    error: Option<String>,
}

pub(in crate::editor) fn quick_info(document: &Document) -> Vec<QuickInfo> {
    schematic_probes(document)
        .into_iter()
        .map(|(id, kind, port)| {
            let device = match kind {
                ProbeKind::Voltmeter => "voltmeter",
                ProbeKind::Ammeter => "ammeter",
            };
            QuickInfo {
                id,
                device,
                positive: port.as_ref().ok().map(|p| p.positive.clone()),
                reference: port.as_ref().ok().map(|p| p.reference.clone()),
                branch: port.as_ref().ok().and_then(|p| p.branch.clone()),
                error: port.err(),
            }
        })
        .collect()
}

#[derive(Debug, Clone)]
pub(super) enum Meter {
    Voltage(voltmeter::Meter),
    Current(ammeter::Meter),
}

impl Meter {
    #[cfg(feature = "desktop")]
    pub(super) const fn target(&self) -> ChannelId {
        match self {
            Self::Voltage(v) => v.connection().channel(),
            Self::Current(a) => a.connection().channel(),
        }
    }

    #[cfg(feature = "desktop")]
    pub(super) const fn held(&self) -> bool {
        match self {
            Self::Voltage(v) => v.is_held(),
            Self::Current(a) => a.is_held(),
        }
    }
}

impl Device {
    pub(super) fn attach_meter(
        &mut self,
        document: &Document,
        target: ChannelId,
        port: &InstrumentPort,
    ) -> Result<(), String> {
        let circuit = target.instrument.circuit;
        let resolve = |id, kind| {
            schematic_probes(document)
                .into_iter()
                .find(|(meter, device, _)| *meter == id && *device == kind)
                .ok_or("Select a matching schematic meter")?
                .2
        };
        self.quick.push(match port {
            InstrumentPort::SchematicVoltmeter { meter, settings } => {
                let v = resolve(*meter, ProbeKind::Voltmeter)?;
                let leads = Port::Terminals([Some(v.positive), Some(v.reference)]);
                let mut model = voltmeter::Meter::new(circuit.connect(target, leads)?)?;
                model.configure(*settings);
                Meter::Voltage(model)
            }
            InstrumentPort::SchematicAmmeter { meter, settings } => {
                let a = resolve(*meter, ProbeKind::Ammeter)?;
                let branch = Port::Branch(a.branch.ok_or("Missing ammeter branch")?);
                let mut model = ammeter::Meter::new(circuit.connect(target, branch)?)?;
                model.configure(*settings);
                Meter::Current(model)
            }
            _ => return Err("Select a quick meter".into()),
        });
        Ok(())
    }
}

impl Rack {
    pub(super) fn update_meters(&mut self, frames: &[Frame]) -> Result<(), String> {
        // Publish only after every channel has a complete window.
        let mut updated = Vec::new();
        for mut meter in self.devices.values().flat_map(|d| d.quick.iter().cloned()) {
            match &mut meter {
                Meter::Voltage(v) => {
                    v.update(frames)?;
                }
                Meter::Current(a) => {
                    a.update(frames)?;
                }
            }
            updated.push(meter);
        }
        for (meter, new) in self
            .devices
            .values_mut()
            .flat_map(|d| &mut d.quick)
            .zip(updated)
        {
            *meter = new;
        }
        Ok(())
    }
}

impl Editor {
    /// Prepare one uniform sample window for all connected quick meters.
    ///
    /// # Errors
    /// Rejects missing channels, expired clocks and stale sessions.
    pub fn prepare_meter_window(
        &mut self,
        session: InstrumentSession,
    ) -> Result<AcquisitionJob, String> {
        let Engine::Quick(clock, step) = self.rack(session)?.engine_mut()? else {
            return Err("Select a quick meter session".into());
        };
        let start = clock.last().map_or(0, |frame| frame.at_ps() + *step);
        let ticks: Vec<_> = (0..METER_SAMPLES)
            .map(|i| start + u64::from(i) * *step)
            .collect();
        self.prepare_instrument_batch(session, &ticks)
    }

    #[cfg(feature = "desktop")]
    pub(super) fn quick_statistics(
        &mut self,
        session: InstrumentSession,
        target: ChannelId,
        control: tiara_simulation::instrument::QuickControl,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let meter = rack
            .devices
            .get_mut(&target.instrument)
            .and_then(|device| device.quick.iter_mut().find(|m| m.target() == target))
            .ok_or("Unknown quick meter channel")?;
        match meter {
            Meter::Voltage(v) => v.control_statistics(control)?,
            Meter::Current(a) => a.control_statistics(control)?,
        }
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }

    #[cfg(feature = "desktop")]
    pub(super) fn hold_meter(
        &mut self,
        session: InstrumentSession,
        target: ChannelId,
        hold: bool,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        if let Some(bench) = rack
            .devices
            .get_mut(&target.instrument)
            .and_then(|device| device.bench.as_mut())
        {
            bench.hold(target.channel, hold)?;
            rack.cancel()?;
            self.instrument_revision = self.instrument_revision.wrapping_add(1);
            return Ok(());
        }
        let meter = rack
            .devices
            .get_mut(&target.instrument)
            .and_then(|device| device.quick.iter_mut().find(|m| m.target() == target))
            .ok_or("Unknown quick meter channel")?;
        match meter {
            Meter::Voltage(v) => v.set_hold(hold),
            Meter::Current(a) => a.set_hold(hold),
        }
        if hold != meter.held() {
            return Err("Wait for a meter reading before holding".into());
        }
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }
}
