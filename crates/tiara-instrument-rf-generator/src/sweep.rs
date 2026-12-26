//! Timed RF settings, in the order visited by one scan.
use super::{Deserialize, LAST_TICK, Modulation, Serialize, Settings, phase, ticks};
use std::sync::Arc;
use tiara_simulation::instrument::picoseconds;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Manner {
    #[default]
    Frequency,
    Level,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Point {
    pub frequency_hz: f64,
    pub level_dbm: f64,
    pub dwell_seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    deny_unknown_fields,
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Sequence {
    Step {
        points: u16,
        dwell_seconds: f64,
        stop_dbm: f64,
        logarithmic: bool,
    },
    List {
        rows: Vec<Point>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Sweep {
    pub manner: Manner,
    pub down: bool,
    pub triangle: bool,
    pub sequence: Sequence,
}

#[derive(Debug, Clone)]
pub struct Segment {
    pub at: u64,
    pub end: u64,
    pub point: Point,
    pub turns: f64,
    pub index: usize,
}

fn interpolate(start: f64, stop: f64, fraction: f64) -> f64 {
    if fraction >= 1.0 {
        stop
    } else {
        (stop - start).mul_add(fraction, start)
    }
}

impl Sweep {
    fn points(&self, settings: &Settings) -> Result<Vec<Point>, String> {
        match &self.sequence {
            Sequence::Step {
                points,
                dwell_seconds,
                stop_dbm,
                logarithmic,
            } => {
                if *points < 2 || !(-110.0..=20.0).contains(stop_dbm) {
                    return Err("Use 2–65535 points and a stop level of −110 to +20 dBm.".into());
                }
                if *logarithmic && self.manner == Manner::Level {
                    return Err("A level sweep requires linear spacing.".into());
                }
                let start = settings.frequency_hz;
                let stop = settings.stop_hz;
                Ok((0..*points)
                    .map(|i| {
                        let fraction = f64::from(i) / f64::from(*points - 1);
                        let frequency_hz = if *logarithmic && i > 0 && i < *points - 1 {
                            start * (stop / start).powf(fraction)
                        } else {
                            interpolate(start, stop, fraction)
                        };
                        Point {
                            frequency_hz,
                            level_dbm: interpolate(settings.level_dbm, *stop_dbm, fraction),
                            dwell_seconds: *dwell_seconds,
                        }
                    })
                    .collect())
            }
            Sequence::List { rows } => {
                if rows.is_empty() || rows.len() > usize::from(u16::MAX) {
                    return Err("Load a sweep list with 1–65535 rows.".into());
                }
                Ok(rows.clone())
            }
        }
    }

    pub(super) fn compile(&self, settings: &Settings) -> Result<Arc<[Segment]>, String> {
        let points = self.points(settings)?;
        let n = points.len();
        let count = if self.triangle { 2 * n - 1 } else { n };
        let mut segments = Vec::with_capacity(count);
        let mut at = 0_u64;
        let mut turns = 0.;
        let minimum = if settings.modulation_enabled && settings.sweep {
            match settings.modulation {
                Modulation::Am => 0.03,
                Modulation::Fm | Modulation::Pm => 0.2,
                Modulation::Pulse => 0.05,
            }
        } else {
            0.02
        };
        for step in 0..count {
            let index = if step < n { step } else { 2 * (n - 1) - step };
            let index = if self.down { n - index - 1 } else { index };
            let mut point = points[index];
            if !(9e3..=1.5e9).contains(&point.frequency_hz)
                || !(-110.0..=20.0).contains(&point.level_dbm)
            {
                return Err(format!(
                    "Point {} must be within 9 kHz–1.5 GHz and −110 to +20 dBm.",
                    index + 1
                ));
            }
            if !(minimum..=100.0).contains(&point.dwell_seconds) {
                return Err(format!(
                    "Point {} requires {} ms to 100 s dwell for these settings.",
                    index + 1,
                    minimum * 1000.
                ));
            }
            match self.manner {
                Manner::Frequency => point.level_dbm = settings.level_dbm,
                Manner::Level => point.frequency_hz = settings.frequency_hz,
                Manner::Both => {}
            }
            let duration = picoseconds(point.dwell_seconds)?;
            segments.push(Segment {
                at,
                end: at + duration,
                point,
                turns,
                index: index + 1,
            });
            at += duration;
            if at > LAST_TICK {
                return Err("Shorten the sweep to fit the simulator clock.".into());
            }
            // Carry the fractional cycles through every boundary. Changing
            // frequency or level never restarts the RF oscillator.
            turns = (turns + phase(point.frequency_hz, ticks(duration))).fract();
        }
        Ok(segments.into())
    }
}
