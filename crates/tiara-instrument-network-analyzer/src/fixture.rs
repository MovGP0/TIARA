//! Directional fixture with a matched receiving port. Directivity,
//! source match, reflection tracking, leakage and transmission tracking
//! are independent in each direction. No receiver mismatch is assumed.
use super::{Analyzer, Complex64 as C, Parameter};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Standard {
    Open,
    Short,
    Load,
    Through,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Correction {
    Osl1,
    Osl2,
    Solt,
}

impl Correction {
    pub(super) const fn supports(self, parameter: Parameter) -> bool {
        matches!(
            (self, parameter),
            (Self::Osl1, Parameter::S11)
                | (Self::Osl2, Parameter::S22)
                | (
                    Self::Solt,
                    Parameter::S11 | Parameter::S22 | Parameter::S12 | Parameter::S21
                )
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct Terms {
    direct: C,
    source: C,
    reflection: C,
    leakage: C,
    transmission: C,
}

#[derive(Debug, Clone, Copy)]
pub struct Waves {
    pub reflection: C,
    pub transmission: C,
}

impl Terms {
    fn fixture(port: usize, hz: f64) -> Self {
        let (loss, delay, phase) = if port == 0 {
            (0.94, 1.3e-9, 0.12)
        } else {
            (0.89, 2.1e-9, -0.23)
        };
        let angle = -TAU * hz * delay;
        Self {
            direct: C::from_polar(0.018, phase + angle),
            source: C::from_polar(0.08, 2.0_f64.mul_add(angle, phase)),
            reflection: C::from_polar(loss * loss, 2. * angle),
            leakage: C::from_polar(0.003, phase - angle),
            transmission: C::from_polar(loss, phase + angle),
        }
    }

    fn measure(self, dut: Waves) -> Waves {
        let multiple = 1. - self.source * dut.reflection;
        Waves {
            reflection: self.direct + self.reflection * dut.reflection / multiple,
            transmission: self.leakage + self.transmission * dut.transmission / multiple,
        }
    }

    fn recover(self, raw: Waves) -> Result<Waves, String> {
        let reflected = raw.reflection - self.direct;
        let reflection = divide(reflected, self.reflection + self.source * reflected)?;
        let transmission = divide(
            (raw.transmission - self.leakage) * (1. - self.source * reflection),
            self.transmission,
        )?;
        Ok(Waves {
            reflection,
            transmission,
        })
    }
}

fn divide(n: C, d: C) -> Result<C, String> {
    if d.norm() <= 1e-12 || !(n / d).norm().is_finite() {
        Err("Singular fixture correction. Recollect the standards.".into())
    } else {
        Ok(n / d)
    }
}

#[derive(Debug, Clone, Default)]
struct Kit {
    open: Vec<Waves>,
    short: Vec<Waves>,
    load: Vec<Waves>,
    through: Vec<Waves>,
}

impl Kit {
    fn solve(&self, i: usize, solt: bool) -> Result<Terms, String> {
        let missing = "Collect open, short and load on each selected port.";
        let load = self.load.get(i).ok_or(missing)?;
        let direct = load.reflection;
        let x = self.open.get(i).ok_or(missing)?.reflection - direct;
        let y = self.short.get(i).ok_or(missing)?.reflection - direct;
        // x = R/(1-M), y = -R/(1+M).
        let source = divide(x + y, x - y)?;
        let reflection = x * (1. - source);
        let leakage = load.transmission;
        let transmission = if solt {
            self.through
                .get(i)
                .ok_or("Collect through in both directions.")?
                .transmission
                - leakage
        } else {
            C::ONE
        };
        if source.norm() >= 1.
            || reflection.norm() <= 1e-12
            || transmission.norm() <= 1e-12
            || !reflection.norm().is_finite()
            || !transmission.norm().is_finite()
        {
            return Err("Singular fixture standards.".into());
        }
        Ok(Terms {
            direct,
            source,
            reflection,
            leakage,
            transmission,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Calibration {
    kits: [Kit; 2],
    terms: [Vec<Terms>; 2],
    pub active: Option<Correction>,
}

impl Calibration {
    pub(super) fn read(&self, port: usize, i: usize, hz: f64, dut: Waves) -> Result<Waves, String> {
        let raw = Terms::fixture(port, hz).measure(dut);
        if self.active.is_some() {
            self.terms[port]
                .get(i)
                .ok_or("Fixture correction is not valid for this port and grid.")?
                .recover(raw)
        } else {
            Ok(raw)
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CalibrationStatus {
    pub active: Option<Correction>,
    pub standards: [Vec<Standard>; 2],
}

impl Analyzer {
    #[must_use]
    pub fn calibration(&self) -> CalibrationStatus {
        CalibrationStatus {
            active: self.calibration.active,
            standards: self.calibration.kits.each_ref().map(|kit| {
                [
                    (Standard::Open, &kit.open),
                    (Standard::Short, &kit.short),
                    (Standard::Load, &kit.load),
                    (Standard::Through, &kit.through),
                ]
                .into_iter()
                .filter_map(|(standard, values)| (!values.is_empty()).then_some(standard))
                .collect()
            }),
        }
    }

    /// # Errors
    /// Requires a connected fixture. Synthetic standards temporarily
    /// replace the DUT and never change the circuit.
    pub fn collect(&mut self, port: usize, standard: Standard) -> Result<(), String> {
        if !self.settings.fixture
            || port >= 2
            || self
                .connections
                .iter()
                .any(|c| !matches!(c.port(), super::Port::Terminals([Some(_), Some(_)])))
        {
            return Err("Connect both ports and enable the simulated fixture.".into());
        }
        let kit = &mut self.calibration.kits[port];
        let (slot, reflection, transmission) = match standard {
            Standard::Open => (&mut kit.open, C::ONE, C::ZERO),
            Standard::Short => (&mut kit.short, -C::ONE, C::ZERO),
            Standard::Load => (&mut kit.load, C::ZERO, C::ZERO),
            Standard::Through => (&mut kit.through, C::ZERO, C::ONE),
        };
        *slot = self
            .settings
            .grid()?
            .hz
            .into_iter()
            .map(|f| {
                Terms::fixture(port, f).measure(Waves {
                    reflection,
                    transmission,
                })
            })
            .collect();
        if self.calibration.active.is_some() {
            self.apply(None)?;
        }
        Ok(())
    }

    /// # Errors
    /// Rejects missing or singular standards before installing any correction.
    pub fn apply(&mut self, correction: Option<Correction>) -> Result<(), String> {
        let mut terms = [vec![], vec![]];
        if let Some(method) = correction {
            if !self.settings.fixture || !method.supports(self.settings.parameter) {
                return Err(
                    "OSL 1 requires S11, OSL 2 requires S22. Enable the simulated fixture.".into(),
                );
            }
            let count = self.settings.grid()?.hz.len();
            for (port, values) in terms.iter_mut().enumerate() {
                if method.supports(if port == 0 {
                    Parameter::S11
                } else {
                    Parameter::S22
                }) {
                    *values = (0..count)
                        .map(|i| self.calibration.kits[port].solve(i, method == Correction::Solt))
                        .collect::<Result<_, _>>()?;
                }
            }
        }
        self.calibration.terms = terms;
        self.calibration.active = correction;
        self.clear_response();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indistinguishable_standards_and_zero_through_are_rejected() {
        let mut kit = Kit::default();
        let zero = Waves {
            reflection: C::ZERO,
            transmission: C::ZERO,
        };
        kit.open.push(zero);
        kit.short.push(zero);
        kit.load.push(zero);
        kit.through.push(zero);
        assert!(kit.solve(0, false).is_err());
        kit.open[0].reflection = C::ONE;
        kit.short[0].reflection = -C::ONE;
        assert!(kit.solve(0, true).is_err());
        assert!(kit.solve(0, false).is_ok());
    }
}
