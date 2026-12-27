//! CNT is a high-impedance receiver. Only solved terminal voltages enter
//! the counter, whether this device or a different instrument advanced time.
use super::super::{Connection, Frame, Rack};
use tiara_simulation::instrument::{Port, Sample};

pub(super) fn connected(input: &Connection) -> bool {
    matches!(input.port(), Port::Terminals([Some(a), Some(b)]) if a != b)
}

impl Rack {
    pub(in crate::editor::instruments) fn update_receivers(
        &mut self,
        frames: &[Frame],
    ) -> Result<(), String> {
        self.update_scopes(frames)?;
        for generator in self
            .devices
            .values_mut()
            .filter_map(|d| d.generator.as_deref_mut())
        {
            if generator.counter.active() {
                for frame in frames {
                    if let Some(Sample::Volts(volts)) = frame.sample(generator.input.channel()) {
                        generator.counter.sample(frame.at_ps(), volts);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(feature = "desktop")]
impl super::Editor {
    pub(in crate::editor::instruments) fn prepare_counter_window(
        &mut self,
        session: super::InstrumentSession,
        id: super::InstrumentId,
    ) -> Result<super::AcquisitionJob, String> {
        use super::super::Engine;
        use tiara_simulation::instrument::{MAX_BATCH_FRAMES, MAX_BATCH_READINGS};

        let rack = self.rack(session)?;
        let counter = &rack
            .devices
            .get(&id)
            .and_then(|d| d.generator.as_deref())
            .ok_or("Unknown function generator")?
            .counter;
        if !counter.active() {
            return Err("Connect and start the counter before acquiring".into());
        }
        let Engine::Waveform(clock, waveform) = rack.engine.as_ref().ok_or("Pending setup")? else {
            return Err("The counter needs a waveform session".into());
        };
        // Resolve the fastest known excitation, including other generators.
        // Long gates span several bounded jobs so Stop can interrupt them.
        let gate = counter.gate_ps();
        let mut step = (gate / 256)
            .max(1)
            .min(waveform.counter_interval.clone()?.unwrap_or(u64::MAX));
        for g in rack.devices.values().filter_map(|d| d.generator.as_deref()) {
            if let Some(limit) = g.source.max_step_ps()? {
                step = step.min((limit / 2).max(1));
            }
        }
        for carrier in rack.carriers() {
            if let Some(limit) = carrier.max_step_ps()? {
                step = step.min(limit);
            }
        }
        let start = clock.last().map_or(0, |frame| frame.at_ps() + step);
        let (drives, probes) = rack.connections()?;
        // Up to four Norton pairs per generator, including both sync lines.
        let capacity = MAX_BATCH_READINGS / (drives.len() + probes.len() + 8 * rack.devices.len());
        let count = (gate.div_ceil(step) + 1).min(MAX_BATCH_FRAMES.min(capacity) as u64);
        let ticks: Vec<_> = (0..count).map(|i| start + i * step).collect();
        self.prepare_instrument_batch(session, &ticks)
    }
}
