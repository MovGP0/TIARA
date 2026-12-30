//! Carry named junctions through the same timing and integration history
//! as native storage devices. The companion builder preserves diode order
//! even when it expands a capacitor or inductor into several cards.
use std::collections::BTreeMap;

use super::{
    Circuit, Error, IntegrationStep, Part, StoredEnergy, Table, TransientHistory, TransientRule,
    VoltageForest, ends_of,
};
use crate::linear;
use tiara_spice::{DiodeModel, Element};

#[derive(Clone, Copy)]
pub(super) enum Mode {
    Bias,
    Step(IntegrationStep),
    Edge,
}

// Preserve the mapping to solve-local labels while the builder
// replaces independent storage and reorders voltage sources.
#[derive(Default)]
pub(super) struct Edge {
    pub storage: BTreeMap<usize, usize>,
    pub sources: BTreeMap<usize, usize>,
    pub slopes: Vec<(usize, Option<f64>)>,
}

pub(super) struct Companions<'a> {
    pub values: Vec<(&'a str, f64)>,
    pub slopes: Vec<(&'a str, Option<f64>)>,
}

fn diode_labels(circuit: &Circuit) -> Vec<String> {
    circuit
        .diode_models
        .keys()
        .map(|k| format!("held{k}"))
        .collect()
}

fn linear_element(part: &Part) -> Result<Element<'_>, Error> {
    linear::element(part, false).ok_or_else(|| match part {
        Part::Resistor { ohms, .. } if *ohms <= 0. => Error::StepResistance,
        _ => Error::Beyond("unsupported transient device with local models".into()),
    })
}

pub(super) fn solve(
    circuit: &Circuit,
    parts: &[Part],
    history: &mut TransientHistory,
    mode: Mode,
) -> Result<Table, Error> {
    solve_shared(circuit, parts, history, mode, &Edge::default())
}

pub(super) fn solve_shared(
    circuit: &Circuit,
    parts: &[Part],
    history: &mut TransientHistory,
    mode: Mode,
    edge: &Edge,
) -> Result<Table, Error> {
    let mut forest = edge_forest(parts, mode)?;
    let labels = linear::labels(parts);
    let extra = diode_labels(circuit);
    let mut devices = Vec::with_capacity(parts.len());
    let mut offsets = circuit.winding_offsets(parts, &labels, history, mode)?;
    let mut junctions = Vec::new();
    let mut models = circuit.diode_models.iter().zip(&extra);
    for (index, (part, label)) in parts.iter().zip(&labels).enumerate() {
        let [a, b] = ends_of(part);
        let mut name = label.as_str();
        let kind = if matches!(part, Part::Diode { .. }) {
            // Storage companions can shift every subsequent numeric label.
            let ((&k, (reference, model)), aux) = models.next().ok_or(Error::DoesNotSettle)?;
            name = reference;
            let model = *model;
            if model.stores_charge() {
                match mode {
                    Mode::Edge if !edge.storage.contains_key(&k) => {
                        let voltage = history
                            .junction_voltages
                            .get(&k)
                            .copied()
                            .unwrap_or_default();
                        hold_diode(
                            &mut devices,
                            &mut forest,
                            [name, aux, a, b],
                            model.resistance,
                            voltage,
                        )?;
                        continue;
                    }
                    Mode::Step(step) => {
                        let (_, carried) = step.capacitor(1., step.held(history, k));
                        offsets.push((name, -carried));
                    }
                    Mode::Edge | Mode::Bias => {}
                }
                junctions.push((k, model, name, a, b));
            }
            Element::Diode(model)
        } else if let Mode::Step(step) = mode
            && history.waves.diffusive()
        {
            native_storage(
                part,
                index,
                step,
                history,
                circuit.couplings.is_empty(),
                name,
                &mut offsets,
            )?
        } else {
            linear_element(part)?
        };
        devices.push((name, a, b, kind));
    }
    if models.next().is_some() {
        return Err(Error::DoesNotSettle);
    }
    let steps = load_fets(circuit, history, mode, &mut forest, &mut devices)?;
    for q in &circuit.bipolars {
        q.load(q.parameters.model, &mut devices);
    }
    circuit.load_switches(parts, &labels, &mut devices)?;
    circuit.load_lines(history, mode, &mut forest, &mut devices, &mut offsets)?;
    let model = prepare_model(circuit, devices, mode)?;
    if matches!(mode, Mode::Edge) && history.waves.can_launch(circuit) {
        return history
            .waves
            .launch(circuit, model, &mut history.switches)?
            .map_or_else(
                || Ok(no_reading()),
                |point| measurements(circuit, parts, &labels, &point),
            );
    }
    let model = history.waves.bind(circuit, model, mode)?;
    let storage = if matches!(mode, Mode::Edge) {
        edge.companions(circuit, &labels, history)?
    } else {
        Companions {
            values: offsets,
            slopes: Vec::new(),
        }
    };
    let point = circuit.evaluate_bound(model, history, mode, &mut forest, &storage, &steps)?;
    for ((index, fet), (_, previous)) in circuit.mos_devices().zip(steps) {
        fet.remember(index, history, mode, &point, previous)?;
    }
    if matches!(mode, Mode::Step(_)) && history.waves.diffusive() {
        remember_storage(history, parts, &labels, &point)?;
    }
    remember_junctions(history, mode, &point, junctions)?;
    edge.remember_capacitors(circuit, &labels, history, &point)?;
    for (i, fet) in circuit.jfets.iter().enumerate() {
        fet.remember(circuit.parts.len() + 2 * i, history, mode, &point)?;
    }
    circuit.remember_lines(history, mode, &point)?;
    history.waves.accept(circuit, &point, mode)?;
    measurements(circuit, parts, &labels, &point)
}

impl Edge {
    fn companions<'a>(
        &self,
        circuit: &'a Circuit,
        labels: &'a [String],
        history: &TransientHistory,
    ) -> Result<Companions<'a>, Error> {
        let mut values = Vec::with_capacity(self.storage.len());
        for (&index, &label) in &self.storage {
            if let Some((name, _)) = circuit.diode_models.get(&index) {
                let voltage = history
                    .junction_voltages
                    .get(&index)
                    .copied()
                    .ok_or(Error::DoesNotSettle)?;
                values.push((name.as_str(), voltage));
            } else {
                values.push((labels[label].as_str(), history.at(index).value));
            }
        }
        let slopes = self
            .slopes
            .iter()
            .map(|&(i, slope)| (labels[i].as_str(), slope))
            .collect();
        Ok(Companions { values, slopes })
    }

    fn remember_capacitors(
        &self,
        circuit: &Circuit,
        labels: &[String],
        history: &mut TransientHistory,
        point: &tiara_spice::Point<'_, f64>,
    ) -> Result<(), Error> {
        for (&index, &label) in &self.storage {
            if let Part::Capacitor { from, to, .. } = &circuit.parts[index] {
                history.held.insert(
                    index,
                    StoredEnergy {
                        value: point.voltage(from)? - point.voltage(to)?,
                        conjugate: point.current(&labels[label])?,
                    },
                );
            }
        }
        Ok(())
    }
}

// Native storage uses the same derivative offset as the expanded
// companions. Imposed ramp capacitors can use a longer effective
// interval than the global trapezoidal step.
fn native_storage<'a>(
    part: &'a Part,
    index: usize,
    step: IntegrationStep,
    history: &TransientHistory,
    uncoupled: bool,
    name: &'a str,
    offsets: &mut Vec<(&'a str, f64)>,
) -> Result<Element<'a>, Error> {
    match *part {
        Part::Capacitor { farads, .. } => {
            let local = step.for_capacitor(history, index);
            let (_, carried) = local.capacitor(farads, local.held(history, index));
            offsets.push((name, -carried));
            Ok(Element::Capacitor(
                farads * (step.interval / local.interval),
            ))
        }
        Part::Inductor { henries, .. } if uncoupled => {
            let held = step.held(history, index);
            let previous = if matches!(step.history, super::StepHistory::Trapezoidal) {
                held.conjugate
            } else {
                0.
            };
            offsets.push((
                name,
                -(henries / step.interval).mul_add(held.value, previous),
            ));
            Ok(Element::Inductor(henries))
        }
        _ => linear_element(part),
    }
}

fn remember_storage(
    history: &mut TransientHistory,
    parts: &[Part],
    labels: &[String],
    point: &tiara_spice::Point<'_, f64>,
) -> Result<(), Error> {
    for (index, (part, label)) in parts.iter().zip(labels).enumerate() {
        if !matches!(part, Part::Capacitor { .. } | Part::Inductor { .. }) {
            continue;
        }
        let [a, b] = ends_of(part);
        let voltage = point.voltage(a)? - point.voltage(b)?;
        let current = point.current(label)?;
        if !voltage.is_finite() || !current.is_finite() {
            return Err(Error::DoesNotSettle);
        }
        let (value, conjugate) = if matches!(part, Part::Capacitor { .. }) {
            (voltage, current)
        } else {
            (current, voltage)
        };
        if matches!(history.rule, TransientRule::Gear(_)) {
            history.gear.record_value(index, history.at(index).value);
        }
        history
            .held
            .insert(index, StoredEnergy { value, conjugate });
    }
    Ok(())
}

// Only the intrinsic voltage is held. Leave the lead free to respond.
fn hold_diode<'a>(
    devices: &mut Vec<(&'a str, &'a str, &'a str, Element<'a>)>,
    forest: &mut VoltageForest<'a>,
    [name, aux, a, b]: [&'a str; 4],
    resistance: f64,
    v: f64,
) -> Result<(), Error> {
    if resistance > 0. {
        if resistance < tiara_spice::MIN_RESISTANCE {
            return Err(Error::Beyond(
                "sub-picoohm diode series resistance at a jump".into(),
            ));
        }
        devices.push((name, a, b, Element::Resistor(resistance)));
        devices.push((aux, b, a, Element::Current(v / resistance)));
    } else if forest.add(a, b, v, "diode junction voltage")? {
        devices.push((name, a, b, Element::Voltage(v)));
    }
    Ok(())
}

fn remember_junctions(
    history: &mut TransientHistory,
    mode: Mode,
    point: &tiara_spice::Point<'_, f64>,
    junctions: Vec<(usize, DiodeModel, &str, &str, &str)>,
) -> Result<(), Error> {
    for (k, diode, name, a, b) in junctions {
        let i = point.current(name)?;
        let voltage = (-diode.resistance).mul_add(i, point.voltage(a)? - point.voltage(b)?);
        let state = diode.junction(voltage)?;
        if matches!(history.rule, TransientRule::Gear(_)) && matches!(mode, Mode::Step(_)) {
            history.gear.record_value(k, history.at(k).value);
        }
        history.junction_voltages.insert(k, voltage);
        history.held.insert(
            k,
            StoredEnergy {
                value: state.charge,
                conjugate: i - state.current,
            },
        );
    }
    Ok(())
}

const fn no_reading() -> Table {
    Table {
        columns: Vec::new(),
        rows: Vec::new(),
    }
}

fn measurements(
    circuit: &Circuit,
    parts: &[Part],
    labels: &[String],
    point: &tiara_spice::Point<'_, f64>,
) -> Result<Table, Error> {
    let mut columns = Vec::new();
    let mut row = Vec::new();
    for node in circuit.bound_nodes().keys() {
        columns.push(format!("V({node})"));
        row.push(point.voltage(node)?);
    }
    let (mut voltages, mut coils) = (0, 0);
    for (part, name) in parts.iter().zip(labels) {
        match part {
            Part::Voltage { .. } => {
                voltages += 1;
                columns.push(format!("I(V{voltages})"));
            }
            Part::Inductor { .. } => {
                coils += 1;
                columns.push(format!("I(L{coils})"));
            }
            _ => continue,
        }
        row.push(point.current(name)?);
    }
    Ok(Table {
        columns,
        rows: vec![row],
    })
}

fn edge_forest(parts: &[Part], mode: Mode) -> Result<VoltageForest<'_>, Error> {
    let mut forest = VoltageForest::default();
    if matches!(mode, Mode::Edge) {
        forest.include_circuit_sources(parts, false)?;
    }
    Ok(forest)
}

fn load_fets<'a>(
    circuit: &'a Circuit,
    history: &TransientHistory,
    mode: Mode,
    forest: &mut VoltageForest<'a>,
    devices: &mut Vec<(&'a str, &'a str, &'a str, Element<'a>)>,
) -> Result<Vec<(&'a str, tiara_spice::Mos1Step)>, Error> {
    for (i, fet) in circuit.jfets.iter().enumerate() {
        fet.load(circuit.parts.len() + 2 * i, history, mode, forest, devices)?;
    }
    let mut steps = Vec::new();
    for (index, fet) in circuit.mos_devices() {
        steps.push(fet.load(index, history, mode, forest, devices)?);
    }
    Ok(steps)
}

fn prepare_model<'a>(
    circuit: &Circuit,
    devices: Vec<(&'a str, &'a str, &'a str, Element<'a>)>,
    mode: Mode,
) -> Result<tiara_spice::Circuit<'a>, Error> {
    let mut model = crate::parallel::circuit(devices)?
        .with_pivoting(circuit.pivoting)
        .with_tolerances(circuit.tolerances)?;
    let limit = match mode {
        Mode::Bias => circuit.iterations.bias,
        Mode::Step(_) | Mode::Edge => circuit.iterations.step,
    };
    if let Some(limit) = limit {
        model = model.with_iteration_limit(limit);
    }
    circuit.bind_windings(model, mode)
}
