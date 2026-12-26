//! Ground-referenced outputs join the same transient solve as voltage probes.
use super::{Connection, Device, InstrumentId, Pattern, Port, Rack};
use std::collections::BTreeSet;
use tiara_instrument_pattern_generator::{Kind, Protocol};
use tiara_simulation::instrument::SteppedVoltage;

impl Device {
    pub(super) fn pod_channels(&self) -> Result<[Option<u32>; 18], String> {
        let mut channels = [None; 18];
        if !self.drives.is_empty() || !self.tests.is_empty() {
            return Err("Use pod voltage leads only".into());
        }
        for lead in &self.probes {
            let channel = lead.channel().channel;
            if !(1..=18).contains(&channel) {
                return Err("Select D0–D15 or C0–C1".into());
            }
            node(lead)?;
            channels[usize::from(channel - 1)] = Some(u32::from(channel));
        }
        Ok(channels)
    }

    pub(in super::super) fn active_pod(&self) -> bool {
        self.pattern
            .as_ref()
            .is_some_and(|p| p.voltage && p.running)
    }

    fn outputs<'a>(&'a self, pattern: &'a Pattern) -> impl Iterator<Item = &'a Connection> {
        self.probes.iter().filter(|lead| {
            pattern
                .settings
                .drives(usize::from(lead.channel().channel - 1))
        })
    }
}

fn node(lead: &Connection) -> Result<&str, String> {
    if let Port::Terminals([Some(high), Some(low)]) = lead.port()
        && low == tiara_circuit::spice_netlist::GROUND
        && high != low
    {
        return Ok(high);
    }
    Err("Connect each pod output to a non-ground node with a ground reference".into())
}

impl Rack {
    pub(super) fn check_pod(&self, id: InstrumentId, pattern: &Pattern) -> Result<(), String> {
        let settings = &pattern.settings;
        if !settings.pod.enabled(settings.protocol) {
            return Err("Enable the selected pod bank before arming".into());
        }
        if pattern.outputs().next().is_none() {
            return Err("Connect and enable a voltage output".into());
        }
        let mut driven = BTreeSet::new();
        for (key, device) in &self.devices {
            let active = if *key == id {
                pattern
            } else if let Some(other) = device.pattern.as_deref().filter(|p| p.running) {
                other
            } else {
                continue;
            };
            for lead in device.outputs(active) {
                let net = node(lead)?;
                if !driven.insert(net) {
                    return Err(format!("Multiple pod outputs drive {net}"));
                }
                let index = usize::from(lead.channel().channel - 1);
                if active.settings.protocol == Protocol::Lanes
                    && let Some(lane) = active.settings.lanes.get(index)
                    && lane.kind == Kind::Data
                    && lane.bits.contains('X')
                {
                    return Err(format!(
                        "D{index} contains X. Use digital events or replace X to drive a voltage"
                    ));
                }
            }
        }
        Ok(())
    }

    pub(in super::super) fn pod_steps(&self, end_ps: u64) -> Result<Vec<SteppedVoltage>, String> {
        let mut sources = Vec::new();
        for device in self.devices.values().filter(|d| d.active_pod()) {
            let p = device.pattern.as_deref().ok_or("Missing pod")?;
            let first = self.waveform_ps().saturating_sub(p.origin_ps);
            let last = end_ps
                .checked_sub(p.origin_ps)
                .ok_or("Sweep ends before pod start")?;
            // Acquisition ticks are bounded by the exact binary64 integer range.
            #[allow(clippy::cast_precision_loss)]
            let end = last as f64 / 1e12;
            let waves = p.settings.scheduled_window(p.nets, first, end, &p.events)?;
            for lead in device.outputs(p) {
                let number = u32::from(lead.channel().channel);
                let edges = waves.get(&number).ok_or("Missing pod timeline")?;
                let levels = edges
                    .iter()
                    .map(|edge| {
                        let volts = p.settings.pod.voltage(p.settings.protocol, edge.level)?;
                        Ok::<_, String>((p.origin_ps + edge.at_ps, volts))
                    })
                    .collect::<Result<_, _>>()?;
                sources.push(SteppedVoltage {
                    connection: lead.clone(),
                    levels,
                });
            }
        }
        Ok(sources)
    }
}
