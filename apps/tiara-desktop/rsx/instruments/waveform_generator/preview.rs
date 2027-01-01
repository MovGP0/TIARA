use crate::instruments::units::reading;
use serde::Deserialize;
use std::fmt::Write;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Trace {
    volts: Vec<f64>,
    duration_seconds: f64,
    times_seconds: Option<Vec<f64>>,
    clipped: bool,
}

pub(super) struct Plot {
    pub time: String,
    pub range: String,
    pub clipped: bool,
    pub points: String,
    pub tracked: Option<String>,
}

impl Trace {
    fn points(&self, extent: f64) -> String {
        let times = self
            .times_seconds
            .as_ref()
            .filter(|t| t.len() == self.volts.len() && self.duration_seconds > 0.0);
        let last = u32::try_from(self.volts.len().saturating_sub(1))
            .unwrap_or(u32::MAX)
            .max(1);
        let mut points = String::new();
        for (i, v) in (0_u32..).zip(&self.volts) {
            let t = times.map_or_else(
                || f64::from(i) / f64::from(last),
                |t| t[i as usize] / self.duration_seconds,
            );
            let x = 400.0 * t;
            let y = (v / extent).mul_add(-49.0, 56.0);
            if i > 0 {
                points.push(' ');
            }
            let _ = write!(points, "{x:.2},{y:.2}");
        }
        points
    }

    pub(super) fn plot(&self, tracked: Option<&Self>) -> Plot {
        let mut samples = self
            .volts
            .iter()
            .chain(tracked.into_iter().flat_map(|t| &t.volts))
            .copied();
        let initial = samples.next().unwrap_or_default();
        let (low, high) = samples.fold((initial, initial), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let peak = high.abs().max(low.abs());
        let extent = if peak == 0.0 { 1.0 } else { peak };
        Plot {
            time: reading(self.duration_seconds, "s"),
            range: format!("{} to {}", reading(low, "V"), reading(high, "V")),
            clipped: self.clipped || tracked.is_some_and(|t| t.clipped),
            points: self.points(extent),
            tracked: tracked.map(|t| t.points(extent)),
        }
    }
}
