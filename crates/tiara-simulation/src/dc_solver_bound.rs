//! Carry named junctions through the same timing and integration history
//! as native storage devices. The companion builder preserves diode order
//! even when it expands a capacitor or inductor into several cards.
use super::{
    Circuit, Error, IntegrationStep, Part, StoredEnergy, Table, TransientHistory, TransientRule,
    VoltageForest, ends_of,
};
use crate::linear;
use spicesharp::{DiodeModel, Element};

#[derive(Clone, Copy)]
pub(super) enum Mode {
    Bias,
    Step(IntegrationStep),
    Edge,
}

fn stores_charge(model: DiodeModel) -> bool {
    model.capacitance > 0. || model.transit_time > 0.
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
    let mut forest = edge_forest(parts, mode)?;
    let labels = linear::labels(parts);
    let extra = diode_labels(circuit);
    let mut devices = Vec::with_capacity(parts.len());
    let mut offsets = circuit.winding_offsets(parts, &labels, history, mode)?;
    let mut junctions = Vec::new();
    let mut models = circuit.diode_models.iter().zip(&extra);
    for (part, label) in parts.iter().zip(&labels) {
        let [a, b] = ends_of(part);
        let mut name = label.as_str();
        let kind = if matches!(part, Part::Diode { .. }) {
            // Storage companions can shift every subsequent numeric label.
            let ((&k, (reference, model)), aux) = models.next().ok_or(Error::DoesNotSettle)?;
            name = reference;
            let model = *model;
            if stores_charge(model) {
                match mode {
                    Mode::Edge
                        if model.resistance == 0.
                            && !history.bipolar.is_empty()
                            && circuit.base_pair(a, b)
                            && forest.difference(a, b)?.is_none() =>
                    {
                        // The common base equation handles displacement and
                        // conduction. Record the resulting junction below.
                    }
                    Mode::Edge => {
                        // Hold the junction (not the whole device) at a source jump.
                        let v = history
                            .junction_voltages
                            .get(&k)
                            .copied()
                            .unwrap_or_default();
                        if model.resistance > 0. {
                            if model.resistance < spicesharp::MIN_RESISTANCE {
                                return Err(Error::Beyond(
                                    "sub-picoohm diode series resistance at a jump".into(),
                                ));
                            }
                            devices.push((name, a, b, Element::Resistor(model.resistance)));
                            devices.push((
                                aux.as_str(),
                                b,
                                a,
                                Element::Current(v / model.resistance),
                            ));
                        } else if forest.add(a, b, v, "diode junction voltage")? {
                            devices.push((name, a, b, Element::Voltage(v)));
                        }
                        continue;
                    }
                    Mode::Step(step) => {
                        let (_, carried) = step.capacitor(1., step.held(history, k));
                        offsets.push((name, -carried));
                    }
                    Mode::Bias => {}
                }
                junctions.push((k, model, name, a, b));
            }
            Element::Diode(model)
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
    if matches!(mode, Mode::Edge) && history.waves.linear_launch(circuit) {
        return history.waves.launch(circuit, model)?.map_or_else(
            || Ok(no_reading()),
            |point| measurements(circuit, parts, &labels, &point),
        );
    }
    let model = history.waves.bind(circuit, model, mode)?;
    let point = circuit.evaluate_bound(model, history, mode, &mut forest, &offsets, &steps)?;
    for ((index, fet), (_, previous)) in circuit.mos_devices().zip(steps) {
        fet.remember(index, history, mode, &point, previous)?;
    }
    remember_junctions(history, mode, &point, junctions)?;
    for (i, fet) in circuit.jfets.iter().enumerate() {
        fet.remember(circuit.parts.len() + 2 * i, history, mode, &point)?;
    }
    circuit.remember_lines(history, mode, &point)?;
    history.waves.accept(circuit, &point, mode)?;
    measurements(circuit, parts, &labels, &point)
}

fn remember_junctions(
    history: &mut TransientHistory,
    mode: Mode,
    point: &spicesharp::Point<'_, f64>,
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
    point: &spicesharp::Point<'_, f64>,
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
) -> Result<Vec<(&'a str, spicesharp::Mos1Step)>, Error> {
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
) -> Result<spicesharp::Circuit<'a>, Error> {
    let mut model = spicesharp::Circuit::new(devices)?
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
