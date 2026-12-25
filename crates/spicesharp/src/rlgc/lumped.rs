//! Exact local limits for a uniform line with no propagation delay.
use super::{C, Error, Rlgc};

/// Exact local equivalent of a line. Reactive values and losses are
/// totals over the full length. Port currents both point into the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LumpedLine {
    Static(Rlgc),
    Series { resistance: f64, inductance: f64 },
    Shunt { conductance: f64, capacitance: f64 },
}

impl Rlgc {
    /// Classify lines whose time-domain equations require no wave history.
    /// A time-independent RG network still uses its full two-port matrix.
    #[must_use]
    pub fn lumped(self) -> Option<LumpedLine> {
        if !self.is_valid() {
            return None;
        }
        if self.inductance == 0. && self.capacitance == 0. {
            Some(LumpedLine::Static(self))
        } else if self.capacitance == 0. && self.conductance == 0. {
            Some(LumpedLine::Series {
                resistance: self.resistance * self.length,
                inductance: self.inductance * self.length,
            })
        } else if self.inductance == 0. && self.resistance == 0. {
            Some(LumpedLine::Shunt {
                conductance: self.conductance * self.length,
                capacitance: self.capacitance * self.length,
            })
        } else {
            None
        }
    }

    pub(crate) fn storage_factor(self) -> Option<f64> {
        self.lumped()?.factor()
    }
}

impl LumpedLine {
    /// Total inductance or capacitance multiplying the state variable.
    #[must_use]
    pub const fn factor(self) -> Option<f64> {
        match self {
            Self::Static(_) => None,
            Self::Series { inductance, .. } => Some(inductance),
            Self::Shunt { capacitance, .. } => Some(capacitance),
        }
    }

    /// Return port one current and inductive voltage, or differential
    /// voltage and displacement current. Static lines have no state.
    ///
    /// # Errors
    /// Rejects missing ports or nonfinite storage.
    pub fn state(
        self,
        point: &crate::Point<'_, f64>,
        name: &str,
        [a, b, c, d]: [&str; 4],
    ) -> Result<Option<(f64, f64)>, Error> {
        let [near, far] = point.line_currents(name)?;
        let voltage = point.voltage(a)? - point.voltage(b)?;
        let state = match self {
            Self::Static(_) => return Ok(None),
            Self::Series { resistance, .. } => {
                let remote = point.voltage(c)? - point.voltage(d)?;
                (near, (-resistance).mul_add(near, voltage - remote))
            }
            Self::Shunt { conductance, .. } => {
                (voltage, (-conductance).mul_add(voltage, near + far))
            }
        };
        if !state.0.is_finite() || !state.1.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(Some(state))
    }

    // At an edge a series winding fixes both inward currents, and a
    // shunt capacitor fixes both port voltages. Neither ties the returns.
    pub(crate) fn held(self, stored: C) -> Result<([[C; 4]; 2], [C; 2]), Error> {
        let (voltage, current, rhs) = match self {
            Self::Static(model) => return Ok((model.rows(0.)?, [C::ZERO; 2])),
            Self::Series { inductance, .. } => {
                let amps = stored / inductance;
                (C::ZERO, C::ONE, [amps, -amps])
            }
            Self::Shunt { capacitance, .. } => (C::ONE, C::ZERO, [stored / capacitance; 2]),
        };
        Ok((
            [
                [voltage, current, C::ZERO, C::ZERO],
                [C::ZERO, C::ZERO, voltage, current],
            ],
            rhs,
        ))
    }

    // Stamp the storage law (rows multiply V1,I1,V2,I2), with both
    // currents into the device. Carry only the reactive part of the drop
    // or current. Static lines use the ordinary zero-frequency matrix.
    pub(crate) fn step(self, slope: f64, history: C) -> Result<([[C; 4]; 2], [C; 2]), Error> {
        let (rows, rhs) = match self {
            Self::Static(model) => return Ok((model.rows(0.)?, [C::ZERO; 2])),
            Self::Series {
                resistance,
                inductance,
            } => {
                let z = inductance.mul_add(slope, resistance);
                ([[0., 1., 0., 1.], [1., -z, -1., 0.]], [C::ZERO, history])
            }
            Self::Shunt {
                conductance,
                capacitance,
            } => {
                let y = capacitance.mul_add(slope, conductance);
                ([[-y, 1., 0., 1.], [1., 0., -1., 0.]], [history, C::ZERO])
            }
        };
        if !rows.iter().flatten().all(|v| v.is_finite()) {
            return Err(Error::NonFinite);
        }
        Ok((rows.map(|row| row.map(C::from)), rhs))
    }
}
