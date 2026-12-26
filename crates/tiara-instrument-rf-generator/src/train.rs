//! Internal pulse train for the optional DSG800-PUG workflow.
//! Each set repeats its high interval followed by its low interval.
//! [DSG800 user guide, Train List](https://download.rigol.com/en/Manual/RF%20Signal%20Generator/DSG800/DSG800_UserGuide_EN.pdf#page=62).

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tiara_simulation::instrument::{LAST_TICK, picoseconds};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Row {
    pub on_seconds: f64,
    pub off_seconds: f64,
    pub repeat: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub enabled: bool,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Segment {
    start: u64,
    width: u64,
    period: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Compiled {
    segments: Arc<[Segment]>,
    duration: u64,
    pub(super) shortest: u64,
}

impl Settings {
    pub(super) fn compile(&self) -> Result<Option<Compiled>, String> {
        if self.enabled && self.rows.is_empty() {
            return Err("Load a pulse train before selecting Train.".into());
        }
        if self.rows.len() > 65_535 {
            return Err("Use at most 65535 pulse sets.".into());
        }
        let mut segments = Vec::with_capacity(self.rows.len());
        let mut duration = 0_u64;
        let mut shortest = u64::MAX;
        for (i, row) in self.rows.iter().enumerate() {
            let number = i + 1;
            if row.repeat == 0 || row.on_seconds < 10e-9 || row.off_seconds < 10e-9 {
                return Err(format!(
                    "Pulse set {number}: use a positive repeat count and at least 10 ns each for on and off."
                ));
            }
            let width = picoseconds(row.on_seconds)?;
            let gap = picoseconds(row.off_seconds)?;
            let period = width + gap;
            segments.push(Segment {
                start: duration,
                width,
                period,
            });
            shortest = shortest.min(width.min(gap));
            duration = period
                .checked_mul(u64::from(row.repeat))
                .and_then(|dwell| duration.checked_add(dwell))
                .filter(|&end| end <= LAST_TICK)
                .ok_or_else(|| format!("Pulse set {number} exceeds the simulation clock."))?;
        }
        Ok(self.enabled.then(|| Compiled {
            duration,
            shortest,
            segments: segments.into(),
        }))
    }
}

impl Compiled {
    // At an exact boundary the new set owns the sample. Lookup is independent
    // of the number of repeated pulses and of the previous acquisition tick.
    pub(super) fn high(&self, elapsed: u64, continuous: bool) -> bool {
        if !continuous && elapsed >= self.duration {
            return false;
        }
        let tick = elapsed % self.duration;
        let i = self
            .segments
            .partition_point(|segment| segment.start <= tick)
            - 1;
        let segment = &self.segments[i];
        (tick - segment.start) % segment.period < segment.width
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, Generator, Modulation, Pulse, Settings as Source, Trigger};
    use tiara_simulation::instrument::{ChannelId, CircuitId, InstrumentId, Port};

    fn generator() -> Result<Generator, String> {
        let circuit = CircuitId(19);
        let instrument = InstrumentId {
            circuit,
            instance: 1,
        };
        Generator::new(circuit.connect(
            ChannelId {
                instrument,
                channel: 1,
            },
            Port::Terminals([Some("in".into()), Some("0".into())]),
        )?)
    }

    fn source(trigger: Trigger) -> Source {
        Source {
            modulation: Modulation::Pulse,
            modulation_enabled: true,
            pulse: Pulse {
                output: true,
                trigger,
                ..Pulse::default()
            },
            train: Settings {
                enabled: true,
                rows: vec![
                    Row {
                        on_seconds: 500e-9,
                        off_seconds: 500e-9,
                        repeat: 2,
                    },
                    Row {
                        on_seconds: 1e-6,
                        off_seconds: 2e-6,
                        repeat: 1,
                    },
                ],
            },
            ..Source::default()
        }
    }

    #[test]
    fn unequal_high_and_low_intervals_repeat_on_exact_ticks() -> Result<(), String> {
        let mut generator = generator()?;
        let mut settings = source(Trigger::Auto);
        settings.train.rows[0].off_seconds = 10e-9;
        generator.configure(settings, 0)?;
        generator.set_enabled(true, 0)?;
        assert_eq!(generator.max_step_ps()?, Some(2_500));
        let start = 10_u64;
        generator.configure(source(Trigger::Auto), start)?;
        for (elapsed, high) in [
            (0, true),
            (499_999, true),
            (500_000, false),
            (999_999, false),
            (1_000_000, true),
            (1_500_000, false),
            (2_000_000, true),
            (2_999_999, true),
            (3_000_000, false),
            (4_999_999, false),
            (5_000_000, true),
            (500_004_000_000, false),
        ] {
            let status = generator.pulse_status(start + elapsed)?;
            assert_eq!(status.gate, high);
            assert_eq!(status.output, Some(high));
        }
        generator.sync(10_000_000)?;
        assert!(generator.pulse_status(10_000_000)?.gate);
        Ok(())
    }

    #[test]
    fn triggers_emit_one_whole_train_and_gate_follows_the_clock() -> Result<(), String> {
        for (trigger, event, delay) in [
            (Trigger::Key, Event::Key, 0),
            (Trigger::Bus, Event::Bus, 0),
            (Trigger::External, Event::TriggerIn(true), 10_000),
        ] {
            let mut device = generator()?;
            device.configure(source(trigger), 0)?;
            device.event(event, 100)?;
            let start = 100 + delay;
            assert!(device.pulse_status(start)?.gate);
            assert!(!device.pulse_status(start + 500_000)?.gate);
            assert!(device.pulse_status(start + 2_500_000)?.gate);
            assert!(!device.pulse_status(start + 5_000_000)?.gate);
            assert!(!device.pulse_status(start + 7_000_000)?.gate);
        }
        let mut device = generator()?;
        let mut settings = source(Trigger::Gate);
        device.configure(settings.clone(), 0)?;
        assert!(!device.pulse_status(0)?.gate);
        device.event(Event::TriggerIn(true), 700_000)?;
        assert!(!device.pulse_status(700_000)?.gate);
        assert!(device.pulse_status(1_000_000)?.gate);
        settings.pulse.external = true;
        device.configure(settings, 1_000_000)?;
        assert!(!device.pulse_status(1_000_000)?.gate);
        device.event(Event::PulseIn(true), 1_500_000)?;
        assert!(device.pulse_status(1_500_000)?.gate);
        Ok(())
    }

    #[test]
    fn legacy_single_pulse_and_rejected_replacements_are_preserved() -> Result<(), String> {
        let mut device = generator()?;
        let settings = source(Trigger::Auto);
        device.configure(settings.clone(), 0)?;
        let mut legacy = serde_json::json!(&settings);
        let old = legacy.as_object_mut().ok_or("Missing source fields")?;
        old.remove("train");
        let old: Source = serde_json::from_value(legacy).map_err(|why| why.to_string())?;
        assert_eq!(old.train, Settings::default());
        old.validate()?;
        let first = settings.train.rows[0];
        for rows in [
            vec![],
            vec![Row { repeat: 0, ..first }],
            vec![Row {
                off_seconds: 0.,
                ..first
            }],
            vec![Row {
                on_seconds: f64::NAN,
                ..first
            }],
            vec![Row {
                on_seconds: 1.,
                repeat: u32::MAX,
                ..first
            }],
            vec![first; 65_536],
        ] {
            let mut replacement = settings.clone();
            replacement.train.rows = rows;
            assert!(device.configure(replacement, 10).is_err());
            assert_eq!(device.settings(), &settings);
            assert!(!device.pulse_status(500_000)?.gate);
        }
        device.configure(old, 0)?;
        assert!(device.pulse_status(500_000)?.gate);
        Ok(())
    }
}
