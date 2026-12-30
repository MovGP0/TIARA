//! Companion models for capacitor charge and inductor flux, following
//! the RLC Time behaviors in `SpiceSharp`.
use super::{BTreeMap, C, Circuit, Drive, Element, Error, Point, bipolar, jfet, mos1};
use crate::{GEAR_HISTORY, GearStep};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integration {
    BackwardEuler,
    Trapezoidal,
    /// Maximum backward differentiation order, 1 through 6. Startup and
    /// rapid step growth can lower the effective order.
    Gear(u8),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StepMode {
    // Accept only if the step does not cross a dispersive switch event.
    Normal,
    // Inspect the controls without committing storage or line history.
    Probe,
    // Accept the old topology at a localized event.
    LeftLimit,
}

/// One window per device. Keep earlier accepted values in descending
/// time order. `GearStep` selects only the valid prefix after a restart.
#[derive(Clone, Default)]
struct ChargeHistory<'a, const N: usize>(BTreeMap<&'a str, [[f64; GEAR_HISTORY]; N]>);

impl<'a, const N: usize> ChargeHistory<'a, N> {
    fn record(&mut self, name: &'a str, charges: [f64; N]) {
        let buffers = self.0.entry(name).or_insert([[0.; GEAR_HISTORY]; N]);
        for (buffer, charge) in buffers.iter_mut().zip(charges) {
            buffer.rotate_right(1);
            buffer[0] = charge;
        }
    }

    fn offsets(&self, name: &str, step: GearStep, slope: f64, latest: [f64; N]) -> [f64; N] {
        let earlier = self.0.get(name).unwrap_or(&[[0.; GEAR_HISTORY]; N]);
        std::array::from_fn(|i| -slope * step.held(latest[i], &earlier[i]))
    }
}

impl Integration {
    pub(super) fn validate(self) -> Result<(), Error> {
        if let Self::Gear(order) = self
            && !(1..=6).contains(&order)
        {
            return Err(Error::InvalidValue("Gear order (1–6)".into()));
        }
        Ok(())
    }
}

impl ChargeHistory<'_, 5> {
    // Meyer gate charge depends on the path through the accepted biases.
    // Use the latest point as zero and reconstruct only differences within
    // this stencil. This avoids accumulating an absolute charge over a run.
    fn mos1_carry(&self, name: &str, step: GearStep, slope: f64) -> [f64; 5] {
        let Some(changes) = self.0.get(name) else {
            return [0.; 5];
        };
        std::array::from_fn(|i| {
            let mut relative = [0.; GEAR_HISTORY];
            let mut old = 0.;
            for (slot, &delta) in relative.iter_mut().zip(&changes[i]).take(step.order() - 1) {
                old -= delta;
                *slot = old;
            }
            slope * step.held(0., &relative)
        })
    }
}

#[derive(Clone, Default)]
struct GearMemory<'a> {
    intervals: [f64; GEAR_HISTORY],
    earlier: BTreeMap<&'a str, [f64; GEAR_HISTORY]>,
    jfet: ChargeHistory<'a, 2>,
    bipolar: ChargeHistory<'a, 4>,
    mos1_changes: ChargeHistory<'a, 5>,
}

impl<'a> GearMemory<'a> {
    fn record(&mut self, elapsed: f64, memory: &BTreeMap<&'a str, (f64, f64)>) {
        self.intervals.rotate_right(1);
        self.intervals[0] = elapsed;
        for (&name, &(value, _)) in memory {
            let buffer = self.earlier.entry(name).or_default();
            buffer.rotate_right(1);
            buffer[0] = value;
        }
    }

    fn held(&self, step: Option<GearStep>, name: &str, value: f64) -> f64 {
        // Unspecified initial conditions have zero charge or flux.
        step.map_or(value, |coefficients| {
            coefficients.held(value, self.earlier.get(name).unwrap_or(&[0.; GEAR_HISTORY]))
        })
    }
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

pub use super::bipolar::State as BipolarState;

/// External integration history for the four bipolar charge branches.
#[derive(Clone, Copy, Debug, Default)]
pub struct BipolarStep {
    pub previous: BipolarState,
    /// Polarity-normalized current to subtract from slope times charge
    /// change, zero for Euler or the last derivative for trapezoidal.
    pub carry: [f64; 4],
}

/// Candidate state. Only commit the returned history after accepting the step.
#[derive(Debug)]
pub struct TrialPoint<'a> {
    pub point: Point<'a, f64>,
    pub bipolar: BTreeMap<&'a str, BipolarState>,
}

#[derive(Clone, Default)]
struct Stored<'a> {
    // Charge or flux and its derivative (capacitor current or inductor voltage).
    memory: BTreeMap<&'a str, (f64, f64)>,
    // Inverting Q(V) after rounding can lose the reverse bias of a
    // transit-time-only junction. Even one ulp in Q/C can cause a
    // spurious singular voltage jump at a clamped diffusion port.
    voltages: BTreeMap<&'a str, f64>,
}

/// Transient state. Call [`Self::step`] at each desired time and
/// waveform breakpoint. The first interval always uses backward Euler.
#[derive(Clone)]
pub struct Transient<'c, 'a> {
    pub(crate) circuit: &'c Circuit<'a>,
    method: Integration,
    time: f64,
    restart: bool,
    gear: GearMemory<'a>,
    switches: crate::SwitchStates,
    lines: BTreeMap<&'a str, crate::LineHistory>,
    uninitialized: bool,
    diffusive: Vec<crate::rlgc::diffusion::Line>,
    dispersive: Vec<crate::rlgc::dispersive::Line<'a>>,
    stored: Stored<'a>,
    bipolar: BTreeMap<&'a str, bipolar::State>,
    mos1: BTreeMap<&'a str, mos1::State>,
    jfet: BTreeMap<&'a str, jfet::State>,
}

impl<'a> Circuit<'a> {
    /// Solve a trial step for a caller-managed integration history.
    /// The derivative is slope times charge (or flux) plus the supplied
    /// history offset in amperes (or volts for an inductor). For a shunt GC
    /// line use the capacitive current offset and for a series RL line use
    /// the inductive voltage offset, referenced to port one. Omitted offsets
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

    /// Solve a trial step with externally managed MOSFET history. An omitted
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
        Ok(self
            .transient_trial(
                self.dispersion
                    .as_ref()
                    .and_then(|b| b.elapsed)
                    .unwrap_or_else(|| slope.recip()),
                slope,
                offsets,
                steps,
                &[],
            )?
            .point)
    }

    /// Solve an externally timed step. Elapsed time drives transport delay,
    /// independently of the integration slope. Omitted devices start at zero.
    ///
    /// # Errors
    /// Rejects invalid intervals, invalid or duplicate history and failed solves.
    pub fn transient_trial(
        &self,
        elapsed: f64,
        slope: f64,
        offsets: &[(&str, f64)],
        steps: &[(&str, Mos1Step)],
        bipolars: &[(&str, BipolarStep)],
    ) -> Result<TrialPoint<'a>, Error> {
        self.trial(&self.trial_drive(elapsed, slope, offsets, steps, bipolars)?)
    }

    /// Integrate the accepted switch topology up to a candidate event.
    /// The flag indicates that at least one control has left its hold band
    /// in the direction that changes its state. Bisect from the same
    /// accepted history, commit the left limit at the crossing, then solve
    /// the held-storage circuit at that same time to settle the right limit.
    ///
    /// # Errors
    /// Returns the same errors as [`Self::transient_trial`].
    pub fn transient_left_limit(
        &self,
        elapsed: f64,
        slope: f64,
        offsets: &[(&str, f64)],
        steps: &[(&str, Mos1Step)],
        bipolars: &[(&str, BipolarStep)],
    ) -> Result<(TrialPoint<'a>, bool), Error> {
        let crossed = std::sync::atomic::AtomicBool::new(false);
        let mut drive = self.trial_drive(elapsed, slope, offsets, steps, bipolars)?;
        drive.crossing = Some(&crossed);
        Ok((
            self.trial(&drive)?,
            crossed.load(std::sync::atomic::Ordering::Relaxed),
        ))
    }

    fn trial_drive<'d>(
        &'d self,
        elapsed: f64,
        slope: f64,
        offsets: &[(&'d str, f64)],
        steps: &[(&'d str, Mos1Step)],
        bipolars: &[(&'d str, BipolarStep)],
    ) -> Result<Drive<'d>, Error> {
        self.check_line_dynamics()?;
        if !elapsed.is_finite()
            || elapsed <= 0.
            || self
                .dispersion
                .as_ref()
                .and_then(|b| b.elapsed)
                .is_some_and(|dt| dt.to_bits() != elapsed.to_bits())
        {
            return Err(Error::InvalidValue("elapsed time".into()));
        }
        let mut mos1 = BTreeMap::new();
        for &(name, step) in steps {
            let model = self
                .devices
                .iter()
                .find(|d| d.name == name)
                .and_then(|d| d.element.mos_model())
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
                || !match d.element {
                    Element::Capacitor(_) | Element::Inductor(_) | Element::Diode(_) => true,
                    Element::DistributedLine(_, model) => model.storage_factor().is_some(),
                    _ => false,
                }
            {
                return Err(Error::InvalidValue(name.into()));
            }
            if history.insert(name, C::from(value)).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }

        let mut bipolar = BTreeMap::new();
        for &(name, step) in bipolars {
            let params = self
                .dynamics
                .get(name)
                .ok_or_else(|| Error::Unknown(name.into()))?;
            let mut h = step.previous.history(params.delay(), elapsed, slope, false);
            for (offset, carry) in h.offset.iter_mut().zip(step.carry) {
                *offset -= carry;
                if !offset.is_finite() {
                    return Err(Error::InvalidValue(name.into()));
                }
            }
            if bipolar.insert(name, h).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
        for (&name, params) in &self.dynamics {
            bipolar.entry(name).or_insert_with(|| {
                bipolar::State::default().history(params.delay(), elapsed, slope, false)
            });
        }
        Ok(Drive {
            s: slope.into(),
            bipolar,
            mos1,
            history,
            ..Drive::default()
        })
    }

    /// Capture bias or impose selected bipolar storage voltages at a source jump.
    /// Each mask selects independent constraints in `BipolarState::voltages` order.
    /// A zero-time edge does not advance the caller's saved state.
    ///
    /// # Errors
    /// Rejects unknown devices, duplicate holds or a failed constrained solve.
    pub fn bipolar_bias(
        &self,
        holds: &[(&str, BipolarState, [bool; 4])],
    ) -> Result<TrialPoint<'a>, Error> {
        self.bipolar_constraints(holds, None, &[])
    }

    /// Preserve selected independent charge branches at a caller-managed edge.
    /// The mask follows the order of [`BipolarState::voltages`]. Forward transit
    /// charge can require a change in BE voltage when BC is unconstrained.
    /// Select all BE branches on a shared pair. Capacitors and diodes without
    /// series resistance on that pair start at its previous voltage and participate
    /// in the total charge constraint. Accept each returned storage state
    /// with [`BipolarState::at_edge`] when the entire trial succeeds.
    ///
    /// # Errors
    /// Rejects unknown devices, duplicate holds and failed constrained solves.
    pub fn bipolar_charge_edge(
        &self,
        holds: &[(&str, BipolarState, [bool; 4])],
    ) -> Result<TrialPoint<'a>, Error> {
        self.bipolar_charge_edge_with_storage(holds, &[], &[])
    }

    /// Conserve charge across connected storage branches at a source edge.
    ///
    /// Supply the signed pre-edge voltages of participating capacitors and
    /// zero-resistance diode junctions by name. Voltages directly across a
    /// held BE junction can be omitted. See [`crate::connected_storage`].
    /// The optional right slopes of independent sources are in V/s or A/s.
    /// Omitted sources are constant. Use `None` for an unknown slope to
    /// reject the edge only when the current calculation requires it.
    ///
    /// # Errors
    /// Rejects missing or extraneous storage, duplicate or invalid values,
    /// source impulses and failed constrained solves.
    pub fn bipolar_charge_edge_with_storage(
        &self,
        holds: &[(&str, BipolarState, [bool; 4])],
        storage: &[(&str, f64)],
        slopes: &[(&str, Option<f64>)],
    ) -> Result<TrialPoint<'a>, Error> {
        self.bipolar_constraints(holds, Some(storage), slopes)
    }

    fn bipolar_constraints(
        &self,
        holds: &[(&str, BipolarState, [bool; 4])],
        storage: Option<&[(&str, f64)]>,
        slopes: &[(&str, Option<f64>)],
    ) -> Result<TrialPoint<'a>, Error> {
        let mut drive = Drive::default();
        for &(name, slope) in slopes {
            self.check_source(name)?;
            if slope.is_some_and(|v| !v.is_finite()) {
                return Err(Error::InvalidValue(name.into()));
            }
            if drive.slopes.insert(name, slope).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
        for &(name, state, mask) in holds {
            let params = self
                .dynamics
                .get(name)
                .ok_or_else(|| Error::Unknown(name.into()))?;
            let history = if storage.is_some() {
                state.charge_edge(params, mask)
            } else {
                state.edge(params.delay(), mask)
            };
            if drive.bipolar.insert(name, history).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
        for &name in self.dynamics.keys() {
            drive.bipolar.entry(name).or_default();
        }
        if let Some(values) = storage {
            self.attach_base_storage(&mut drive, values)?;
        }
        self.trial(&drive)
    }

    fn attach_base_storage<'s>(
        &'s self,
        drive: &mut Drive<'s>,
        storage: &[(&str, f64)],
    ) -> Result<(), Error> {
        drive.sharing = self.sharing(|name| drive.bipolar[name].base_charge.is_some());
        let mut supplied = BTreeMap::new();
        for &(name, value) in storage {
            if !value.is_finite() {
                return Err(Error::InvalidValue(name.into()));
            }
            if supplied.insert(name, value).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
        let mut bases = BTreeMap::new();
        for (&name, h) in &drive.bipolar {
            if let Some(v) = h.hold[0] {
                let [_, b, e] = self.bipolar_nodes[name];
                bases.insert((b, e), v);
                bases.insert((e, b), -v);
            }
        }
        for d in &self.devices {
            if !drive.sharing.contains(d.name) || self.bipolar_nodes.contains_key(d.name) {
                continue;
            }
            let held = supplied
                .remove(d.name)
                .or_else(|| bases.get(&(d.p, d.n)).copied())
                .ok_or_else(|| {
                    Error::InvalidValue(format!(
                        "{}: missing storage voltage for BE charge",
                        d.name
                    ))
                })?;
            drive.extra_branches.insert(d.name, 0);
            drive.history.insert(d.name, held.into());
        }
        if let Some((&name, _)) = supplied.first_key_value() {
            return Err(Error::InvalidValue(format!(
                "{name}: unrelated to BE charge"
            )));
        }
        for (i, index) in drive.extra_branches.values_mut().enumerate() {
            *index = self.labels.len() + i;
        }
        Ok(())
    }

    fn trial(&self, drive: &Drive<'_>) -> Result<TrialPoint<'a>, Error> {
        let mut bipolar = BTreeMap::new();
        let point = Self::real(self.solve_with_state(
            drive,
            &mut bipolar,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
        )?);
        Ok(TrialPoint { point, bipolar })
    }

    /// Seed physical intrinsic VBE and VCE for transient startup.
    ///
    /// # Errors
    /// Rejects unknown bindings and invalid initial conditions.
    pub fn bipolar_initial(&self, name: &str, vbe: f64, vce: f64) -> Result<BipolarState, Error> {
        if !vbe.is_finite() || !vce.is_finite() {
            return Err(Error::InvalidValue(name.into()));
        }
        let (&key, params) = self
            .dynamics
            .get_key_value(name)
            .ok_or_else(|| Error::Unknown(name.into()))?;
        let model = self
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
        Ok(bipolar::Stamp::new(ctx, bias)?.state)
    }

    fn check_line_dynamics(&self) -> Result<(), Error> {
        if let Some(line) = self.devices.iter().find(|d| {
            matches!(d.element, Element::DistributedLine(_, model) if model.lumped().is_none() && model.dispersion().is_none() && model.diffusion().is_none())
                && d.element.wave_line().is_none()
        }) {
            return Err(Error::InvalidValue(format!(
                "{} needs distributed line transient history",
                line.name
            )));
        }
        Ok(())
    }

    // A Meyer branch can become active when another terminal moves.
    // Rebuild its voltage constraint and differential current equation
    // using the outgoing capacitances, always from the same left state.
    fn solve_edge<'d>(
        &self,
        mut drive: Drive<'d>,
        initial: &BTreeMap<&'a str, mos1::State>,
        states: &mut BTreeMap<&'a str, BipolarState>,
    ) -> Result<(Point<'a, f64>, BTreeMap<&'a str, mos1::State>), Error>
    where
        'a: 'd,
    {
        let mut last = "";
        for _ in 0..self.iteration_limit {
            let mut storage = BTreeMap::new();
            let point =
                self.solve_with_state(&drive, states, &mut storage, &mut BTreeMap::new())?;
            if let Some((&name, _)) = storage
                .iter()
                .find(|(name, now)| !drive.mos1[**name].same_caps(now))
            {
                last = name;
                drive.mos1 = storage;
                continue;
            }
            for (&name, now) in &storage {
                if !initial[name].continuous(now) {
                    return Err(Error::InvalidValue(format!(
                        "{name}: MOSFET charge discontinuity"
                    )));
                }
            }
            return Ok((Self::real(point), storage));
        }
        Err(Error::NoConvergence(last.into()))
    }

    /// Start from the DC operating point.
    ///
    /// # Errors
    /// Returns errors from the operating point or an invalid integration
    /// method.
    pub fn transient(&self, method: Integration) -> Result<Transient<'_, 'a>, Error> {
        self.transient_bias(method, &[]).map(|(run, _)| run)
    }

    // The exported point at t=0 must be the same solve that seeded storage.
    pub(super) fn transient_bias(
        &self,
        method: Integration,
        drives: &[(&str, f64)],
    ) -> Result<(Transient<'_, 'a>, Point<'a, f64>), Error> {
        self.check_unbound_history()?;
        method.validate()?;
        self.check_line_dynamics()?;
        let mut bipolar = BTreeMap::new();
        let mut mos1 = BTreeMap::new();
        let mut jfet = BTreeMap::new();
        let drive = Drive {
            sources: self.excitations(drives)?,
            bipolar: self
                .dynamics
                .keys()
                .map(|&name| (name, bipolar::History::default()))
                .collect(),
            mos1: self
                .devices
                .iter()
                .filter_map(|d| {
                    let model = d.element.mos_model()?;
                    Some(mos1::State::from_bias(model, [0.; 3]).map(|s| (d.name, s)))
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
            gear: GearMemory::default(),
            switches: initial.switches.clone(),
            lines: self.line_history(Some(&initial), 0.)?,
            uninitialized: false,
            diffusive: self.diffusive_lines(Some(&initial), 0.)?,
            dispersive: self.dispersive_lines(Some(&initial), 0.)?,
            stored: Stored::default(),
            bipolar,
            mos1,
            jfet,
        };
        simulation.stored = simulation.storage(&initial)?;
        Ok((simulation, initial))
    }

    /// Start without solving DC. Specify capacitor and diode junction
    /// voltages and inductor currents by component name. For a series RL
    /// line give the current entering port one, for a shunt GC line give
    /// its differential voltage. Other storage elements start at zero.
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
    /// For a series RL line give current into port one and the inductive
    /// voltage alone. For a shunt GC line give the port voltage and the
    /// capacitive current alone. Finite delay or diffusion needs a cloned history
    /// when restoring at a positive time.
    /// Gear starts at order one after restoring a single point.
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
        self.check_unbound_history()?;
        method.validate()?;
        self.check_line_dynamics()?;
        if !time.is_finite() || time < 0.0 {
            return Err(Error::InvalidValue("time".into()));
        }
        let mut memory = BTreeMap::new();
        let mut voltages = BTreeMap::new();
        let mut currents = BTreeMap::new();
        for (name, value, derivative) in values {
            let device = self
                .devices
                .iter()
                .find(|d| d.name == name)
                .ok_or_else(|| Error::Unknown(name.into()))?;
            let quantity = match device.element {
                Element::Diode(model) => {
                    if model.stores_charge() {
                        voltages.insert(device.name, value);
                    }
                    model.junction(value)?.charge
                }
                Element::Capacitor(c) => {
                    if c > 0. {
                        voltages.insert(device.name, value);
                    }
                    c * value
                }
                Element::DistributedLine(_, model) => {
                    model
                        .storage_factor()
                        .ok_or_else(|| Error::InvalidValue(name.into()))?
                        * value
                }
                Element::Inductor(l) => {
                    currents.insert(device.name, value);
                    l * value
                }
                _ => return Err(Error::InvalidValue(name.into())),
            };
            if !quantity.is_finite() || !derivative.is_finite() {
                return Err(Error::InvalidValue(name.into()));
            }
            if memory.insert(device.name, (quantity, derivative)).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
        self.add_mutual_flux(&mut memory, &currents)?;
        Ok(Transient {
            circuit: self,
            method,
            time,
            restart: time == 0.0,
            gear: GearMemory::default(),
            switches: self.initial_switches.clone(),
            lines: self.line_history(None, time)?,
            uninitialized: true,
            diffusive: self.diffusive_lines(None, time)?,
            dispersive: self.dispersive_lines(None, time)?,
            stored: Stored { memory, voltages },
            bipolar: BTreeMap::new(),
            mos1: BTreeMap::new(),
            jfet: BTreeMap::new(),
        })
    }
}

impl<'a> Circuit<'a> {
    fn add_mutual_flux(
        &self,
        memory: &mut BTreeMap<&'a str, (f64, f64)>,
        currents: &BTreeMap<&str, f64>,
    ) -> Result<(), Error> {
        for pair in &self.mutual {
            for (coil, other) in [(pair.a, pair.b), (pair.b, pair.a)] {
                // A zero-initialized coil may link flux from a nonzero neighbor.
                if let Some(i) = currents.get(other) {
                    let flux = &mut memory.entry(coil).or_default().0;
                    *flux = pair.mutual.mul_add(*i, *flux);
                    if !flux.is_finite() {
                        return Err(Error::NonFinite);
                    }
                }
            }
        }
        Ok(())
    }
}

impl<'a> Transient<'_, 'a> {
    fn storage(&self, point: &Point<'a, f64>) -> Result<Stored<'a>, Error> {
        let mut next = Stored::default();
        for d in &self.circuit.devices {
            let voltage = || {
                point.voltages[self.circuit.labels[d.p]] - point.voltages[self.circuit.labels[d.n]]
            };
            let i = point.currents[d.name];
            let state = match d.element {
                Element::Diode(model) => {
                    let intrinsic = (-model.resistance).mul_add(i, voltage());
                    if model.stores_charge() {
                        next.voltages.insert(d.name, intrinsic);
                    }
                    let junction = model.junction(intrinsic)?;
                    (junction.charge, i - junction.current)
                }
                Element::Capacitor(c) => {
                    let v = voltage();
                    if c > 0. {
                        next.voltages.insert(d.name, v);
                    }
                    (c * v, i)
                }
                Element::Inductor(l) => (l * i, voltage()),
                Element::DistributedLine([c, dst], model) => {
                    let Some(line) = model.lumped() else { continue };
                    let ports = [self.circuit.labels[d.p], self.circuit.labels[d.n], c, dst];
                    let Some((value, derivative)) = line.state(point, d.name, ports)? else {
                        continue;
                    };
                    (line.factor().ok_or(Error::NonFinite)? * value, derivative)
                }
                _ => continue,
            };
            if !state.0.is_finite() || !state.1.is_finite() {
                return Err(Error::NonFinite);
            }
            next.memory.insert(d.name, state);
        }
        self.circuit
            .add_mutual_flux(&mut next.memory, &point.currents)?;
        Ok(next)
    }

    /// Set signed intrinsic gate, drain and bulk voltages relative to source.
    ///
    /// # Errors
    /// Rejects invalid voltages, unknown MOSFETs and a running simulation.
    pub fn set_mos1_ic(&mut self, name: &str, vgs: f64, vds: f64, vbs: f64) -> Result<(), Error> {
        self.set_mos_ic(name, vgs, vds, vbs)
    }

    /// Set intrinsic gate, drain and bulk voltages relative to source for a MOSFET.
    ///
    /// # Errors
    /// Rejects invalid voltages, unknown MOSFETs and a running simulation.
    pub fn set_mos_ic(&mut self, name: &str, vgs: f64, vds: f64, vbs: f64) -> Result<(), Error> {
        if self.time != 0. || ![vgs, vds, vbs].into_iter().all(f64::is_finite) {
            return Err(Error::InvalidValue(name.into()));
        }
        let (key, model) = self
            .circuit
            .devices
            .iter()
            .find(|d| d.name == name)
            .and_then(|d| Some((d.name, d.element.mos_model()?)))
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
        let (&key, _) = self
            .circuit
            .dynamics
            .get_key_value(name)
            .ok_or_else(|| Error::Unknown(name.into()))?;
        self.bipolar
            .insert(key, self.circuit.bipolar_initial(name, vbe, vce)?);
        Ok(())
    }

    /// Absolute time of the last accepted point, in seconds.
    #[must_use]
    pub const fn time(&self) -> f64 {
        self.time
    }

    /// Discard derivative history at a discontinuity. Stored charge, flux and
    /// absolute time are preserved. The next accepted step uses backward Euler.
    pub fn restart(&mut self) {
        self.finish_corner(true);
    }

    // Sample a delayed bend without clearing Gear or forcing Euler on
    // unrelated storage. Jumps restart on the right-limit solve.
    pub(crate) fn finish_corner(&mut self, restart: bool) {
        for line in &mut self.dispersive {
            if restart {
                line.mark();
            } else {
                line.continuous_arrival();
            }
        }
        for line in self.lines.values_mut() {
            line.mark();
        }
        if restart {
            self.restart = true;
            self.gear.intervals = [0.; GEAR_HISTORY];
        }
    }

    /// Advance to an absolute time in seconds. Overrides are instantaneous
    /// independent source values. Omitted sources use their DC values.
    /// For lines, supply each source corner and limit steps to the shortest
    /// propagation delay. Waves interpolate linearly between accepted samples.
    /// For diffusive RC and LG lines call [`Self::launch_lines`] at jumps.
    /// For dispersive lines, use [`Self::line_boundary`] to locate arrivals and
    /// [`Self::launch_lines`] to launch discontinuities (including a nonzero
    /// excitation at zero time after [`Circuit::transient_with_ic`]).
    ///
    /// # Errors
    /// Rejects nonincreasing or nonfinite times, invalid source overrides
    /// and unsolvable steps. For a switch crossing on a dispersive line,
    /// supply the event time explicitly or use [`Self::advance_waveforms`].
    /// An unsuccessful step leaves history unchanged.
    pub fn step(&mut self, time: f64, overrides: &[(&str, f64)]) -> Result<Point<'a, f64>, Error> {
        self.try_step(time, overrides, StepMode::Normal)?
            .ok_or_else(|| {
                Error::InvalidValue(
                    "switch transition needs localization on a dispersive line".into(),
                )
            })
    }

    // None signals a changed control, with no side effects. Only the
    // scheduler can request the old topology at a localized crossing.
    pub(crate) fn try_step(
        &mut self,
        time: f64,
        overrides: &[(&str, f64)],
        mode: StepMode,
    ) -> Result<Option<Point<'a, f64>>, Error> {
        if self.has_dispersion() && self.line_boundary(time)?.0 < time {
            return Err(Error::InvalidValue(
                "step crosses a line delay or corner".into(),
            ));
        }
        let method = if self.restart {
            Integration::BackwardEuler
        } else {
            self.method
        };
        self.advance(time, overrides, method, mode)
    }

    /// Shorten a proposed absolute stop time for line delays and arrivals.
    /// The flag indicates a delayed corner. At a corner, take the left limit
    /// with [`Self::step`], then call [`Self::restart`]. At a jump call
    /// [`Self::settle_lines`] with post-edge source values before continuing.
    ///
    /// # Errors
    /// Rejects invalid targets and unrepresentable intervals.
    pub fn line_boundary(&self, until: f64) -> Result<(f64, bool), Error> {
        let (stop, corner) = self.line_limit(until, false);
        if !until.is_finite() || stop <= self.time {
            return Err(Error::InvalidValue("line time resolution".into()));
        }
        Ok((stop, corner))
    }

    pub(crate) fn waveform_limit(&self, time: f64, corner: bool) -> (f64, bool) {
        if self.has_dispersion() {
            self.line_limit(time, corner)
        } else {
            (time, corner)
        }
    }

    fn line_limit(&self, time: f64, corner: bool) -> (f64, bool) {
        let bounds = self
            .dispersive
            .iter()
            .fold((time, corner), |(until, edge), line| {
                line.limit(self.time, until, edge)
            });
        self.lines.values().fold(bounds, |(until, edge), line| {
            line.limit(self.time, until, edge)
        })
    }

    /// Whether a discontinuity reaches a port at this accepted time.
    #[must_use]
    pub fn line_jump(&self) -> bool {
        self.dispersive.iter().any(|line| line.jump(self.time))
            || self.lines.values().any(|line| line.jump(self.time))
    }

    pub(crate) fn startup_limit(&self, limit: f64) -> f64 {
        if self.diffusive.is_empty()
            || (self.stored.memory.is_empty()
                && !self.circuit.devices.iter().any(|d| match d.element {
                    Element::Capacitor(v) | Element::Inductor(v) => v > 0.,
                    Element::Diode(model) => model.stores_charge(),
                    Element::DistributedLine(_, model) => model.storage_factor().is_some(),
                    _ => false,
                }))
        {
            return limit;
        }
        self.diffusive
            .iter()
            .map(|line| line.startup_limit(self.time, limit))
            .fold(limit, f64::min)
    }
    pub(crate) const fn has_dispersion(&self) -> bool {
        !self.dispersive.is_empty() || !self.diffusive.is_empty()
    }

    pub(crate) fn needs_edge(&self, source_jump: bool) -> bool {
        (self.has_dispersion() && (source_jump || self.line_jump() || self.uninitialized))
            || (source_jump && !self.circuit.active_sharing().is_empty())
    }

    /// Launch a discontinuity without sampling its instantaneous value.
    /// A step in a directly imposed RC voltage (or LG current) produces
    /// an inverse-square-root singularity. Subsequent points are finite.
    ///
    /// # Errors
    /// Rejects inconsistent storage, unresolved clamps and singularities
    /// that can drive controlled sources or switch controls. No line is
    /// advanced on error.
    pub fn launch_lines(&mut self, values: &[(&str, f64)]) -> Result<(), Error> {
        self.settle_edge(values, true, &[]).map(|_| ())
    }

    /// Record the right limit at the current time without advancing time.
    /// Include all active source overrides after the change. Delayed waves
    /// retain both limits. Switches settle from their accepted hysteresis state.
    /// On finite-speed lines, connected capacitors and diode junctions can
    /// exchange charge with bipolar BE storage. Each node conserves charge
    /// and the delayed forward current is frozen. Other storage keeps its
    /// accepted charge or flux.
    /// Each capacitive JFET junction retains its intrinsic voltage. MOSFET
    /// gate and body branches retain charge, including the overlap terms.
    /// Source values are steps with a flat right side. For time-dependent
    /// rails, use [`Self::settle_waveforms`] to include the outgoing slopes.
    ///
    /// # Errors
    /// Rejects invalid overrides, unsupported nonlinear devices and singular
    /// charge or flux constraints. If a diffusive terminal has an
    /// unbounded instantaneous response, use [`Self::launch_lines`].
    /// An error leaves accepted history intact.
    pub fn settle_lines(&mut self, values: &[(&str, f64)]) -> Result<Point<'a, f64>, Error> {
        self.settle_edge(values, false, &[])
    }

    pub(crate) fn settle_edge(
        &mut self,
        values: &[(&str, f64)],
        launch: bool,
        waves: &[(&str, &crate::Waveform)],
    ) -> Result<Point<'a, f64>, Error> {
        let allow_jump = launch
            && self.circuit.devices.iter().all(|d| {
                !matches!(
                    d.element,
                    Element::Vccs(..) | Element::Vcvs(..) | Element::Cccs(..) | Element::Ccvs(..)
                )
            });
        if !self.diffusive.is_empty()
            && self.circuit.devices.iter().any(|d| {
                matches!(
                    d.element,
                    Element::Bipolar(..)
                        | Element::Jfet(..)
                        | Element::Mos1(..)
                        | Element::Mos2(..)
                        | Element::Mos3(..)
                )
            })
        {
            return Err(Error::InvalidValue(
                "bipolar transistor, JFET or MOSFET at a diffusive line edge".into(),
            ));
        }
        let mut extra_branches = self
            .circuit
            .devices
            .iter()
            .filter_map(|d| match d.element {
                Element::Capacitor(c) if c > 0. => Some((d.name, 0)),
                Element::Diode(model) if model.stores_charge() => Some((d.name, 0)),
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();
        for (i, index) in extra_branches.values_mut().enumerate() {
            *index = self.circuit.labels.len() + i;
        }
        let mut initial = self.mos1.clone();
        for device in &self.circuit.devices {
            if let Some(model) = device.element.mos_model()
                && let std::collections::btree_map::Entry::Vacant(slot) = initial.entry(device.name)
            {
                slot.insert(mos1::State::from_bias(model, [0.; 3])?);
            }
        }
        let sharing = self.circuit.active_sharing();
        let drive = Drive {
            hold_storage: true,
            sharing: sharing.clone(),
            bipolar: self.bipolar_edge(),
            mos1: initial.clone(),
            fet_edge: Some(super::rail::Edge {
                mos: &initial,
                jfets: &self.jfet,
                waves,
                time: self.time,
            }),
            switches: Some(&self.switches),
            diffusion: self
                .diffusive
                .iter()
                .map(|line| line.edge(self.time))
                .collect::<Result<_, _>>()?,
            extra_branches,
            history: self
                .stored
                .memory
                .iter()
                .map(|(&name, &(stored, _))| {
                    let held = self.stored.voltages.get(name).copied().unwrap_or(stored);
                    (name, C::from(held))
                })
                .collect(),
            sources: self.source_values(values)?,
            waves: self
                .lines
                .iter()
                .map(|(&name, line)| Ok((name, line.sample(self.time, true, true)?)))
                .collect::<Result<_, Error>>()?,
            dispersion: self
                .dispersive
                .iter()
                .map(|line| line.trial(self.time, true))
                .collect::<Result<_, _>>()?,
            ..Drive::default()
        };
        let mut outgoing = BTreeMap::new();
        let (point, storage) = self.circuit.solve_edge(drive, &initial, &mut outgoing)?;
        if allow_jump {
            for line in &self.diffusive {
                line.check_controls(self.circuit, &point)?;
            }
        }
        self.record_lines(self.time, &point, allow_jump)?;
        self.accept_base_charge(&outgoing, &point, &sharing)?;
        self.mos1 = storage;
        self.switches.clone_from(point.switches());
        self.uninitialized = false;
        self.restart();
        Ok(point)
    }

    fn source_values<'s>(
        &self,
        overrides: &[(&'s str, f64)],
    ) -> Result<BTreeMap<&'s str, C>, Error> {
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
        Ok(sources)
    }

    fn mos1_history(
        &self,
        gear: Option<GearStep>,
        slope: f64,
        trap: bool,
    ) -> BTreeMap<&'a str, mos1::State> {
        self.mos1
            .iter()
            .map(|(&name, &state)| {
                let mut prior = state.history(trap);
                if let Some(step) = gear {
                    prior.derivative = self.gear.mos1_changes.mos1_carry(name, step, slope);
                }
                (name, prior)
            })
            .collect()
    }

    // Connected branches can exchange charge at one instant. Their
    // individual histories must restart at the new distribution.
    fn accept_base_charge(
        &mut self,
        states: &BTreeMap<&'a str, BipolarState>,
        point: &Point<'a, f64>,
        sharing: &std::collections::BTreeSet<&str>,
    ) -> Result<(), Error> {
        if states.is_empty() {
            return Ok(());
        }
        for (&name, &state) in states {
            let old = self.bipolar.entry(name).or_default();
            *old = old.at_edge(state);
        }
        for d in &self.circuit.devices {
            if !sharing.contains(d.name) {
                continue;
            }
            let Some(slot) = self.stored.memory.get_mut(d.name) else {
                continue;
            };
            let v =
                point.voltages[self.circuit.labels[d.p]] - point.voltages[self.circuit.labels[d.n]];
            let i = point.currents[d.name];
            match d.element {
                Element::Capacitor(cap) if cap > 0. => {
                    self.stored.voltages.insert(d.name, v);
                    *slot = (cap * v, i);
                }
                Element::Diode(model) if model.resistance == 0. && model.stores_charge() => {
                    let j = model.junction(v)?;
                    self.stored.voltages.insert(d.name, v);
                    *slot = (j.charge, i - j.current);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn bipolar_edge(&self) -> BTreeMap<&'a str, bipolar::History> {
        self.circuit
            .devices
            .iter()
            .filter_map(|device| {
                let Element::Bipolar(_, model) = device.element else {
                    return None;
                };
                let name = device.name;
                let params = self.circuit.dynamics.get(name)?;
                let state = self.bipolar.get(name).copied().unwrap_or_default();
                let mut mask = params.active();
                // The two fractions of CJC share a single branch without RB.
                if mask[1] && model.base_resistance == 0. {
                    mask[2] = false;
                }
                Some((name, state.charge_edge(params, mask)))
            })
            .collect()
    }

    fn bipolar_history(
        &self,
        gear: Option<GearStep>,
        elapsed: f64,
        slope: f64,
        trap: bool,
    ) -> BTreeMap<&'a str, bipolar::History> {
        self.circuit
            .dynamics
            .iter()
            .map(|(&name, params)| {
                let state = self.bipolar.get(name).copied().unwrap_or_default();
                // The transport delay follows physical time. Only the four
                // displacement currents use the effective Gear interval.
                let mut history = state.history(params.delay(), elapsed, slope, trap);
                if let Some(step) = gear {
                    history.offset =
                        self.gear
                            .bipolar
                            .offsets(name, step, slope, state.storage().0);
                }
                (name, history)
            })
            .collect()
    }

    fn jfet_history(
        &self,
        gear: Option<GearStep>,
        slope: f64,
        trap: bool,
    ) -> BTreeMap<&'a str, [f64; 2]> {
        self.circuit
            .jfet_nodes
            .keys()
            .map(|&name| {
                let state = self.jfet.get(name).copied().unwrap_or_default();
                let offsets = gear.map_or_else(
                    || state.history(slope, trap),
                    |step| self.gear.jfet.offsets(name, step, slope, state.charge),
                );
                (name, offsets)
            })
            .collect()
    }

    fn advance(
        &mut self,
        time: f64,
        overrides: &[(&str, f64)],
        method: Integration,
        mode: StepMode,
    ) -> Result<Option<Point<'a, f64>>, Error> {
        let elapsed = time - self.time;
        let trap = method == Integration::Trapezoidal;
        let gear = match method {
            Integration::Gear(order) => Some(GearStep::new(elapsed, &self.gear.intervals, order)?),
            _ => None,
        };
        let slope = if trap { 2.0 } else { 1.0 } / gear.map_or(elapsed, GearStep::interval);
        if !time.is_finite() || time <= self.time || !slope.is_finite() {
            return Err(Error::InvalidValue("time".into()));
        }
        let sources = self.source_values(overrides)?;
        let history = self
            .stored
            .memory
            .iter()
            .map(|(&name, &(value, derivative))| {
                let previous = if trap { derivative } else { 0.0 };
                let held = self.gear.held(gear, name, value);
                (name, C::from(-slope.mul_add(held, previous)))
            })
            .collect();
        let mut storage = BTreeMap::new();
        let mut gates = BTreeMap::new();
        let mut states = BTreeMap::new();
        let crossed = std::sync::atomic::AtomicBool::new(false);
        let solution = self.circuit.solve_with_state(
            &Drive {
                switches: Some(&self.switches),
                crossing: self.has_dispersion().then_some(&crossed),
                diffusion: self
                    .diffusive
                    .iter()
                    .map(|line| line.trial(time, self.circuit, gear))
                    .collect::<Result<_, _>>()?,
                dispersion: self
                    .dispersive
                    .iter()
                    .map(|line| line.trial(time, false))
                    .collect::<Result<_, _>>()?,
                waves: self
                    .lines
                    .iter()
                    .map(|(&name, line)| {
                        Ok((name, line.sample(time, false, !self.dispersive.is_empty())?))
                    })
                    .collect::<Result<_, Error>>()?,
                s: slope.into(),
                bipolar: self.bipolar_history(gear, elapsed, slope, trap),
                mos1: self.mos1_history(gear, slope, trap),
                jfet: self.jfet_history(gear, slope, trap),
                ac: false,
                sources,
                history,
                ..Drive::default()
            },
            &mut states,
            &mut storage,
            &mut gates,
        )?;
        if crossed.load(std::sync::atomic::Ordering::Relaxed) && mode != StepMode::LeftLimit {
            return Ok(None);
        }
        let point = Circuit::real(solution);
        if mode == StepMode::Probe {
            return Ok(Some(point));
        }
        // Discontinuous topology changes invalidate derivative history.
        // Retry with Euler before committing any charge or flux.
        let changed = self.switches != point.switches;
        if changed && (trap || gear.is_some_and(|s| s.order() > 1)) {
            return self.advance(time, overrides, Integration::BackwardEuler, mode);
        }
        let stored = self.storage(&point)?;
        self.record_lines(time, &point, false)?;
        if changed {
            self.gear.intervals = [0.; GEAR_HISTORY];
        } else if matches!(self.method, Integration::Gear(2..)) {
            self.gear.record(elapsed, &self.stored.memory);
            for (&name, accepted) in &storage {
                self.gear.mos1_changes.record(name, accepted.increment);
            }
            for (&name, old) in &self.bipolar {
                self.gear.bipolar.record(name, old.storage().0);
            }
            for (&name, old) in &self.jfet {
                self.gear.jfet.record(name, old.charge);
            }
        }
        self.stored = stored;
        self.switches.clone_from(point.switches());
        self.bipolar = states;
        self.mos1 = storage;
        self.jfet = gates;
        self.uninitialized = false;
        self.time = time;
        self.restart = changed;
        Ok(Some(point))
    }
    fn record_lines(
        &mut self,
        time: f64,
        point: &Point<'a, f64>,
        allow_jump: bool,
    ) -> Result<(), Error> {
        let launches = self.circuit.launches(point, time)?;
        let diffusive = self
            .diffusive
            .iter()
            .map(|line| line.outgoing(time, point, allow_jump))
            .collect::<Result<Vec<_>, _>>()?;
        let launch_states = self
            .dispersive
            .iter()
            .map(|line| line.outgoing(time, point))
            .collect::<Result<Vec<_>, _>>()?;
        for (name, waves) in launches {
            self.lines
                .get_mut(name)
                .ok_or_else(|| Error::Unknown(name.into()))?
                .record(time, waves, false)?;
        }
        for (line, sample) in self.diffusive.iter_mut().zip(diffusive) {
            line.accept(&sample);
        }
        for (line, sample) in self.dispersive.iter_mut().zip(launch_states) {
            line.accept(sample);
        }
        Ok(())
    }
}
