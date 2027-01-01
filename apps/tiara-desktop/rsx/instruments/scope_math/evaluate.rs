use super::{
    fft::{self, Filter, Spectrum, Window},
    scope_origin,
};
use serde::Deserialize;

#[derive(Deserialize, Clone, Copy)]
enum Operation {
    Copy,
    #[serde(rename = "A + B")]
    Add,
    #[serde(rename = "A − B")]
    Subtract,
    #[serde(rename = "A × B")]
    Multiply,
    #[serde(rename = "A ÷ B")]
    Divide,
    #[serde(rename = "AND")]
    And,
    #[serde(rename = "OR")]
    Or,
    #[serde(rename = "XOR")]
    Xor,
    #[serde(rename = "NOT")]
    Not,
    Absolute,
    #[serde(rename = "√A")]
    Sqrt,
    #[serde(rename = "ln")]
    Ln,
    #[serde(rename = "log10")]
    Log10,
    #[serde(rename = "exp")]
    Exp,
    #[serde(rename = "10^A")]
    Power,
    #[serde(rename = "AX + B")]
    Linear,
    Integral,
    Derivative,
    #[serde(rename = "FFT")]
    Fft,
    #[serde(untagged)]
    Filter(Filter),
}

impl Operation {
    const fn binary(self) -> bool {
        matches!(
            self,
            Self::Add
                | Self::Subtract
                | Self::Multiply
                | Self::Divide
                | Self::And
                | Self::Or
                | Self::Xor
        )
    }

    fn unit(self, a: &str, b: &str) -> Result<String, String> {
        Ok(match self {
            Self::Add | Self::Subtract if a != b => return Err("Input units must match".into()),
            Self::Multiply if a == b => format!("({a})²"),
            Self::Multiply => format!("{a}·{b}"),
            Self::Divide if a != b => format!("{a}/({b})"),
            Self::Integral => format!("{a}·s"),
            Self::Derivative => format!("{a}/s"),
            Self::Sqrt => format!("√({a})"),
            Self::Ln | Self::Log10 | Self::Exp | Self::Power | Self::Divide => "1".into(),
            Self::And | Self::Or | Self::Xor | Self::Not => "logic".into(),
            _ => a.to_owned(),
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Curve {
    enabled: bool,
    source: usize,
    invert: bool,
    operation: Operation,
    other: usize,
    a: f64,
    b: f64,
    low: f64,
    high: f64,
    integral_offset: f64,
    smoothing: f64,
    threshold_a: f64,
    threshold_b: f64,
    window: Window,
    start: f64,
    stop: f64,
}

impl Curve {
    fn calculate(&self, values: &[f64], second: &[f64], dt: f64) -> Result<Vec<f64>, String> {
        if let Operation::Filter(kind) = self.operation {
            return fft::filtered(values, dt, kind, self.low, self.high);
        }
        if matches!(self.operation, Operation::Derivative)
            && (self.smoothing.fract() != 0.
                || self.smoothing < 1.
                || self.smoothing >= values.len() as f64)
        {
            return Err("Choose a positive sample radius shorter than the record".into());
        }
        let mut integral = self.integral_offset;
        Ok(values
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let w = second.get(i).copied().unwrap_or_default();
                if !v.is_finite() || !w.is_finite() {
                    return f64::NAN;
                }
                let a = v > self.threshold_a;
                let b = w > self.threshold_b;
                match self.operation {
                    Operation::Add => v + w,
                    Operation::Subtract => v - w,
                    Operation::Multiply => v * w,
                    Operation::Divide => {
                        if w == 0. {
                            0.
                        } else {
                            v / w
                        }
                    }
                    Operation::And => f64::from(a && b),
                    Operation::Or => f64::from(a || b),
                    Operation::Xor => f64::from(a != b),
                    Operation::Not => f64::from(!a),
                    Operation::Absolute => v.abs(),
                    Operation::Sqrt => v.sqrt(),
                    Operation::Ln => v.ln(),
                    Operation::Log10 => v.log10(),
                    Operation::Exp => v.exp(),
                    Operation::Power => 10_f64.powf(v),
                    Operation::Linear => self.a * v + self.b,
                    Operation::Integral => {
                        if i == 0 || !values[i - 1].is_finite() {
                            integral = self.integral_offset;
                        } else {
                            integral += (v / 2. + values[i - 1] / 2.) * dt;
                        }
                        integral
                    }
                    Operation::Derivative => {
                        #[allow(
                            clippy::cast_sign_loss,
                            clippy::cast_possible_truncation,
                            reason = "validated integer sample radius below record length"
                        )]
                        let radius = self.smoothing as usize;
                        let left = i.saturating_sub(radius);
                        let right = (i + radius).min(values.len() - 1);
                        (values[right] - values[left]) / ((right - left) as f64 * dt)
                    }
                    _ => v,
                }
            })
            .collect())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Grid {
    start_seconds: f64,
    trigger_seconds: Option<f64>,
    step_seconds: f64,
    roll: bool,
}

impl Grid {
    fn origin(&self, length: usize) -> f64 {
        scope_origin(
            self.trigger_seconds,
            self.start_seconds,
            self.step_seconds,
            length,
        )
    }
}

#[derive(Deserialize)]
struct Reference {
    unit: String,
    zero: f64,
    shift: f64,
    step: f64,
}

#[derive(Deserialize)]
pub(super) struct ScopeQuery {
    capture: Option<Grid>,
    stored: Option<Grid>,
    units: Vec<Option<String>>,
    references: Vec<Option<Reference>>,
    curves: Vec<Curve>,
}

#[derive(Default)]
pub(super) struct TraceResponse {
    pub values: Option<Vec<f64>>,
    pub unit: String,
    pub error: Option<String>,
    pub spectrum: Option<Spectrum>,
}

struct Inputs<'a> {
    query: &'a ScopeQuery,
    channels: &'a [Option<Vec<f64>>],
    references: &'a [Option<Vec<f64>>],
    length: usize,
    record: &'a Grid,
}

impl Inputs<'_> {
    #[allow(
        clippy::float_cmp,
        reason = "sample intervals must be identical to combine traces without resampling"
    )]
    fn read<'a>(
        &'a self,
        source: usize,
        earlier: &'a [TraceResponse],
    ) -> Result<(&'a [f64], &'a str), String> {
        let grid = self.record;
        let zero = grid.origin(self.length);
        let tolerance = grid.step_seconds * 1e-5;
        let unavailable = || match source {
            0..=3 => format!("CH{} unavailable", source + 1),
            4..=7 => format!("Stored CH{} unavailable", source - 3),
            _ => format!("Math{} unavailable", source - 7),
        };
        if source >= 12 {
            let index = source - 12;
            let info = self
                .query
                .references
                .get(index)
                .and_then(Option::as_ref)
                .ok_or("Reference unavailable")?;
            let values = self
                .references
                .get(index)
                .and_then(Option::as_deref)
                .ok_or("Reference unavailable")?;
            if values.len() != self.length
                || info.step != grid.step_seconds
                || (info.zero - info.shift - zero).abs() > tolerance
            {
                return Err("Reference grid differs from the capture".into());
            }
            return Ok((values, &info.unit));
        }
        if source >= 8 {
            let trace = earlier
                .get(source - 8)
                .ok_or("Only earlier math traces can be used")?;
            return Ok((
                trace.values.as_deref().ok_or_else(unavailable)?,
                &trace.unit,
            ));
        }
        let input = if source < 4 {
            grid
        } else {
            self.query.stored.as_ref().ok_or_else(unavailable)?
        };
        let values = self
            .channels
            .get(source)
            .and_then(Option::as_deref)
            .ok_or_else(unavailable)?;
        if input.roll
            || values.len() != self.length
            || input.step_seconds != grid.step_seconds
            || (input.origin(self.length) - zero).abs() > tolerance
        {
            return Err("Source grids differ in spacing, length or trigger position".into());
        }
        Ok((
            values,
            self.query
                .units
                .get(source % 4)
                .and_then(Option::as_deref)
                .unwrap_or("V"),
        ))
    }

    fn evaluate(&self, curve: &Curve, earlier: &[TraceResponse]) -> Result<TraceResponse, String> {
        if self.record.roll {
            return Err("Switch off roll for uniformly sampled math".into());
        }
        let (input, a) = self.read(curve.source, earlier)?;
        let (second, b) = if curve.operation.binary() {
            self.read(curve.other, earlier)?
        } else {
            (&[][..], "")
        };
        let unit = curve.operation.unit(a, b)?;
        let dt = self.record.step_seconds;
        let mut values = curve.calculate(input, second, dt)?;
        let mut gap = false;
        for v in &mut values {
            if !v.is_finite() {
                *v = f64::NAN;
                gap = true;
            } else if curve.invert {
                *v = -*v;
            }
        }
        if matches!(curve.operation, Operation::Fft) {
            let spectrum = fft::spectrum(&values, dt, curve.window)?;
            let limit = (spectrum.amplitudes.len() - 1) as f64 * spectrum.spacing;
            let stop = if curve.stop == 0. { limit } else { curve.stop };
            if !(curve.start >= 0. && curve.start < stop && curve.stop <= limit) {
                return Err("Frequency range outside record".into());
            }
            return Ok(TraceResponse {
                unit,
                spectrum: Some(spectrum),
                ..TraceResponse::default()
            });
        }
        Ok(TraceResponse {
            unit,
            values: Some(values),
            error: gap.then(|| "Undefined samples omitted".into()),
            spectrum: None,
        })
    }
}

impl ScopeQuery {
    pub(super) fn evaluate(
        &self,
        channels: &[Option<Vec<f64>>],
        references: &[Option<Vec<f64>>],
    ) -> Vec<TraceResponse> {
        let length = channels.iter().take(4).flatten().next().map_or(0, Vec::len);
        let inputs = self
            .capture
            .as_ref()
            .filter(|_| length != 0)
            .map(|record| Inputs {
                query: self,
                channels,
                references,
                length,
                record,
            });
        let mut traces = Vec::with_capacity(self.curves.len());
        for curve in &self.curves {
            let result = if curve.enabled {
                inputs
                    .as_ref()
                    .ok_or_else(|| "Waiting for a capture".to_owned())
                    .and_then(|i| i.evaluate(curve, &traces))
                    .unwrap_or_else(|error| TraceResponse {
                        error: Some(error),
                        ..TraceResponse::default()
                    })
            } else {
                TraceResponse::default()
            };
            traces.push(result);
        }
        traces
    }
}
