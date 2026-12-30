//! Bind a convolution to a single solve without borrowing the editor circuit.
use super::{Circuit, Element, Error, History, Incident, Model, Point, Rlgc, Sample};
use crate::rlgc::diffusion;
use std::{collections::BTreeMap, sync::Arc};

// Clones of the same accepted state may try independent steps. Once one
// is accepted, points calculated from the old state can no longer commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    revision: Arc<()>,
    target: Option<u64>,
}

#[derive(Debug)]
pub struct Binding<'a> {
    origin: Origin,
    gear_slope: Option<f64>,
    pub(crate) elapsed: Option<f64>,
    pub(crate) edges: Vec<diffusion::Edge>,
    pub(crate) diffusion: BTreeMap<&'a str, diffusion::Incident>,
    pub(crate) inputs: BTreeMap<&'a str, Incident>,
}
impl Binding<'_> {
    pub(crate) fn new(devices: &[crate::Device<'_>]) -> Option<Self> {
        let needed = devices.iter().any(|d| {
            matches!(d.element, Element::DistributedLine(_, model) if model.dispersion().is_some() || model.diffusion().is_some())
        });
        needed.then(|| Self {
            gear_slope: None,
            origin: Origin {
                revision: Arc::default(),
                target: None,
            },
            elapsed: None,
            inputs: BTreeMap::new(),
            diffusion: BTreeMap::new(),
            edges: Vec::new(),
        })
    }

    pub(crate) fn origin(&self, ac: bool, slope: f64) -> Option<Origin> {
        (!ac && (slope == 0. || self.elapsed.is_some())).then(|| self.origin.clone())
    }

    pub(crate) fn validate(&self, ac: bool, slope: f64, internal: bool) -> Result<(), Error> {
        if self
            .gear_slope
            .is_some_and(|s| s.to_bits() != slope.to_bits())
        {
            return Err(invalid("wrong companion slope for diffusion Gear history"));
        }
        if let Some(dt) = self.elapsed
            && (internal || ac || (dt > 0.) != (slope > 0.))
        {
            return Err(invalid("wrong analysis for bound line history"));
        }
        Ok(())
    }
}

fn invalid(reason: &str) -> Error {
    Error::InvalidValue(reason.into())
}

#[derive(Clone, Debug)]
struct Section {
    ports: [[String; 2]; 2],
    parameters: Rlgc,
    model: Model,
    history: History,
}

/// Outgoing constant-impedance waves and the finite measurements at an
/// accepted edge. Singular jumps carry no instantaneous measurement.
#[derive(Debug)]
pub struct LineLaunch<'a> {
    /// Pairs for the caller's separate constant-impedance queues.
    pub waves: Vec<(&'a str, [f64; 2])>,
    /// Finite right limit, absent on a singular launch.
    pub point: Option<Point<'a, f64>>,
    /// Accepted switch memory, including at a launch with no finite reading.
    pub switches: crate::SwitchStates,
}

/// Accepted state of dispersive and diffusive sections. Owns the node
/// labels so a caller can rebuild its companion circuit for every trial.
#[derive(Clone, Debug)]
pub struct DispersiveHistory {
    sections: BTreeMap<String, Section>,
    diffusion: BTreeMap<String, diffusion::Line>,
    revision: Arc<()>,
    time: f64,
    held_step: Option<f64>,
}

impl Rlgc {
    /// Flight time in seconds for a dispersive section with positive L and C.
    /// For constant wave impedance use [`Self::distortionless`].
    #[must_use]
    pub fn dispersive_delay(self) -> Option<f64> {
        if !self.is_valid() {
            return None;
        }
        self.dispersion().map(|model| model.delay)
    }
}

impl Circuit<'_> {
    pub(crate) fn check_unbound_history(&self) -> Result<(), Error> {
        if self
            .dispersion
            .as_ref()
            .is_some_and(|b| b.elapsed.is_some())
        {
            return Err(invalid("already bound dispersive history"));
        }
        Ok(())
    }

    /// Initialize dispersive and diffusive sections. Use the original
    /// storage devices or their held equivalents to classify RC voltage
    /// and LG current constraints. Use constant DC prehistory from this circuit's operating
    /// point, or empty lines with `None`. Returns `None` for other line types.
    ///
    /// # Errors
    /// Rejects a foreign bias, nonfinite waves and already bound circuits.
    pub fn dispersive_history(
        &self,
        bias: Option<&Point<'_, f64>>,
    ) -> Result<Option<DispersiveHistory>, Error> {
        self.check_unbound_history()?;
        let Some(binding) = &self.dispersion else {
            return Ok(None);
        };
        if let Some(point) = bias
            && !point.origin.as_ref().is_some_and(|tag| {
                tag.target.is_none() && Arc::ptr_eq(&tag.revision, &binding.origin.revision)
            })
        {
            return Err(invalid("unrelated line bias"));
        }
        let mut sections = BTreeMap::new();
        for device in &self.devices {
            let Element::DistributedLine(far, parameters) = device.element else {
                continue;
            };
            let Some(model) = parameters.dispersion() else {
                continue;
            };
            let pins = [[self.labels[device.p], self.labels[device.n]], far];
            let base = bias.map_or(Ok([[0.; 2]; 2]), |p| model.values(device.name, pins, p))?;
            sections.insert(
                device.name.to_owned(),
                Section {
                    ports: pins.map(|pair| pair.map(str::to_owned)),
                    parameters,
                    model,
                    history: History::new(model.a, model.b, model.delay, base),
                },
            );
        }
        Ok(Some(DispersiveHistory {
            sections,
            diffusion: self
                .diffusive_lines(bias, 0.)?
                .into_iter()
                .map(|line| (line.name().to_owned(), line))
                .collect(),
            revision: Arc::default(),
            time: 0.,
            held_step: None,
        }))
    }

    /// Bind one absolute time in seconds. A forward trial takes the left
    /// limit in [`Self::transient_trial`]. At the accepted time, use an
    /// operating-point solve on a circuit with storage held for the right
    /// limit. Replace storage with held sources for that solve. For
    /// singular steps use [`DispersiveHistory::launch`] instead of measuring.
    /// Commit only the chosen point with [`DispersiveHistory::accept`].
    ///
    /// # Errors
    /// Rejects stale times, crossed arrivals, changes to line names, models
    /// or pin order, and missing, duplicated or unrepresentable histories.
    pub fn with_dispersive_inputs(
        self,
        history: &DispersiveHistory,
        time: f64,
    ) -> Result<Self, Error> {
        self.bind_history(history, time, None)
    }

    /// Bind a positive-time Gear trial using the same stencil as the
    /// storage companions. Pass `step.interval().recip()` as their slope.
    /// Use only accepted intervals since the most recent launch.
    ///
    /// # Errors
    /// As for [`Self::with_dispersive_inputs`]. Also rejects same-time
    /// launches and inconsistent stencils for coupled diffusion.
    pub fn with_dispersive_gear_inputs(
        self,
        history: &DispersiveHistory,
        time: f64,
        step: crate::GearStep,
    ) -> Result<Self, Error> {
        if time <= history.time {
            return Err(invalid("Gear trial requires a forward step"));
        }
        self.bind_history(history, time, Some(step))
    }

    fn bind_history(
        mut self,
        history: &DispersiveHistory,
        time: f64,
        gear: Option<crate::GearStep>,
    ) -> Result<Self, Error> {
        self.check_unbound_history()?;
        history.validate_time(time)?;
        let same_time = time.to_bits() == history.time.to_bits();
        if history.held_step.is_some() && !same_time {
            return Err(invalid("unsettled switch crossing"));
        }
        let edge = same_time && history.held_step.is_none();
        let (diffusion, edges) = history.diffusion_inputs(&self, time, edge, gear)?;
        let binding = self
            .dispersion
            .as_mut()
            .ok_or_else(|| invalid("missing dispersive sections"))?;
        for device in &self.devices {
            let Element::DistributedLine(far, parameters) = device.element else {
                continue;
            };
            if parameters.dispersion().is_none() {
                continue;
            }
            let sec = history
                .sections
                .get(device.name)
                .ok_or_else(|| Error::Unknown(device.name.into()))?;
            let pins = [[self.labels[device.p], self.labels[device.n]], far];
            if sec.parameters != parameters
                || sec
                    .ports
                    .each_ref()
                    .map(|pair| pair.each_ref().map(String::as_str))
                    != pins
            {
                return Err(Error::InvalidValue(format!(
                    "{} changed dispersive section",
                    device.name
                )));
            }
            binding.inputs.insert(
                device.name,
                sec.model.incident(device.name, &sec.history, time, edge)?,
            );
        }
        if binding.inputs.len() != history.sections.len() {
            return Err(invalid("missing dispersive section"));
        }
        binding.diffusion = diffusion;
        binding.gear_slope = gear.map(|step| step.interval().recip());
        binding.edges = edges;
        binding.origin = Origin {
            revision: Arc::clone(&history.revision),
            target: Some(time.to_bits()),
        };
        binding.elapsed = Some(history.held_step.unwrap_or(time - history.time));
        Ok(self)
    }
}

type DiffusionInputs<'a> = (BTreeMap<&'a str, diffusion::Incident>, Vec<diffusion::Edge>);

impl DispersiveHistory {
    fn diffusion_inputs<'a>(
        &self,
        circuit: &Circuit<'a>,
        time: f64,
        edge: bool,
        gear: Option<crate::GearStep>,
    ) -> Result<DiffusionInputs<'a>, Error> {
        let mut inputs = BTreeMap::new();
        let mut guards = Vec::new();
        for d in &circuit.devices {
            if edge
                && !self.diffusion.is_empty()
                && match d.element {
                    Element::Capacitor(v) | Element::Inductor(v) => v > 0.,
                    Element::Diode(m) => m.stores_charge(),
                    Element::DistributedLine(_, m) => m.storage_factor().is_some(),
                    _ => false,
                }
            {
                return Err(Error::InvalidValue(format!(
                    "{} needs held storage at a diffusion edge",
                    d.name
                )));
            }
            let Element::DistributedLine(far, parameters) = d.element else {
                continue;
            };
            if parameters.diffusion().is_none() {
                continue;
            }
            let line = self
                .diffusion
                .get(d.name)
                .ok_or_else(|| Error::Unknown(d.name.into()))?;
            let pins = [[circuit.labels[d.p], circuit.labels[d.n]], far];
            line.validate(parameters, pins, edge.then_some(circuit))?;
            let (_, incident) = if edge {
                guards.push(line.edge_guard()?);
                line.edge(time)?
            } else {
                line.trial(time, circuit, gear)?
            };
            inputs.insert(d.name, incident);
        }
        if inputs.len() != self.diffusion.len() {
            return Err(invalid("missing diffusive section"));
        }
        Ok((inputs, guards))
    }

    /// Maximum suggested step in seconds after a singular launch when
    /// other storage integrates the line current or voltage. Also apply
    /// [`Self::boundary`] to respect any finite propagation times.
    /// With a known report or source edge, prefer [`Self::startup_boundary`].
    #[must_use]
    pub fn startup_limit(&self, max_step: f64) -> f64 {
        self.diffusion
            .values()
            .map(|line| line.startup_limit(self.time, max_step))
            .fold(max_step, f64::min)
    }

    /// Choose the next absolute time in seconds up to the report or source
    /// edge at `until`. Use a fixed `max_step` in seconds throughout the sweep.
    /// Recompute after each acceptance. Like [`Self::boundary`], the flags
    /// identify a propagation corner and a jump at the returned time.
    ///
    /// During diffusion startup, shorten the final steps progressively to
    /// resolve the instantaneous current or voltage at the endpoint.
    /// The accepted time and line histories are unchanged.
    ///
    /// # Errors
    /// Returns an error for a nonfinite or nonpositive step, a nonfinite
    /// or nonfuture endpoint, or a step below the clock resolution.
    pub fn startup_boundary(&self, until: f64, max_step: f64) -> Result<(f64, bool, bool), Error> {
        if !until.is_finite() || until <= self.time || !max_step.is_finite() || max_step <= 0. {
            return Err(invalid("invalid diffusion startup interval"));
        }
        let endpoint = self.boundary(until);
        let limit = self.startup_limit(max_step);
        let step = if limit < max_step {
            diffusion::report_step(self.time, endpoint.0, limit)
        } else {
            max_step
        };
        let time = self.time + step;
        if time <= self.time || endpoint.0 <= self.time {
            return Err(invalid("diffusion startup time resolution"));
        }
        if time < endpoint.0 {
            Ok((time, false, false))
        } else {
            Ok(endpoint)
        }
    }

    /// Record the right limit without returning an instantaneous reading.
    /// Returns only outgoing wave pairs for any separate constant-impedance
    /// queues. Supply their incoming values with [`Circuit::with_line_inputs`].
    /// Use a circuit with the accepted storage replaced by held sources
    /// and supply all post-edge drives. Repeated launches at one time
    /// replace the right limit and preserve the original left limit.
    ///
    /// # Errors
    /// Rejects inconsistent circuits, unresolved switches, invalid drives
    /// and singular responses coupled to controlled sources, switch
    /// controls or transistors.
    /// Replace charge-storing diodes with their held junction voltage
    /// and series resistance. Static diodes can remain in the circuit.
    /// Failure leaves all histories at their previous revision.
    pub fn launch<'a>(
        &mut self,
        circuit: Circuit<'a>,
        drives: &[(&str, f64)],
    ) -> Result<Vec<(&'a str, [f64; 2])>, Error> {
        Ok(self.launch_with_sample(circuit, drives)?.waves)
    }

    /// Commit the right limit as in [`Self::launch`]. Also return its
    /// measurements if every port has a finite response. No additional
    /// call to [`Self::accept`] is needed.
    ///
    /// # Errors
    /// Returns the same errors as [`Self::launch`], leaving history intact.
    pub fn launch_with_sample<'a>(
        &mut self,
        circuit: Circuit<'a>,
        drives: &[(&str, f64)],
    ) -> Result<LineLaunch<'a>, Error> {
        let mut bound = circuit.with_dispersive_inputs(self, self.time)?;
        let allow_jump = bound.devices.iter().all(|d| {
            !matches!(
                d.element,
                Element::Vccs(..)
                    | Element::Vcvs(..)
                    | Element::Cccs(..)
                    | Element::Ccvs(..)
                    | Element::Bipolar(..)
                    | Element::Mos1(..)
                    | Element::Mos2(..)
                    | Element::Mos3(..)
                    | Element::Jfet(..)
            )
        });
        if allow_jump && let Some(binding) = &mut bound.dispersion {
            binding.edges.clear();
        }
        let point = bound.op_with(drives)?;
        if allow_jump {
            for line in self.diffusion.values() {
                line.check_controls(&bound, &point)?;
            }
        }
        let waves = bound.launches(&point, self.time)?;
        self.record(&point, true, allow_jump)?;
        let singular = self.diffusion.values().any(diffusion::Line::singular);
        Ok(LineLaunch {
            waves,
            switches: point.switches().clone(),
            point: (!singular).then_some(point),
        })
    }

    /// Last accepted absolute time in seconds.
    #[must_use]
    pub const fn time(&self) -> f64 {
        self.time
    }

    /// Cap a proposed stop at the first arrival or flight limit.
    /// The two flags report a corner and a jump at the returned time.
    #[must_use]
    pub fn boundary(&self, until: f64) -> (f64, bool, bool) {
        let (stop, corner) = self
            .sections
            .values()
            .fold((until, false), |(end, edge), s| {
                s.history.limit(self.time, end, edge)
            });
        let jump = corner && self.sections.values().any(|s| s.history.jump(stop));
        (stop, corner, jump)
    }
    /// Return the next jump only if it lies within the given time
    /// tolerance and no distinct corner lies that close on either side
    /// of the current time. Used for rounded reports, never integration.
    #[must_use]
    pub fn isolated_jump(&self, tolerance: f64) -> Option<f64> {
        let start = self.time - tolerance;
        let end = self.time + tolerance;
        if tolerance <= 0. || !end.is_finite() || start < 0. {
            return None;
        }
        let (arrival, _, jump) = self.boundary(end);
        if !jump
            || self.sections.values().any(|sec| {
                let history = &sec.history;
                let (first, corner) = history.limit(start, end, false);
                sec.model.delay <= end - start
                    || (corner && first < arrival)
                    || history.limit(arrival, end, false).1
            })
        {
            return None;
        }
        Some(arrival)
    }

    fn validate_time(&self, time: f64) -> Result<(), Error> {
        if !time.is_finite()
            || time.is_sign_negative()
            || time < self.time
            || self.boundary(time).0 < time
        {
            return Err(invalid("invalid dispersive line interval"));
        }
        Ok(())
    }

    /// Commit a trial, optionally marking a source or propagation corner.
    /// Repeating the accepted instant records the outgoing right limit.
    ///
    /// # Errors
    /// Rejects stale, unrelated or nonfinite points without advancing any line.
    pub fn accept(&mut self, point: &Point<'_, f64>, corner: bool) -> Result<(), Error> {
        self.record(point, corner, false)
    }

    fn record(
        &mut self,
        point: &Point<'_, f64>,
        corner: bool,
        allow_jump: bool,
    ) -> Result<(), Error> {
        let target = point
            .origin
            .as_ref()
            .filter(|o| Arc::ptr_eq(&self.revision, &o.revision))
            .and_then(|o| o.target)
            .ok_or_else(|| invalid("stale dispersive line result"))?;
        let time = f64::from_bits(target);
        let samples = self
            .diffusion
            .values()
            .map(|line| line.outgoing(time, point, allow_jump))
            .collect::<Result<Vec<_>, _>>()?;
        self.commit(time, corner, |name, sec| {
            let pins = sec
                .ports
                .each_ref()
                .map(|pair| pair.each_ref().map(String::as_str));
            sec.history
                .prepare(time, sec.model.values(name, pins, point)?, name)
        })?;
        for (line, sample) in self.diffusion.values_mut().zip(samples) {
            line.accept(&sample);
        }
        Ok(())
    }

    /// Keep the last left-hand solution over the final switch bisection
    /// interval. Bind at this same time and use a forward trial with the
    /// held interval as elapsed time for other devices. The incoming wave
    /// still uses the left limit at a simultaneous arrival.
    ///
    /// # Errors
    /// Rejects a reversed interval, a skipped arrival or diffusion
    /// for which a constant wave hold has no physical equivalent.
    pub fn hold_until(&mut self, time: f64) -> Result<(), Error> {
        self.validate_time(time)?;
        if let Some((name, _)) = self.diffusion.first_key_value() {
            return Err(Error::InvalidValue(format!(
                "{name} cannot hold a diffusive switch crossing"
            )));
        }
        if time <= self.time || self.held_step.is_some() {
            return Err(invalid("invalid switch crossing interval"));
        }
        let elapsed = time - self.time;
        self.commit(time, true, |name, sec| sec.history.hold(time, name))?;
        self.held_step = Some(elapsed);
        Ok(())
    }

    fn commit(
        &mut self,
        time: f64,
        corner: bool,
        prepare: impl Fn(&str, &Section) -> Result<Sample, Error>,
    ) -> Result<(), Error> {
        let samples = self
            .sections
            .iter()
            .map(|(name, section)| prepare(name, section))
            .collect::<Result<Vec<_>, _>>()?;
        let arrival = !corner && self.boundary(time).1;
        for (sec, sample) in self.sections.values_mut().zip(samples) {
            sec.history.accept(sample);
            if corner {
                sec.history.mark();
            } else if arrival {
                sec.history.continuous_arrival();
            }
        }
        self.revision = Arc::default();
        self.time = time;
        self.held_step = None;
        Ok(())
    }
}
