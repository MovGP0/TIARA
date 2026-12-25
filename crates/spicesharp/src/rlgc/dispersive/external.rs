//! Bind a convolution to a single solve without borrowing the editor circuit.
use super::{Circuit, Element, Error, History, Incident, Model, Point, Rlgc, Sample};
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
    pub(crate) elapsed: Option<f64>,
    pub(crate) inputs: BTreeMap<&'a str, Incident>,
}
impl Binding<'_> {
    pub(crate) fn new(devices: &[crate::Device<'_>]) -> Option<Self> {
        let needed = devices.iter().any(|d| {
            matches!(d.element, Element::DistributedLine(_, model) if model.dispersion().is_some())
        });
        needed.then(|| Self {
            origin: Origin {
                revision: Arc::default(),
                target: None,
            },
            elapsed: None,
            inputs: BTreeMap::new(),
        })
    }

    pub(crate) fn origin(&self, ac: bool, slope: f64) -> Option<Origin> {
        (!ac && (slope == 0. || self.elapsed.is_some())).then(|| self.origin.clone())
    }

    pub(crate) fn validate(&self, ac: bool, slope: f64, internal: bool) -> Result<(), Error> {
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

/// Accepted state of all finite-speed dispersive sections. Owns the node
/// labels so a caller can rebuild its companion circuit for every trial.
#[derive(Clone, Debug)]
pub struct DispersiveHistory {
    sections: BTreeMap<String, Section>,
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

    /// Initialize constant DC prehistory from this circuit's operating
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
            revision: Arc::default(),
            time: 0.,
            held_step: None,
        }))
    }

    /// Bind one absolute time in seconds. A forward trial takes the left
    /// limit in [`Self::transient_trial`]. At the accepted time, use an
    /// operating-point solve on a circuit with storage held for the right
    /// limit. Commit only the chosen point with [`DispersiveHistory::accept`].
    ///
    /// # Errors
    /// Rejects stale times, crossed arrivals, changes to line names, models
    /// or pin order, and missing, duplicated or unrepresentable histories.
    pub fn with_dispersive_inputs(
        mut self,
        history: &DispersiveHistory,
        time: f64,
    ) -> Result<Self, Error> {
        self.check_unbound_history()?;
        history.validate_time(time)?;
        let same_time = time.to_bits() == history.time.to_bits();
        if history.held_step.is_some() && !same_time {
            return Err(invalid("unsettled switch crossing"));
        }
        let edge = same_time && history.held_step.is_none();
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
        binding.origin = Origin {
            revision: Arc::clone(&history.revision),
            target: Some(time.to_bits()),
        };
        binding.elapsed = Some(history.held_step.unwrap_or(time - history.time));
        Ok(self)
    }
}

impl DispersiveHistory {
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
        let target = point
            .origin
            .as_ref()
            .filter(|o| Arc::ptr_eq(&self.revision, &o.revision))
            .and_then(|o| o.target)
            .ok_or_else(|| invalid("stale dispersive line result"))?;
        let time = f64::from_bits(target);
        self.commit(time, corner, |name, sec| {
            let pins = sec
                .ports
                .each_ref()
                .map(|pair| pair.each_ref().map(String::as_str));
            sec.history
                .prepare(time, sec.model.values(name, pins, point)?, name)
        })
    }

    /// Keep the last left-hand solution over the final switch bisection
    /// interval. Bind at this same time and use a forward trial with the
    /// held interval as elapsed time for other devices. The incoming wave
    /// still uses the left limit at a simultaneous arrival.
    ///
    /// # Errors
    /// Rejects a reversed interval or a skipped arrival.
    pub fn hold_until(&mut self, time: f64) -> Result<(), Error> {
        self.validate_time(time)?;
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
        for (sec, sample) in self.sections.values_mut().zip(samples) {
            sec.history.accept(sample);
            if corner {
                sec.history.mark();
            }
        }
        self.revision = Arc::default();
        self.time = time;
        self.held_step = None;
        Ok(())
    }
}
