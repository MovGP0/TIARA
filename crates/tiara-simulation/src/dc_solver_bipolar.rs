//! Bound Q card shared by bias, frequency and time analyses.
use std::collections::{BTreeMap, BTreeSet};

use super::{
    Circuit, Error, Part, StepHistory, StoredEnergy, TransientHistory, TransientRule,
    VoltageForest, bound::Mode, ends_of,
};
use tiara_spice::{BipolarModel, BipolarParameters, BipolarState, BipolarStep, Element};

#[derive(Debug, Clone, PartialEq)]
pub struct BoundBipolar {
    name: String,
    pins: [String; 4],
    internal: [String; 3],
    contact: String,
    pub(crate) parameters: BipolarParameters,
    initial: Option<[f64; 2]>,
}

impl BoundBipolar {
    pub(crate) fn new(
        words: &[String],
        parameters: &BipolarParameters,
        initial: Option<[f64; 2]>,
    ) -> Self {
        // The compiler has validated C B E [S] and appended the model name.
        let name = words[0].clone();
        let model = &parameters.model;
        Self {
            internal: std::array::from_fn(|i| {
                if [
                    model.collector_resistance,
                    model.base_resistance,
                    model.emitter_resistance,
                ][i] > 0.
                {
                    format!("{name}#internal{i}")
                } else {
                    words[i + 1].clone()
                }
            }),
            contact: format!("{name}#substrate"),
            name,
            pins: [
                words[1].clone(),
                words[2].clone(),
                words[3].clone(),
                if words.len() == 6 {
                    words[4].clone()
                } else {
                    "0".into()
                },
            ],
            parameters: *parameters,
            initial,
        }
    }

    pub(crate) fn load<'a>(
        &'a self,
        model: BipolarModel,
        devices: &mut Vec<(&'a str, &'a str, &'a str, Element<'a>)>,
    ) {
        let [c, b, e, s] = &self.pins;
        devices.push((&self.name, c, e, Element::Bipolar(b, model)));
        if s != "0" {
            // Register even a floating substrate without introducing a DC path.
            devices.push((&self.contact, s, "0", Element::Current(0.)));
        }
    }

    pub(crate) fn bind<'a>(
        &self,
        circuit: tiara_spice::Circuit<'a>,
        params: &BipolarParameters,
    ) -> Result<tiara_spice::Circuit<'a>, tiara_spice::Error> {
        circuit
            .with_bipolar_dynamics(&self.name, params.dynamics)?
            .with_bipolar_substrate(&self.name, &self.pins[3], params.substrate)
    }
}

impl BoundBipolar {
    pub(super) const fn pins(&self) -> &[String; 4] {
        &self.pins
    }

    fn active_storage(&self) -> [bool; 4] {
        let d = self.parameters.dynamics;
        [
            d.cje > 0. || d.tf > 0.,
            d.cjc * d.xcjc > 0. || d.tr > 0.,
            d.cjc * (1. - d.xcjc) > 0.,
            self.parameters.substrate.cjs > 0.,
        ]
    }

    fn holds<'a>(
        &'a self,
        state: BipolarState,
        forest: &mut VoltageForest<'a>,
    ) -> Result<[bool; 4], Error> {
        let [collector, base, emitter] = &self.internal;
        let active = self.active_storage();
        let pairs = [
            (base, emitter),
            (base, collector),
            (&self.pins[1], collector),
            (&self.pins[3], collector),
        ];
        let mut mask = [false; 4];
        for (i, (a, b)) in pairs.into_iter().enumerate() {
            if !active[i] {
                continue;
            }
            // A dependent BE branch still contributes charge to its loop.
            // Only independent branches extend the forest for the other holds.
            mask[i] = (i == 0 && forest.difference(a, b)?.is_some())
                || forest.add(a, b, state.voltages()[i], "bipolar storage voltage")?;
        }
        Ok(mask)
    }

    // The voltage forest removes dependent constraints before solving.
    // Forward charge can couple BE to BC, so a path through BE may no
    // longer impose the voltage it had before the edge. Verify every
    // omitted branch before accepting the new point or its line history.
    fn verify_dependent_holds(
        &self,
        old: BipolarState,
        new: BipolarState,
        mask: [bool; 4],
    ) -> Result<(), Error> {
        let active = self.active_storage();
        for (i, junction) in [(1, "BC"), (2, "external BC"), (3, "substrate")] {
            if !active[i] || mask[i] {
                continue;
            }
            let (a, b) = (old.voltages()[i], new.voltages()[i]);
            let valid = (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.);
            if !valid {
                return Err(Error::ConflictingPresets(format!(
                    "{} cannot preserve {junction} charge at this jump with the imposed voltages or shared storage.",
                    self.name
                )));
            }
        }
        Ok(())
    }
}

impl Circuit {
    // Identify participating branches before replacing any storage by
    // temporary voltage sources. Lead resistances isolate intrinsic nodes.
    pub(super) fn shared_storage(&self, history: &TransientHistory) -> BTreeSet<usize> {
        if history.bipolar.is_empty() {
            return BTreeSet::new();
        }
        let mut nodes = BTreeMap::from([("0", 0)]);
        let mut node = |name| {
            let next = nodes.len();
            *nodes.entry(name).or_insert(next)
        };
        let bases: Vec<_> = self
            .bipolars
            .iter()
            .filter(|q| q.active_storage()[0])
            .map(|q| (node(q.internal[1].as_str()), node(q.internal[2].as_str())))
            .collect();
        if bases.is_empty() {
            return BTreeSet::new();
        }
        let mut sources = Vec::new();
        let mut storage = Vec::new();
        let mut indices = Vec::new();
        for (index, part) in self.parts.iter().enumerate() {
            let [a, b] = ends_of(part);
            let eligible = match part {
                Part::Voltage { .. } => {
                    sources.push((node(a), node(b)));
                    continue;
                }
                Part::Capacitor { farads, .. } => *farads > 0.,
                Part::Diode { .. } => self
                    .diode_models
                    .get(&index)
                    .is_some_and(|(_, model)| model.stores_charge() && model.resistance == 0.),
                _ => false,
            };
            if eligible {
                storage.push((node(a), node(b)));
                indices.push(index);
            }
        }
        tiara_spice::connected_storage(&sources, &bases, &storage)
            .into_iter()
            .zip(indices)
            .filter_map(|(shared, index)| shared.then_some(index))
            .collect()
    }

    fn bipolar_devices(&self) -> impl Iterator<Item = (usize, &BoundBipolar)> {
        let first = self.parts.len() + 2 * self.jfets.len() + 5 * self.mosfets.len();
        self.bipolars
            .iter()
            .enumerate()
            .map(move |(i, q)| (first + 4 * i, q))
    }
    pub(super) fn evaluate_bound<'a>(
        &'a self,
        mut model: tiara_spice::Circuit<'a>,
        history: &mut TransientHistory,
        mode: Mode,
        forest: &mut VoltageForest<'a>,
        storage: &super::bound::Companions<'_>,
        mos: &[(&str, tiara_spice::Mos1Step)],
    ) -> Result<tiara_spice::Point<'a, f64>, Error> {
        for q in &self.bipolars {
            model = q.bind(model, &q.parameters)?;
        }
        if let Some(previous) = &history.switches {
            model.restore_switches(previous)?;
        }
        let mut steps = Vec::new();
        let mut holds = Vec::new();
        for (index, q) in self.bipolar_devices() {
            let name = q.name.as_str();
            match mode {
                Mode::Bias => (),
                Mode::Edge => {
                    let state = if let Some(&state) = history.bipolar.get(&index) {
                        state
                    } else {
                        let [be, ce] = if history.use_bipolar_ic {
                            q.initial.unwrap_or_default()
                        } else {
                            [0.; 2]
                        };
                        let initial = model.bipolar_initial(name, be, ce)?;
                        history.remember_bipolar(index, initial, mode);
                        initial
                    };
                    let mask = q.holds(state, forest)?;
                    holds.push((name, state, mask));
                }
                Mode::Step(step) => {
                    let previous = *history.bipolar.get(&index).ok_or(Error::DoesNotSettle)?;
                    let carry = std::array::from_fn(|i| {
                        let key = index + i;
                        let held = history.at(key);
                        match step.history {
                            StepHistory::Latest => 0.,
                            StepHistory::Trapezoidal => held.conjugate,
                            StepHistory::Gear(_) => {
                                (step.held(history, key).value - held.value) / step.interval
                            }
                        }
                    });
                    steps.push((name, BipolarStep { previous, carry }));
                }
            }
        }
        let trial = match mode {
            Mode::Step(step) if history.waves.diffusive() && !self.switches.is_empty() => model
                .transient_left_limit(
                    step.elapsed,
                    step.interval.recip(),
                    &storage.values,
                    mos,
                    &steps,
                )
                .map(|(trial, crossed)| {
                    history.waves.switch_crossing = crossed;
                    trial
                }),
            Mode::Step(step) => model.transient_trial(
                step.elapsed,
                step.interval.recip(),
                &storage.values,
                mos,
                &steps,
            ),
            Mode::Bias => model.bipolar_bias(&[]),
            Mode::Edge => {
                model.bipolar_charge_edge_with_storage(&holds, &storage.values, &storage.slopes)
            }
        }
        .map_err(|why| match why {
            tiara_spice::Error::NoConvergence(ref name)
                if self.switches.iter().any(|sw| sw.matches(name)) =>
            {
                Error::Beyond(why.to_string())
            }
            tiara_spice::Error::NoConvergence(device) => Error::Newton {
                device,
                phase: match mode {
                    Mode::Bias => super::NewtonPhase::Bias,
                    Mode::Step(_) => super::NewtonPhase::Step,
                    Mode::Edge => super::NewtonPhase::Edge,
                },
            },
            other => Error::from(other),
        })?;
        for (q, &(name, state, mask)) in self.bipolars.iter().zip(&holds) {
            let next = *trial.bipolar.get(name).ok_or(Error::DoesNotSettle)?;
            q.verify_dependent_holds(state, next, mask)?;
        }
        if !self.switches.is_empty() {
            history.switches = Some(trial.point.switches().clone());
        }
        self.accept_bipolar(history, mode, &trial)?;
        if matches!(mode, Mode::Bias) {
            history.waves.initialize(&model, &trial.point)?;
        }
        Ok(trial.point)
    }
}

impl Circuit {
    fn accept_bipolar(
        &self,
        history: &mut TransientHistory,
        mode: Mode,
        trial: &tiara_spice::TrialPoint<'_>,
    ) -> Result<(), Error> {
        for (index, q) in self.bipolar_devices() {
            let mut state = *trial
                .bipolar
                .get(q.name.as_str())
                .ok_or(Error::DoesNotSettle)?;
            if matches!(mode, Mode::Edge) {
                state = history.bipolar[&index].at_edge(state);
            }
            history.remember_bipolar(index, state, mode);
        }
        Ok(())
    }
}

impl TransientHistory {
    fn remember_bipolar(&mut self, index: usize, state: BipolarState, mode: Mode) {
        self.bipolar.insert(index, state);
        let (charges, derivatives) = state.storage();
        for (i, (value, conjugate)) in charges.into_iter().zip(derivatives).enumerate() {
            let key = index + i;
            if matches!(mode, Mode::Step(_)) && matches!(self.rule, TransientRule::Gear(_)) {
                self.gear.record_value(key, self.at(key).value);
            }
            self.held.insert(key, StoredEnergy { value, conjugate });
        }
    }
}
