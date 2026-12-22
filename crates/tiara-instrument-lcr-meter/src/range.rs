//! Display resolution and automatic model selection for the U1733C.
//!
//! Keysight U1730C data sheet 5990-7778 pp. 4–5 and user's guide
//! U1731-90077 tables 2-1 through 2-4. Values use SI units throughout.

use super::{Frequency, Function, Measurement, Meter, Model, Parameters, Secondary};

const MAX_COUNT: u16 = 19_999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
}

/// Internal count reference used for equivalent-model selection and statistics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Range {
    function: Function,
    index: i16,
}

impl Range {
    /// Auto identification resolves the function before selecting its range.
    pub fn available(function: Function, frequency: Frequency) -> impl Iterator<Item = Self> {
        use Frequency::{Hz100, Hz120, Khz1, Khz10, Khz100};
        let indices = match (function, frequency) {
            (Function::Auto, _) => 0..0,
            (Function::Capacitance, Hz100 | Hz120) => 2..10,
            (Function::Inductance, Hz100 | Hz120) => 2..9,
            (Function::Capacitance | Function::Inductance, Khz1) => 1..9,
            (Function::Capacitance | Function::Inductance, Khz100) => 0..7,
            (Function::Dcr, _) | (_, Hz100 | Hz120 | Khz1) => 0..9,
            (_, Khz10) => 0..8,
            (_, Khz100) => 0..6,
        };
        indices.map(move |index| Self { function, index })
    }

    const fn base(function: Function) -> i16 {
        match function {
            Function::Capacitance => -15,
            Function::Inductance => -9,
            _ => -4,
        }
    }

    #[must_use]
    pub fn resolution(self) -> f64 {
        let exponent = i32::from(Self::base(self.function) + self.index);
        // Avoid overflowing the reciprocal power for subnormal resolutions.
        if exponent < -308 {
            return (1e-308 * 10_f64.powi(exponent + 308)).max(f64::from_bits(1));
        }
        10_f64.powi(exponent)
    }

    #[cfg(test)]
    pub fn maximum(self) -> f64 {
        self.resolution() * f64::from(MAX_COUNT)
    }

    fn counts(self, value: f64) -> Option<u16> {
        let count = (value / self.resolution()).round();
        if !(0.0..=f64::from(MAX_COUNT)).contains(&count) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(count as u16)
    }

    fn auto_model(self, frequency: Frequency, direction: Direction) -> Model {
        // The middle three decades depend on the direction of autoranging.
        // On the C scale the low-impedance end is at the highest decade.
        let shift = match frequency {
            Frequency::Hz100 | Frequency::Hz120 => 0,
            Frequency::Khz1 => 1,
            Frequency::Khz10 => 2,
            Frequency::Khz100 => 3,
        };
        let (decade, first, capacitive) = match self.function {
            Function::Capacitance => (self.index + shift, 4, true),
            Function::Inductance => (self.index + shift, 4, false),
            _ => (self.index, 2, false),
        };
        let upper = if decade < first {
            false
        } else if decade >= first + 3 {
            true
        } else {
            direction == Direction::Down
        };
        if upper == capacitive {
            Model::Series
        } else {
            Model::Parallel
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Value {
    Number(f64),
    Open,
    Short,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    pub function: Function,
    pub model: Model,
    /// Automatic readings outside the available count scales have no fixed range.
    #[serde(skip)]
    pub(super) range: Option<Range>,
    /// Corrected AC impedance of this exact sample. Never synthesized from rounded digits.
    pub impedance: Option<tiara_simulation::ac_solver::ComplexQuantity>,
    pub primary: Value,
    pub secondary: Option<(Secondary, Value)>,
}

impl Display {
    /// Only a count-based operation needs a reference. Keep an existing one
    /// or derive four significant digits from the SI value, once per lock.
    pub(super) fn with_reference(mut self) -> Self {
        let (None, Value::Number(number)) = (self.range, self.primary) else {
            return self;
        };
        if number.is_finite() && number > 0.0 {
            // Positive finite binary64 values span decimal decades -324..308.
            #[allow(clippy::cast_possible_truncation)]
            let exponent = number.log10().floor() as i16 - 3;
            self.range = Some(Range {
                function: self.function,
                index: exponent - Range::base(self.function),
            });
        }
        self
    }

    #[must_use]
    pub fn counts(self) -> Option<u16> {
        let Value::Number(number) = self.primary else {
            return None;
        };
        self.range?.counts(number)
    }
}

fn identify(angle: f64, threshold: u8) -> (Function, Secondary) {
    // atan2 can round an exact threshold a few ulps toward zero.
    let boundary = f64::from(threshold) * (4.0_f64.mul_add(-f64::EPSILON, 1.0));
    if angle >= boundary {
        (Function::Inductance, Secondary::Quality)
    } else if angle <= -boundary {
        (Function::Capacitance, Secondary::Dissipation)
    } else {
        (Function::Resistance, Secondary::Phase)
    }
}

pub fn validate_threshold(degrees: u8) -> Result<(), &'static str> {
    if !(5..=45).contains(&degrees) {
        return Err("Phase threshold must be 5 to 45 degrees");
    }
    Ok(())
}

impl Meter {
    #[must_use]
    pub const fn threshold(&self) -> u8 {
        self.threshold
    }

    /// # Errors
    /// The automatic identification threshold is 5 to 45 degrees inclusive.
    pub fn set_threshold(&mut self, degrees: u8) -> Result<(), &'static str> {
        validate_threshold(degrees)?;
        self.threshold = degrees;
        Ok(())
    }

    fn model_for(&self, range: Range) -> Model {
        match self.settings.function {
            Function::Auto => range.auto_model(self.settings.frequency, self.direction),
            Function::Esr | Function::Dcr => Model::Series,
            _ => self.settings.model,
        }
    }

    fn scale(&self, function: Function, params: Option<Parameters>, dc: Option<f64>) -> Display {
        let mut display = Display {
            function,
            model: self.settings.model,
            range: None,
            impedance: params.and_then(|p| {
                Some(tiara_simulation::ac_solver::ComplexQuantity {
                    real: p.series.ohms?,
                    imaginary: p.reactance_ohms,
                    magnitude: p.magnitude_ohms,
                    phase: p.phase_degrees,
                })
            }),
            primary: Value::Unavailable,
            secondary: None,
        };
        // Count scales determine the equivalent model and the reference for
        // sorting, recording and calibration. They never clip a virtual reading.
        // A locked reference can lie outside the nominal range table.
        for range in self
            .fixed
            .into_iter()
            .chain(Range::available(function, self.settings.frequency))
        {
            display.model = self.model_for(range);
            let Some(number) = params.map_or(dc, |p| p.primary(function, display.model)) else {
                display.primary = Value::Unavailable;
                break;
            };
            display.primary = Value::Number(number);
            if self.fixed.is_some() {
                display.range = self.fixed;
                break;
            }
            if function == Function::Esr
                && params.is_some_and(|p| range.counts(p.magnitude_ohms).is_none())
            {
                continue;
            }
            if let Some(counts) = range.counts(number) {
                if counts > 0 || number == 0.0 {
                    display.range = Some(range);
                }
                break;
            }
        }
        display
    }

    pub(super) fn display_measurement(&mut self, measurement: Measurement) -> Display {
        let mut display = match measurement {
            Measurement::Short | Measurement::Open => Display {
                function: self.settings.function,
                model: self.settings.model,
                range: self.fixed,
                impedance: None,
                primary: if measurement == Measurement::Open {
                    Value::Open
                } else {
                    Value::Short
                },
                secondary: None,
            },
            Measurement::DcOhms(r) => self.scale(Function::Dcr, None, Some(r)),
            Measurement::Ac(params) => {
                let (function, kind) = match self.settings.function {
                    Function::Auto => identify(params.phase_degrees, self.threshold),
                    Function::Resistance | Function::Esr => {
                        (self.settings.function, Secondary::Phase)
                    }
                    _ => (self.settings.function, self.settings.secondary),
                };
                let last = self
                    .last
                    .filter(|previous| previous.function == function)
                    .and_then(|previous| previous.range);
                if last.is_none() {
                    self.direction = Direction::Up;
                }
                let mut selected = self.scale(function, Some(params), None);
                if let (Some(before), Some(after)) = (last, selected.range) {
                    if before != after {
                        self.direction = if after.index > before.index {
                            Direction::Up
                        } else {
                            Direction::Down
                        };
                        selected = self.scale(function, Some(params), None);
                    }
                }
                selected.secondary = Some((
                    kind,
                    params
                        .secondary(kind)
                        .map_or(Value::Unavailable, Value::Number),
                ));
                selected
            }
        };
        if !matches!(display.primary, Value::Number(_)) {
            display.secondary = None;
        }
        self.last = Some(display);
        display
    }
}
