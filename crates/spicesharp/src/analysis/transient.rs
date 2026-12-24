//! Companion models for capacitor charge and inductor flux, following
//! the RLC Time behaviors in `SpiceSharp`.
use super::{BTreeMap, C, Circuit, Drive, Element, Error, Point, bipolar, jfet, mos1};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integration {
    BackwardEuler,
    Trapezoidal,
}

/// One accepted intrinsic bias and its integration history. The caller
/// supplies physical signs for both NMOS and PMOS.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mos1Step {
    /// Intrinsic VGS, VDS, VBS in volts.
    pub voltage: [f64; 3],
    /// In GS, GD, GB, BS, BD order, current to subtract from slope times
    /// charge change. Zero for Euler, previous current for trapezoidal.
    pub carry: [f64; 5],
}

/// Transient state. Call [`Self::step`] at each desired time and
/// waveform breakpoint. The first interval always uses backward Euler.
#[derive(Clone)]
pub struct Transient<'c, 'a> {
    circuit: &'c Circuit<'a>,
    method: Integration,
    time: f64,
    restart: bool,
    // Charge or flux and its derivative (capacitor current or inductor voltage).
    memory: BTreeMap<&'a str, (f64, f64)>,
    bipolar: BTreeMap<&'a str, bipolar::State>,
    mos1: BTreeMap<&'a str, mos1::State>,
    jfet: BTreeMap<&'a str, jfet::State>,
}

impl<'a> Circuit<'a> {
    /// Solve a trial step for a caller-managed integration history.
    /// The derivative is slope times charge (or flux) plus the supplied
    /// history offset in amperes (or volts for an inductor). Omitted offsets
    /// are zero. The caller advances its history only after accepting the point.
    /// Dynamic BJTs and JFETs start with zero storage history here. Use
    /// [`Self::transient`] for successive steps with coupled junction history.
    ///
    /// # Errors
    /// Rejects invalid slopes and offsets, non-storage names and failed solves.
    pub fn transient_point(
        &self,
        slope: f64,
        offsets: &[(&str, f64)],
    ) -> Result<Point<'a, f64>, Error> {
        self.transient_point_with_mos1(slope, offsets, &[])
    }

    /// Solve a trial step with externally managed MOS1 history. An omitted
    /// device starts with zero bias. The history is immutable on failure.
    ///
    /// # Errors
    /// Rejects unknown or duplicate history, invalid values and failed solves.
    pub fn transient_point_with_mos1(
        &self,
        slope: f64,
        offsets: &[(&str, f64)],
        steps: &[(&str, Mos1Step)],
    ) -> Result<Point<'a, f64>, Error> {
        let mut mos1 = BTreeMap::new();
        for &(name, step) in steps {
            let model = self
                .devices
                .iter()
                .find_map(|d| match &d.element {
                    Element::Mos1(_, _, m) if d.name == name => Some(m),
                    _ => None,
                })
                .ok_or_else(|| Error::Unknown(name.into()))?;
            let state = mos1::State::with_carry(model, step.voltage, step.carry)?;
            if mos1.insert(name, state).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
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
            bipolar: self
                .dynamics
                .iter()
                .map(|(&name, p)| {
                    (
                        name,
                        bipolar::State::default().history(p.delay(), slope.recip(), slope, false),
                    )
                })
                .collect(),
            mos1,
            jfet: BTreeMap::new(),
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
        let mut bipolar = BTreeMap::new();
        let mut mos1 = BTreeMap::new();
        let mut jfet = BTreeMap::new();
        let drive = Drive {
            bipolar: self
                .dynamics
                .keys()
                .map(|&name| (name, bipolar::History::default()))
                .collect(),
            mos1: self
                .devices
                .iter()
                .filter_map(|d| match &d.element {
                    Element::Mos1(_, _, model) => {
                        Some(mos1::State::from_bias(model, [0.; 3]).map(|s| (d.name, s)))
                    }
                    _ => None,
                })
                .collect::<Result<_, _>>()?,
            jfet: self
                .jfet_nodes
                .keys()
                .map(|&name| (name, [0.; 2]))
                .collect(),
            ..Drive::default()
        };
        let initial =
            Self::real(self.solve_with_state(&drive, &mut bipolar, &mut mos1, &mut jfet)?);
        let mut simulation = Transient {
            circuit: self,
            method,
            time: 0.0,
            restart: true,
            memory: BTreeMap::new(),
            bipolar,
            mos1,
            jfet,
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
    /// Unspecified storage, including BJT history, starts at zero. Clone
    /// the transient to retain coupled BJT history across a checkpoint.
    /// At time zero the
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
            bipolar: BTreeMap::new(),
            mos1: BTreeMap::new(),
            jfet: BTreeMap::new(),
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

    /// Set signed intrinsic gate, drain and bulk voltages relative to source.
    ///
    /// # Errors
    /// Rejects invalid voltages, unknown MOS1 devices and a running simulation.
    pub fn set_mos1_ic(&mut self, name: &str, vgs: f64, vds: f64, vbs: f64) -> Result<(), Error> {
        if self.time != 0. || ![vgs, vds, vbs].into_iter().all(f64::is_finite) {
            return Err(Error::InvalidValue(name.into()));
        }
        let (key, model) = self
            .circuit
            .devices
            .iter()
            .find_map(|d| match &d.element {
                Element::Mos1(_, _, m) if d.name == name => Some((d.name, m)),
                _ => None,
            })
            .ok_or_else(|| Error::Unknown(name.into()))?;
        self.mos1
            .insert(key, mos1::State::from_bias(model, [vgs, vds, vbs])?);
        Ok(())
    }

    /// Set physical intrinsic gate-source and drain-source voltages in volts.
    /// The gate-drain junction starts at VGS minus VDS.
    ///
    /// # Errors
    /// Rejects invalid voltages, unknown JFETs and a running simulation.
    pub fn set_jfet_ic(&mut self, name: &str, vgs: f64, vds: f64) -> Result<(), Error> {
        let vgd = vgs - vds;
        if self.time != 0. || ![vgs, vds, vgd].into_iter().all(f64::is_finite) {
            return Err(Error::InvalidValue(name.into()));
        }
        let (key, model) = self
            .circuit
            .devices
            .iter()
            .find_map(|d| match &d.element {
                Element::Jfet(_, m) if d.name == name => Some((d.name, m)),
                _ => None,
            })
            .ok_or_else(|| Error::Unknown(name.into()))?;
        self.jfet
            .insert(key, jfet::State::from_bias(model, vgs, vgd)?);
        Ok(())
    }

    /// Set intrinsic BE and CE voltages before the first step, in volts.
    /// The external base starts at the intrinsic base potential and the
    /// substrate junction starts at zero volts. For an
    /// exact in-memory checkpoint, clone the accepted transient instead.
    ///
    /// # Errors
    /// Rejects unknown dynamic devices, invalid voltages or a running simulation.
    pub fn set_bipolar_ic(&mut self, name: &str, vbe: f64, vce: f64) -> Result<(), Error> {
        if self.time != 0. || !vbe.is_finite() || !vce.is_finite() {
            return Err(Error::InvalidValue(name.into()));
        }
        let (&key, params) = self
            .circuit
            .dynamics
            .get_key_value(name)
            .ok_or_else(|| Error::Unknown(name.into()))?;
        let model = self
            .circuit
            .devices
            .iter()
            .find_map(|d| match &d.element {
                Element::Bipolar(_, m) if d.name == key => Some(m),
                _ => None,
            })
            .ok_or_else(|| Error::Unknown(name.into()))?;
        let ctx = bipolar::Context {
            model,
            dynamics: Some(params),
            s: C::ZERO,
            ac: false,
            history: bipolar::History::default(),
        };
        let bias = [vbe, vbe - vce, vbe - vce, 0.].map(|v| model.sign() * v);
        self.bipolar
            .insert(key, bipolar::Stamp::new(ctx, bias)?.state);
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
        let bipolar = self
            .circuit
            .dynamics
            .iter()
            .map(|(&name, params)| {
                let state = self.bipolar.get(name).copied().unwrap_or_default();
                (
                    name,
                    state.history(params.delay(), time - self.time, slope, trap),
                )
            })
            .collect();
        let jfet = self
            .circuit
            .jfet_nodes
            .keys()
            .map(|&name| {
                let state = self.jfet.get(name).copied().unwrap_or_default();
                (name, state.history(slope, trap))
            })
            .collect();
        let mut storage = BTreeMap::new();
        let mut gates = BTreeMap::new();
        let mut states = BTreeMap::new();
        let solution = self.circuit.solve_with_state(
            &Drive {
                s: slope.into(),
                bipolar,
                mos1: self
                    .mos1
                    .iter()
                    .map(|(&name, &state)| (name, state.history(trap)))
                    .collect(),
                jfet,
                ac: false,
                sources,
                history,
            },
            &mut states,
            &mut storage,
            &mut gates,
        )?;
        let point = Circuit::real(solution);
        self.remember(&point)?;
        self.bipolar = states;
        self.mos1 = storage;
        self.jfet = gates;
        self.time = time;
        self.restart = false;
        Ok(point)
    }
}
