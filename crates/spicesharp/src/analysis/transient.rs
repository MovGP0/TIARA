//! Companion models for capacitor charge and inductor flux, following
//! the RLC Time behaviors in `SpiceSharp`.
use super::{BTreeMap, C, Circuit, Drive, Element, Error, Point};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integration {
    BackwardEuler,
    Trapezoidal,
}

/// Transient state. Call [`Self::step`] at each desired time and
/// waveform breakpoint. The first interval always uses backward Euler.
pub struct Transient<'c, 'a> {
    circuit: &'c Circuit<'a>,
    method: Integration,
    time: f64,
    restart: bool,
    // Charge or flux and its derivative (capacitor current or inductor voltage).
    memory: BTreeMap<&'a str, (f64, f64)>,
}

impl<'a> Circuit<'a> {
    /// Solve a trial step for a caller-managed integration history.
    /// The derivative is slope times charge (or flux) plus the supplied
    /// history offset in amperes (or volts for an inductor). Omitted offsets
    /// are zero. The caller advances its history only after accepting the point.
    ///
    /// # Errors
    /// Rejects invalid slopes and offsets, non-storage names and failed solves.
    pub fn transient_point(
        &self,
        slope: f64,
        offsets: &[(&str, f64)],
    ) -> Result<Point<'a, f64>, Error> {
        if !slope.is_finite() || slope <= 0. {
            return Err(Error::InvalidValue("derivative slope".into()));
        }
        let mut history = BTreeMap::new();
        for &(name, value) in offsets {
            let d = self
                .devices
                .iter()
                .find(|d| d.name == name)
                .ok_or_else(|| Error::Unknown(name.into()))?;
            if !value.is_finite()
                || !matches!(
                    d.element,
                    Element::Capacitor(_) | Element::Inductor(_) | Element::Diode(_)
                )
            {
                return Err(Error::InvalidValue(name.into()));
            }
            if history.insert(name, C::from(value)).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
        self.solve(&Drive {
            s: slope.into(),
            ac: false,
            sources: BTreeMap::new(),
            history,
        })
        .map(Self::real)
    }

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
            restart: true,
            memory: BTreeMap::new(),
        };
        simulation.remember(&initial)?;
        Ok(simulation)
    }

    /// Start without solving DC. Specify capacitor and diode junction
    /// voltages and inductor currents by component name. Other storage elements start at zero.
    ///
    /// # Errors
    /// Rejects repeated, unknown, non-storage or nonfinite initial conditions.
    pub fn transient_with_ic(
        &self,
        method: Integration,
        values: &[(&str, f64)],
    ) -> Result<Transient<'_, 'a>, Error> {
        self.resume_transient(
            method,
            0.0,
            values.iter().map(|&(name, value)| (name, value, 0.0)),
        )
    }

    /// Restore an accepted point at an absolute time in seconds. Entries are
    /// (name, voltage, current) for capacitors or (name, current, voltage)
    /// for inductors. Diodes use junction voltage and displacement current.
    /// Unspecified storage starts at zero. At time zero the
    /// first step always uses backward Euler. Call [`Transient::restart`] if
    /// the circuit changed since the point was accepted.
    ///
    /// # Errors
    /// Rejects negative or nonfinite times, duplicate or invalid storage
    /// names, and nonfinite history values.
    pub fn resume_transient<'s>(
        &self,
        method: Integration,
        time: f64,
        values: impl IntoIterator<Item = (&'s str, f64, f64)>,
    ) -> Result<Transient<'_, 'a>, Error> {
        if !time.is_finite() || time < 0.0 {
            return Err(Error::InvalidValue("time".into()));
        }
        let mut memory = BTreeMap::new();
        for (name, value, derivative) in values {
            let device = self
                .devices
                .iter()
                .find(|d| d.name == name)
                .ok_or_else(|| Error::Unknown(name.into()))?;
            let quantity = match device.element {
                Element::Diode(model) => model.junction(value)?.charge,
                Element::Capacitor(c) => c * value,
                Element::Inductor(l) => l * value,
                _ => return Err(Error::InvalidValue(name.into())),
            };
            if !quantity.is_finite() || !derivative.is_finite() {
                return Err(Error::InvalidValue(name.into()));
            }
            if memory.insert(device.name, (quantity, derivative)).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
        Ok(Transient {
            circuit: self,
            method,
            time,
            restart: time == 0.0,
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
                Element::Diode(model) => {
                    let junction = model.junction((-model.resistance).mul_add(i, voltage()))?;
                    (junction.charge, i - junction.current)
                }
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

    /// Discard derivative history at a discontinuity. Stored charge, flux and
    /// absolute time are preserved. The next accepted step uses backward Euler.
    pub const fn restart(&mut self) {
        self.restart = true;
    }

    /// Advance to an absolute time in seconds. Overrides are instantaneous
    /// independent source values. Omitted sources use their DC values.
    ///
    /// # Errors
    /// Rejects nonincreasing or nonfinite times, invalid source overrides
    /// and unsolvable steps. An unsuccessful step leaves history unchanged.
    pub fn step(&mut self, time: f64, overrides: &[(&str, f64)]) -> Result<Point<'a, f64>, Error> {
        let trap = !self.restart && self.method == Integration::Trapezoidal;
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
        self.restart = false;
        Ok(point)
    }
}
