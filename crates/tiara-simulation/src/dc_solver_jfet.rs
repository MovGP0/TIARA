//! Keep each gate charge in the same history as the other storage devices.
//! Internal nodes make both junctions accessible for voltage constraints at
//! source jumps. Their names contain '#' which is illegal in editor identifiers.
use super::{
    Circuit, Error, StoredEnergy, TransientHistory, TransientRule, VoltageForest, bound::Mode,
    nodes_of,
};
use std::collections::BTreeMap;
use tiara_spice::{Element, JfetModel, Point};

#[derive(Debug, Clone, PartialEq)]
pub struct BoundJfet {
    name: String,
    gate: String,
    // Source then drain, matching the gate charge API.
    external: [String; 2],
    internal: [String; 2],
    series: [String; 2],
    gates: [String; 2],
    model: JfetModel,
    initial: Option<[f64; 2]>,
}

impl Circuit {
    pub(super) const fn has_models(&self) -> bool {
        !self.couplings.is_empty() || !self.lines.is_empty() || self.has_nonlinear_models()
    }

    pub(super) const fn has_nonlinear_models(&self) -> bool {
        !self.diode_models.is_empty()
            || !self.jfets.is_empty()
            || !self.mosfets.is_empty()
            || !self.bipolars.is_empty()
            || !self.switches.is_empty()
    }

    pub(super) fn bound_nodes(&self) -> BTreeMap<String, usize> {
        let mut nodes = nodes_of(&self.parts);
        for fet in &self.jfets {
            for name in [&fet.external[1], &fet.gate, &fet.external[0]] {
                if name != "0" {
                    let index = nodes.len();
                    nodes.entry(name.clone()).or_insert(index);
                }
            }
        }
        for name in self
            .mosfets
            .iter()
            .flat_map(super::BoundMosfet::pins)
            .chain(self.bipolars.iter().flat_map(super::BoundBipolar::pins))
            .chain(self.switches.iter().flat_map(super::BoundSwitch::pins))
            .chain(self.lines.iter().flat_map(super::BoundLine::pins))
        {
            if name != "0" {
                let index = nodes.len();
                nodes.entry(name.clone()).or_insert(index);
            }
        }
        nodes
    }
}

impl BoundJfet {
    pub(crate) fn new(
        card: &str,
        model: JfetModel,
        initial: Option<[f64; 2]>,
    ) -> Result<Self, Error> {
        // Instance fields following the model are already bound into the effective model.
        let tokens: Vec<_> = card.split_whitespace().take(5).collect();
        let &[name, drain, gate, source, _] = tokens.as_slice() else {
            return Err(Error::Unreadable(card.into()));
        };
        let external = [source.to_owned(), drain.to_owned()];
        let resistances = [model.rs, model.rd];
        if resistances
            .iter()
            .any(|&r| r > 0. && r < tiara_spice::MIN_RESISTANCE)
        {
            return Err(Error::Beyond(format!(
                "{name}: sub-picoohm JFET series resistance in transient analysis"
            )));
        }
        Ok(Self {
            name: name.into(),
            gate: gate.into(),
            internal: std::array::from_fn(|i| {
                if resistances[i] == 0. {
                    external[i].clone()
                } else {
                    format!("{name}#internal{i}")
                }
            }),
            external,
            series: std::array::from_fn(|i| format!("{name}#r{i}")),
            gates: std::array::from_fn(|i| format!("{name}#g{i}")),
            model,
            initial,
        })
    }

    fn constraint(&self, detail: String) -> Error {
        Error::DeviceConstraint {
            device: self.name.clone(),
            detail,
        }
    }

    pub(super) fn seed(&self, base: usize, history: &mut TransientHistory) -> Result<(), Error> {
        let Some(volts) = self.initial else {
            return Ok(());
        };
        // The edge solve holds intrinsic voltages. The first integration
        // trial also needs the matching charge at this device's temperature.
        let charges = self
            .model
            .gate_charges(volts[0], volts[1])
            .map_err(|why| self.constraint(format!("Invalid JFET initial charge: {why}")))?;
        for (i, charge) in charges.into_iter().enumerate() {
            if [self.model.cgs, self.model.cgd][i] > 0. {
                history.junction_voltages.insert(base + i, volts[i]);
                history.seed(base + i, charge);
            }
        }
        Ok(())
    }

    pub(super) fn load<'a>(
        &'a self,
        base: usize,
        history: &TransientHistory,
        mode: Mode,
        forest: &mut VoltageForest<'a>,
        devices: &mut Vec<(&'a str, &'a str, &'a str, Element<'a>)>,
    ) -> Result<(), Error> {
        let m = self.model;
        let intrinsic = JfetModel {
            rs: 0.,
            rd: 0.,
            ..m
        };
        devices.push((
            &self.name,
            &self.internal[1],
            &self.internal[0],
            Element::Jfet(&self.gate, intrinsic),
        ));
        for i in 0..2 {
            let node = &self.internal[i];
            let r = [m.rs, m.rd][i];
            if r > 0. {
                devices.push((
                    &self.series[i],
                    &self.external[i],
                    node,
                    Element::Resistor(r),
                ));
            }
            if [m.cgs, m.cgd][i] == 0. {
                continue;
            }
            let key = base + i;
            // The nonlinear stamp already supplies dQ/dt's new-point term.
            // Supply the history part at the same two intrinsic nodes.
            let element = match mode {
                Mode::Bias => continue,
                Mode::Step(step) => {
                    let (_, carried) = step.capacitor(1., step.held(history, key));
                    Element::Current(-carried)
                }
                Mode::Edge => {
                    let v = history
                        .junction_voltages
                        .get(&key)
                        .copied()
                        .unwrap_or_default();
                    if !forest
                        .add(&self.gate, node, v, "JFET junction voltage")
                        .map_err(|why| self.constraint(why.to_string()))?
                    {
                        continue;
                    }
                    Element::Voltage(v)
                }
            };
            devices.push((&self.gates[i], &self.gate, node, element));
        }
        Ok(())
    }

    pub(super) fn remember(
        &self,
        base: usize,
        history: &mut TransientHistory,
        mode: Mode,
        point: &Point<'_, f64>,
    ) -> Result<(), Error> {
        if matches!(mode, Mode::Edge) {
            return Ok(());
        }
        let gate = point.voltage(&self.gate)?;
        let volts = [
            gate - point.voltage(&self.internal[0])?,
            gate - point.voltage(&self.internal[1])?,
        ];
        let charges = self.model.gate_charges(volts[0], volts[1])?;
        for (i, value) in charges.into_iter().enumerate() {
            if [self.model.cgs, self.model.cgd][i] == 0. {
                continue;
            }
            let k = base + i;
            let mut conjugate = 0.;
            if let Mode::Step(step) = mode {
                let (slope, carried) = step.capacitor(1., step.held(history, k));
                conjugate = slope.mul_add(value, -carried);
                if !conjugate.is_finite() {
                    return Err(Error::DoesNotSettle);
                }
                if matches!(history.rule, TransientRule::Gear(_)) {
                    history.gear.record_value(k, history.at(k).value);
                }
            }
            history.junction_voltages.insert(k, volts[i]);
            history.held.insert(k, StoredEnergy { value, conjugate });
        }
        Ok(())
    }
}
