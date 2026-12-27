//! Immutable inputs for one execution. The symbol list never transports waveform samples.
use super::{BTreeMap, Complex64, Result, Token, finite, real};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, serde::Serialize)]
pub struct InterpreterSymbol {
    pub name: String,
    pub origin: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Default)]
pub struct Bindings {
    entries: BTreeMap<String, Entry>,
    samples: usize,
    curves: usize,
}

#[derive(Debug)]
struct Entry {
    symbol: InterpreterSymbol,
    curve: Option<Curve>,
}

#[derive(Debug)]
struct Curve {
    descending: bool,
    samples: Vec<Sample>,
}

#[derive(Debug)]
struct Sample {
    x: f64,
    y: f64,
    gap_before: bool,
}

impl Bindings {
    #[must_use]
    pub fn symbols(&self) -> Vec<InterpreterSymbol> {
        self.entries.values().map(|e| e.symbol.clone()).collect()
    }

    /// Equal scalar values may share a label. A conflicting label is permanently
    /// ambiguous for this snapshot, independent of circuit traversal order.
    pub fn variable(&mut self, name: &str, value: f64, origin: &str) {
        if value.is_finite() {
            self.insert(name, origin, Some(value), None, None);
        } else {
            self.unavailable(name, "Non-finite circuit value.");
        }
    }

    pub fn unavailable(&mut self, name: &str, reason: &str) {
        self.insert(name, "Unavailable", None, None, Some(reason.into()));
    }

    /// Supply raw samples. Missing points break the interpolation interval.
    pub fn curve(
        &mut self,
        name: &str,
        parameter: &str,
        origin: &str,
        points: Vec<Option<[f64; 2]>>,
    ) {
        if self.curves >= 1024 || points.len() > 1_000_000 - self.samples {
            self.unavailable(name, "Interpreter curve snapshot limit exceeded.");
            return;
        }
        self.curves += 1;
        self.samples += points.len();
        match Curve::new(points) {
            Ok(curve) => self.insert(name, origin, None, Some((parameter, curve)), None),
            Err(error) => self.insert(name, origin, None, None, Some(error.into())),
        }
    }

    fn insert(
        &mut self,
        name: &str,
        origin: &str,
        value: Option<f64>,
        curve: Option<(&str, Curve)>,
        error: Option<String>,
    ) {
        if name.len() > 128
            || !super::parser::identifier(name)
            || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return;
        }
        let key = name.to_ascii_lowercase();
        if let Some(entry) = self.entries.get_mut(&key) {
            if value.is_none() || entry.symbol.value != value {
                entry.symbol.error = Some(format!(
                    "Ambiguous circuit or result name '{name}'. Use unique labels."
                ));
                entry.symbol.value = None;
                entry.symbol.parameter = None;
                entry.curve = None;
            }
            return;
        }
        let symbol = InterpreterSymbol {
            name: name.into(),
            origin: origin.into(),
            value,
            parameter: curve.as_ref().map(|(p, _)| (*p).into()),
            error,
        };
        self.entries.insert(
            key,
            Entry {
                symbol,
                curve: curve.map(|(_, c)| c),
            },
        );
    }

    pub(super) fn scalar(&self, key: &str, token: Token<'_>) -> Result<Option<f64>> {
        let Some(entry) = self.entries.get(key) else {
            return Ok(None);
        };
        if let Some(error) = &entry.symbol.error {
            return Err(token.error(error));
        }
        if let Some(param) = &entry.symbol.parameter {
            return Err(token.error(format!("Use {}({param}) to sample this curve.", token.text)));
        }
        Ok(entry.symbol.value)
    }

    pub(super) fn sample(
        &self,
        key: &str,
        token: Token<'_>,
        args: &[Complex64],
    ) -> Result<Option<f64>> {
        let Some(entry) = self.entries.get(key) else {
            return Ok(None);
        };
        let Some(curve) = &entry.curve else {
            if let Some(error) = &entry.symbol.error {
                return Err(token.error(error));
            }
            return Ok(None);
        };
        let [arg] = args else {
            return Err(token.error(format!("{} expects one real argument.", token.text)));
        };
        curve.at(token, real(token, *arg)?).map(Some)
    }
}

impl Curve {
    fn new(points: Vec<Option<[f64; 2]>>) -> std::result::Result<Self, &'static str> {
        let mut samples = Vec::with_capacity(points.len());
        let mut gap_before = false;
        for point in points {
            if let Some([x, y]) = point.filter(|[x, y]| x.is_finite() && y.is_finite()) {
                samples.push(Sample { x, y, gap_before });
                gap_before = false;
            } else {
                gap_before = true;
            }
        }
        let Some((first, last)) = samples.first().zip(samples.last()) else {
            return Err("Curve has no finite samples.");
        };
        let descending = first.x > last.x;
        if !samples.is_sorted_by(|a, b| if descending { a.x >= b.x } else { a.x <= b.x }) {
            return Err("Curve axis changes direction.");
        }
        Ok(Self {
            descending,
            samples,
        })
    }

    // Keep acquisition order at a discontinuity. At an exact match the last
    // sample wins, while the incoming segment ends at the first sample.
    #[allow(
        clippy::float_cmp,
        reason = "Exact sample hits distinguish the sides of a step"
    )]
    fn at(&self, token: Token<'_>, x: f64) -> Result<f64> {
        let next = self
            .samples
            .partition_point(|p| if self.descending { p.x >= x } else { p.x <= x });
        let outside = || token.error(format!("{}({x}) is outside the sampled range.", token.text));
        let (before, after) = self.samples.split_at(next);
        let a = before.last().ok_or_else(outside)?;
        if a.x == x {
            return Ok(a.y);
        }
        let b = after.first().ok_or_else(outside)?;
        if b.gap_before {
            return Err(token.error(format!("{}({x}) lies in a gap in the curve.", token.text)));
        }
        let span = finite(token, b.x - a.x)?;
        let t = (x - a.x) / span;
        finite(token, a.y.mul_add(1.0 - t, b.y * t))
    }
}
