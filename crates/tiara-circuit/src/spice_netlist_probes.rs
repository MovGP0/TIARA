//! Resolve quick meters in the same electrical order as their SPICE cards.
use super::{
    AMMETER, BTreeSet, Document, IMPEDANCE_METER, Id, OHMMETER, VOLTAGE_PIN, VOLTMETER,
    measurement_code, meter_branch_name, meter_nodes, netlist, nodes_of, number_the_nodes,
    voltage_output,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeKind {
    Voltmeter,
    Ammeter,
}

#[derive(Debug, Clone)]
pub struct Probe {
    pub positive: String,
    pub reference: String,
    pub branch: Option<String>,
}

/// Include invalid probes so the panel can report an open lead or an unsafe
/// shunt. A wire touching only a voltmeter must not gain a potential through
/// the meter's own input resistance.
#[must_use]
pub fn schematic_probes(document: &Document) -> Vec<(Id, ProbeKind, Result<Probe, String>)> {
    let parts = || document.parts().iter().filter(|part| !part.hidden);
    let meters: Vec<_> = parts()
        .filter_map(|part| {
            let code = measurement_code(document, part)?;
            matches!(code, VOLTAGE_PIN | VOLTMETER | AMMETER).then_some((part, code))
        })
        .collect();
    if meters.is_empty() {
        return Vec::new();
    }
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    let mut connected = BTreeSet::new();
    let mut pairs = BTreeSet::new();
    for part in parts().filter(|part| {
        !document.is_jumper(part)
            && !matches!(
                measurement_code(document, part),
                Some(VOLTAGE_PIN | VOLTMETER | OHMMETER | IMPEDANCE_METER)
            )
    }) {
        let (nodes, _) = nodes_of(part, &nets, &numbers);
        // An ammeter itself cannot give a voltage to a dangling node.
        if measurement_code(document, part) != Some(AMMETER) {
            connected.extend(nodes.iter().cloned());
        }
        if let [a, b] = nodes.as_slice() {
            pairs.insert((part.id, a.clone(), b.clone()));
        }
    }

    meters
        .into_iter()
        .map(|(part, code)| {
            let kind = if code == AMMETER {
                ProbeKind::Ammeter
            } else {
                ProbeKind::Voltmeter
            };
            let resolve = || {
                if kind == ProbeKind::Voltmeter {
                    let v = voltage_output(part, code == VOLTAGE_PIN, &nets, &numbers)?;
                    if !connected.contains(&v.node) || !connected.contains(&v.reference) {
                        return Err(format!("{} has a disconnected voltage lead.", part.label));
                    }
                    return Ok(Probe {
                        positive: v.node,
                        reference: v.reference,
                        branch: None,
                    });
                }
                let nodes = meter_nodes(part, &nets, &numbers);
                let [positive, reference] = nodes.as_slice() else {
                    return Err(format!(
                        "Ammeter {} needs two connected terminals.",
                        part.label
                    ));
                };
                if positive == reference {
                    return Err(format!("Ammeter {} is bypassed by its wiring.", part.label));
                }
                if !connected.contains(positive) || !connected.contains(reference) {
                    return Err(format!(
                        "Ammeter {} needs a connected series branch.",
                        part.label
                    ));
                }
                if pairs.iter().any(|(id, a, b)| {
                    *id != part.id
                        && ((a == positive && b == reference) || (a == reference && b == positive))
                }) {
                    return Err(format!(
                        "Ammeter {} is connected in parallel. Place it in series.",
                        part.label
                    ));
                }
                Ok(Probe {
                    positive: positive.clone(),
                    reference: reference.clone(),
                    branch: Some(meter_branch_name(part.id)),
                })
            };
            (part.id, kind, resolve())
        })
        .collect()
}
