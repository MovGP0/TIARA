use super::Settings;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Segment {
    pub start_hz: f64,
    pub stop_hz: f64,
    pub points: u32,
    pub enabled: bool,
}

impl Segment {
    fn validate(self) -> Result<(), String> {
        if self.start_hz > 0.
            && self.start_hz < self.stop_hz
            && self.stop_hz <= 4.5e9
            && (2..=1601).contains(&self.points)
        {
            Ok(())
        } else {
            Err("Use increasing positive frequencies up to 4.5 GHz and 2–1601 points.".into())
        }
    }

    fn frequency(self, i: u32, logarithmic: bool) -> f64 {
        let fraction = f64::from(i) / f64::from(self.points - 1);
        let interpolate = |a: f64, b: f64| (b - a).mul_add(fraction, a);
        if i == 0 {
            self.start_hz
        } else if i == self.points - 1 {
            self.stop_hz
        } else if logarithmic {
            interpolate(self.start_hz.ln(), self.stop_hz.ln()).exp()
        } else {
            interpolate(self.start_hz, self.stop_hz)
        }
    }
}

#[derive(PartialEq)]
pub struct Grid {
    pub hz: Vec<f64>,
    pub bands: Vec<usize>,
}

impl Settings {
    /// # Errors
    /// Rejects invalid sweep grids, marker coordinates and display settings.
    pub fn validate(&self) -> Result<(), String> {
        if !(1.0..=1e6).contains(&self.reference_ohms)
            || !self.markers_hz.iter().all(|hz| (0.0..=4.5e9).contains(hz))
            || self.reference_marker.is_some_and(|i| i > 1)
            || !(2..=1601).contains(&self.aperture)
        {
            return Err("Invalid reference impedance, marker or aperture.".into());
        }
        if self.format == super::Format::Swr && !self.parameter.reflection() {
            return Err("SWR requires S11 or S22.".into());
        }
        if self.fixture && self.parameter == super::Parameter::Transfer {
            return Err("Select an S-parameter for fixture measurement.".into());
        }
        self.grid().map(drop)
    }

    pub(super) fn grid(&self) -> Result<Grid, String> {
        let span = Segment {
            start_hz: self.start_hz,
            stop_hz: self.stop_hz,
            points: self.points,
            enabled: true,
        };
        span.validate()?;
        let segments = if self.segments.is_empty() {
            std::slice::from_ref(&span)
        } else {
            &self.segments
        };
        if segments.len() > 32 {
            return Err("Use at most 32 sweep segments.".into());
        }
        let mut grid = Grid {
            hz: vec![],
            bands: vec![],
        };
        let mut previous = 0.;
        for (index, segment) in segments.iter().enumerate() {
            segment.validate()?;
            if segment.start_hz <= previous {
                return Err("Each segment must start above the preceding stop frequency.".into());
            }
            previous = segment.stop_hz;
            if !segment.enabled {
                continue;
            }
            if grid.hz.len() + segment.points as usize > 1601 {
                return Err("The enabled segments exceed 1601 points.".into());
            }
            for i in 0..segment.points {
                let hz = segment.frequency(i, self.logarithmic);
                if grid.hz.last().is_some_and(|last| hz <= *last) {
                    return Err(
                        "The frequency interval is too small to resolve each sample.".into(),
                    );
                }
                grid.hz.push(hz);
                grid.bands.push(index);
            }
        }
        if grid.hz.is_empty() {
            return Err("Enable at least one segment.".into());
        }
        Ok(grid)
    }
}
