//! Two-terminal behavior binding. A model can be shared across devices and
//! simulations. Each Newton loop owns its own trial voltages and stamps.
use crate::{Circuit, Complex64 as C, Element, Error, NoiseKind, Tolerances, matrix::StampTarget};

/// User-defined two-terminal current law.
///
/// Currents are positive from the
/// positive terminal to the negative terminal. Calls must be repeatable,
/// including after a rejected step or from concurrent sweep workers.
pub trait Behavior: std::fmt::Debug + Send + Sync {
    /// Check model parameters while binding each instance.
    ///
    /// # Errors
    /// Return an error if the model cannot be used with these parameters.
    fn validate(&self) -> Result<(), Error> {
        Ok(())
    }

    /// Return current in amperes and dI/dV in siemens at a terminal voltage.
    /// Used for DC, memoryless transient steps and the default AC response.
    ///
    /// # Errors
    /// Reject voltages outside the model's valid range.
    fn bias(&self, voltage: f64) -> Result<(f64, f64), Error>;

    /// Limit a Newton step before evaluating the next bias. For example, an
    /// exponential model can cap forward steps to avoid overflow. A limited
    /// step always requires another solve.
    fn limit(&self, _previous: f64, proposed: f64) -> f64 {
        proposed
    }

    /// Complex small-signal admittance in siemens at the DC operating point.
    /// Overrides affect AC and noise analyses only.
    ///
    /// # Errors
    /// Reject unsupported frequencies or bias points.
    fn admittance(&self, voltage: f64, _hz: f64) -> Result<C, Error> {
        Ok(C::from(self.bias(voltage)?.1))
    }

    /// Independent parallel current noise as one-sided amplitude in A/√Hz.
    /// Return a zero density for a noiseless device. The default `None`
    /// makes a noise request fail explicitly at the requested frequency.
    ///
    /// # Errors
    /// Reject unsupported frequencies or bias points.
    fn noise_density(&self, _voltage: f64, _hz: f64) -> Result<Option<(NoiseKind, f64)>, Error> {
        Ok(None)
    }
}

/// A borrowed behavior for [`Element::Custom`]. Equality compares identity.
#[derive(Clone, Copy, Debug)]
pub struct CustomDevice<'a>(&'a dyn Behavior);

impl PartialEq for CustomDevice<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl<'a> CustomDevice<'a> {
    #[must_use]
    pub const fn new(model: &'a dyn Behavior) -> Self {
        Self(model)
    }

    pub(crate) fn validate(self, name: &str) -> Result<(), Error> {
        self.0.validate().map_err(|e| invalid(name, e))
    }
}

fn invalid(name: &str, reason: impl std::fmt::Display) -> Error {
    Error::InvalidValue(format!("{name} ({reason})"))
}

pub struct Stamp {
    admittance: C,
    offset: f64,
}

impl Stamp {
    pub(crate) fn load(&self, matrix: &mut dyn StampTarget, p: usize, n: usize) {
        matrix.transconductance(p, n, p, n, self.admittance);
        matrix.source(p, C::from(-self.offset));
        matrix.source(n, C::from(self.offset));
    }

    pub(crate) fn current(&self, terminal: C) -> C {
        self.admittance * terminal + self.offset
    }
}

#[derive(Debug)]
pub struct Bias<'a> {
    pub name: &'a str,
    model: &'a dyn Behavior,
    p: usize,
    n: usize,
    voltage: f64,
}

pub fn devices<'a>(circuit: &Circuit<'a>) -> Vec<Bias<'a>> {
    circuit
        .devices
        .iter()
        .filter_map(|d| {
            let Element::Custom(model) = d.element else {
                return None;
            };
            Some(Bias {
                name: d.name,
                model: model.0,
                p: d.p,
                n: d.n,
                voltage: 0.,
            })
        })
        .collect()
}

impl Bias<'_> {
    fn finite(&self, value: f64) -> Result<f64, Error> {
        if value.is_finite() {
            Ok(value)
        } else {
            Err(invalid(self.name, "nonfinite behavior value"))
        }
    }

    pub(crate) fn initialize(&mut self, dc: &[C]) -> Result<(), Error> {
        self.voltage = self.finite(dc[self.p].re - dc[self.n].re)?;
        Ok(())
    }

    fn bias(&self) -> Result<(f64, f64), Error> {
        let (i, g) = self
            .model
            .bias(self.voltage)
            .map_err(|e| invalid(self.name, e))?;
        Ok((self.finite(i)?, self.finite(g)?))
    }

    pub(crate) fn stamp(&self, hz: Option<f64>) -> Result<Stamp, Error> {
        if let Some(hz) = hz {
            let admittance = self
                .model
                .admittance(self.voltage, hz)
                .map_err(|e| invalid(self.name, e))?;
            if !admittance.is_finite() {
                return Err(invalid(self.name, "nonfinite admittance"));
            }
            return Ok(Stamp {
                admittance,
                offset: 0.,
            });
        }
        let (i, g) = self.bias()?;
        Ok(Stamp {
            admittance: C::from(g),
            offset: self.finite((-g).mul_add(self.voltage, i))?,
        })
    }

    pub(crate) fn update(
        &mut self,
        x: &[C],
        stamp: &Stamp,
        tol: &Tolerances,
    ) -> Result<bool, Error> {
        let previous = self.voltage;
        let proposed = self.finite(x[self.p].re - x[self.n].re)?;
        self.voltage = self.finite(self.model.limit(previous, proposed))?;
        if self.voltage.to_bits() != proposed.to_bits() || !tol.voltage_ok(previous, proposed) {
            return Ok(false);
        }
        let estimated = stamp.admittance.re.mul_add(proposed, stamp.offset);
        Ok(tol.current_ok(self.bias()?.0, estimated))
    }

    pub(crate) fn noise(&self, hz: f64) -> Result<(NoiseKind, f64), Error> {
        let (kind, density) = self
            .model
            .noise_density(self.voltage, hz)
            .map_err(|e| invalid(self.name, e))?
            .ok_or_else(|| Error::UnsupportedNoise(self.name.into(), "custom device"))?;
        if density < 0. || !density.is_finite() {
            return Err(invalid(self.name, "current noise density"));
        }
        Ok((kind, density))
    }
}
