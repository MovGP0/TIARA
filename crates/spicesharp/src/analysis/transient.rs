//! Companion models for capacitor charge and inductor flux, following
//! the RLC Time behaviors in `SpiceSharp`.
use super::{BTreeMap, C, Circuit, Drive, Element, Error, Point};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integration {
    BackwardEuler,
    Trapezoidal,
}

/// Linear transient state. Call [`Self::step`] at each desired time and
/// waveform breakpoint. The first interval always uses backward Euler.
pub struct Transient<'c, 'a> {
    circuit: &'c Circuit<'a>,
    method: Integration,
    time: f64,
    // Charge or flux and its derivative (capacitor current or inductor voltage).
    memory: BTreeMap<&'a str, (f64, f64)>,
}

impl<'a> Circuit<'a> {
    /// Start from the DC operating point.
    ///
    /// # Errors
    /// Returns any error from [`Self::op`].
    pub fn transient(&self, method: Integration) -> Result<Transient<'_, 'a>, Error> {
        let initial = self.op()?;
        let mut simulation = Transient {
            circuit: self,
            method,
            time: 0.0,
            memory: BTreeMap::new(),
        };
        simulation.remember(&initial)?;
        Ok(simulation)
    }

    /// Start without solving DC. Specify capacitor voltages and inductor
    /// currents by component name. Other storage elements start at zero.
    ///
    /// # Errors
    /// Rejects repeated, unknown, non-storage or nonfinite initial conditions.
    pub fn transient_with_ic(
        &self,
        method: Integration,
        values: &[(&str, f64)],
    ) -> Result<Transient<'_, 'a>, Error> {
        let mut memory = BTreeMap::new();
        for &(name, value) in values {
            let device = self
                .devices
                .iter()
                .find(|d| d.name == name)
                .ok_or_else(|| Error::Unknown(name.into()))?;
            let quantity = match device.element {
                Element::Capacitor(c) => c * value,
                Element::Inductor(l) => l * value,
                _ => return Err(Error::InvalidValue(name.into())),
            };
            if !quantity.is_finite() {
                return Err(Error::InvalidValue(name.into()));
            }
            if memory.insert(device.name, (quantity, 0.0)).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
        Ok(Transient {
            circuit: self,
            method,
            time: 0.0,
            memory,
        })
    }
}

impl<'a> Transient<'_, 'a> {
    fn remember(&mut self, point: &Point<'a, f64>) -> Result<(), Error> {
        let mut next = BTreeMap::new();
        for d in &self.circuit.devices {
            let voltage = || {
                point.voltages[self.circuit.labels[d.p]] - point.voltages[self.circuit.labels[d.n]]
            };
            let i = point.currents[d.name];
            let state = match d.element {
                Element::Capacitor(c) => (c * voltage(), i),
                Element::Inductor(l) => (l * i, voltage()),
                _ => continue,
            };
            if !state.0.is_finite() || !state.1.is_finite() {
                return Err(Error::NonFinite);
            }
            next.insert(d.name, state);
        }
        self.memory = next;
        Ok(())
    }

    /// Advance to an absolute time in seconds. Overrides are instantaneous
    /// independent source values. Omitted sources use their DC values.
    ///
    /// # Errors
    /// Rejects nonincreasing or nonfinite times, invalid source overrides
    /// and unsolvable steps. An unsuccessful step leaves history unchanged.
    pub fn step(&mut self, time: f64, overrides: &[(&str, f64)]) -> Result<Point<'a, f64>, Error> {
        let trap = self.time > 0.0 && self.method == Integration::Trapezoidal;
        let slope = if trap { 2.0 } else { 1.0 } / (time - self.time);
        if !time.is_finite() || time <= self.time || !slope.is_finite() {
            return Err(Error::InvalidValue("time".into()));
        }
        let mut sources = BTreeMap::new();
        for &(name, value) in overrides {
            self.circuit.check_source(name)?;
            if !value.is_finite() {
                return Err(Error::InvalidValue(name.into()));
            }
            if sources.insert(name, value.into()).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
        let history = self
            .memory
            .iter()
            .map(|(&name, &(q, derivative))| {
                let previous = if trap { derivative } else { 0.0 };
                (name, C::from(-slope.mul_add(q, previous)))
            })
            .collect();
        let solution = self.circuit.solve(&Drive {
            s: slope.into(),
            ac: false,
            sources,
            history,
        })?;
        let point = Circuit::real(solution);
        self.remember(&point)?;
        self.time = time;
        Ok(point)
    }
}
