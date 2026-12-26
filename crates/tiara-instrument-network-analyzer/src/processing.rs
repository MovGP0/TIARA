//! Display processing never consumes or replaces the complex acquisition.
use super::{Analyzer, Complex64 as C, Parameter, Point, Trace, measure};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Extension {
    pub enabled: bool,
    pub delay_seconds: f64,
    pub loss_db: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Math {
    #[default]
    Off,
    Sum,
    Difference,
    Product,
    Ratio,
}

impl Math {
    fn calculate(self, value: C, memory: C) -> Result<C, String> {
        Ok(match self {
            Self::Off => value,
            Self::Sum => value + memory,
            Self::Difference => value - memory,
            Self::Product => value * memory,
            Self::Ratio if memory.norm() <= f64::EPSILON => {
                return Err("Trace memory contains a zero divisor.".into());
            }
            Self::Ratio => value / memory,
        })
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Processing {
    pub extensions: [Extension; 2],
    pub math: Math,
    pub memory: Option<Vec<Point>>,
    #[serde(skip)]
    pub(super) raw: Vec<Point>,
}

impl Processing {
    fn compensate(&self, point: &Point, parameter: Parameter) -> C {
        let mut value = C::new(point.real, point.imaginary);
        let path = match parameter {
            Parameter::S11 => [0, 0],
            Parameter::S22 => [1, 1],
            Parameter::S21 | Parameter::S12 | Parameter::Transfer => [0, 1],
        };
        for port in path {
            let ext = self.extensions[port];
            if ext.enabled && (ext.delay_seconds != 0. || ext.loss_db != 0.) {
                value *= C::from_polar(
                    10_f64.powf(ext.loss_db / 20.),
                    TAU * point.frequency_hz * ext.delay_seconds,
                );
            }
        }
        value
    }
}

impl Analyzer {
    #[must_use]
    pub const fn processing(&self) -> &Processing {
        &self.processing
    }

    /// # Errors
    /// Invalid or nonfinite port extensions leave the response intact.
    pub fn extend_ports(&mut self, extensions: [Extension; 2]) -> Result<(), String> {
        if extensions.iter().any(|e| {
            !(-1.0..=1.0).contains(&e.delay_seconds) || !(-300.0..=300.0).contains(&e.loss_db)
        }) {
            return Err("Use a delay within ±1 s and loss within ±300 dB per port.".into());
        }
        let previous = std::mem::replace(&mut self.processing.extensions, extensions);
        if let Err(why) = self.refresh() {
            self.processing.extensions = previous;
            return Err(why);
        }
        Ok(())
    }

    /// # Errors
    /// Only a stopped data trace may replace memory.
    pub fn store_memory(&mut self) -> Result<(), String> {
        if self.processing.math != Math::Off {
            return Err("Turn off trace math before storing data.".into());
        }
        let trace = self.trace.as_ref().ok_or("Sweep before storing memory.")?;
        self.processing.memory = Some(trace.points.clone());
        Ok(())
    }

    /// # Errors
    /// Requires stored data and finite operations at every frequency.
    pub fn arithmetic(&mut self, operation: Math) -> Result<(), String> {
        if operation != Math::Off && self.processing.memory.is_none() {
            return Err("Store a trace first.".into());
        }
        let previous = std::mem::replace(&mut self.processing.math, operation);
        if let Err(why) = self.refresh() {
            self.processing.math = previous;
            return Err(why);
        }
        Ok(())
    }

    pub(super) fn refresh(&mut self) -> Result<(), String> {
        if self.processing.raw.is_empty() {
            return Ok(());
        }
        let mut points = Vec::with_capacity(self.processing.raw.len());
        for (i, p) in self.processing.raw.iter().enumerate() {
            let mut value = self.processing.compensate(p, self.settings.parameter);
            if let Some(reference) = &self.reference {
                value /= reference[i];
            }
            if let Some(memory) = &self.processing.memory {
                let stored = memory.get(i).ok_or("Trace memory grid changed.")?;
                value = self
                    .processing
                    .math
                    .calculate(value, C::new(stored.real, stored.imaginary))?;
            }
            points.push(Point::new(p.frequency_hz, value, p.band, &self.settings)?);
        }
        measure::derive(&mut points, self.settings.aperture as usize);
        let mut trace = Trace {
            points,
            markers: [None; 2],
            calibrated: self.reference.is_some(),
        };
        trace.place(&self.markers, &mut self.settings.markers_hz);
        self.trace = Some(trace);
        Ok(())
    }
}
