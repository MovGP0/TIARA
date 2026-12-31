//! Resolve result identities once using the same node map as the solver.
//! Display labels never decide which branch a current belongs to.
use super::{
    AMMETER, BTreeMap, BTreeSet, Document, GROUND, Id, Net, NoteKind, Part, Point, VOLTAGE_PIN,
    VOLTMETER, VoltageOutput, WireKind, element_references, fault_model, markers, measurement_code,
    meter_branch_name, meter_nodes, native, netlist, nodes_of, number_the_nodes, voltage_output,
};

#[derive(Debug, Default)]
pub struct ResultNode {
    pub number: String,
    pub names: BTreeSet<String>,
    pub places: BTreeSet<Point>,
    pub wires: Vec<Id>,
}

#[derive(Debug)]
pub struct ResultBranch {
    pub id: Id,
    pub terminals: VoltageOutput,
    /// None for a two-terminal voltage without a known current branch.
    pub branch: Option<String>,
    pub parallel_branch: Option<String>,
    pub output: bool,
}

fn node_targets(
    document: &Document,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Vec<ResultNode> {
    let mut nodes = BTreeMap::new();
    let mut locations = BTreeMap::new();
    for net in nets.iter().filter(|n| !n.is_a_bus) {
        let number = &numbers[&net.number];
        let key = if number == GROUND { 0 } else { net.number };
        let node = nodes.entry(key).or_insert_with(|| ResultNode {
            number: number.clone(),
            ..ResultNode::default()
        });
        for &at in &net.places {
            node.places.insert(at);
            locations.entry(at).or_insert(key);
        }
    }
    for wire in document.wires().iter().filter(|w| w.kind == WireKind::Wire) {
        if let Some(node) = locations.get(&wire.from).and_then(|key| nodes.get_mut(key)) {
            node.wires.push(wire.id);
            if let Some(id) = wire.named_identifier() {
                node.names.insert(id.name.clone());
            }
        }
    }
    for label in document.virtual_connections().0 {
        if label.error.is_none()
            && let Some(name) = label.net_name()
            && let Some(node) = locations
                .get(&Point::new(
                    label.at.x.saturating_sub(label.offset.x),
                    label.at.y.saturating_sub(label.offset.y),
                ))
                .and_then(|key| nodes.get_mut(key))
        {
            node.names.insert(name.to_owned());
        }
    }
    for part in document.parts().iter().filter(|p| !p.hidden) {
        let name = if document.is_jumper(part) {
            Some(part.label.as_str())
        } else {
            crate::library_symbol::power_label(part).map(|(_, name)| name)
        };
        if let Some(name) = name.filter(|name| !name.is_empty()) {
            for at in part.joins() {
                if let Some(node) = locations.get(&at).and_then(|key| nodes.get_mut(key)) {
                    node.names.insert(name.to_owned());
                }
            }
        }
    }
    nodes.into_values().collect()
}

fn component(
    doc: &Document,
    part: &Part,
    reference: Option<&String>,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Option<ResultBranch> {
    let id = part.id;
    let label = &part.label;
    let (terminals, branch, output) = match measurement_code(doc, part) {
        Some(code @ (VOLTAGE_PIN | VOLTMETER)) => (
            voltage_output(part, code == VOLTAGE_PIN, nets, numbers).ok()?,
            None,
            true,
        ),
        Some(AMMETER) => {
            let nodes = meter_nodes(part, nets, numbers);
            let [a, b] = nodes.as_slice() else {
                return None;
            };
            (
                VoltageOutput::named(label, a.clone(), b.clone()),
                Some(meter_branch_name(id)),
                true,
            )
        }
        Some(super::POWER_METER | super::OHMMETER | super::IMPEDANCE_METER) => return None,
        // Stock identities include ordinary components as well as meters.
        _ => {
            let (nodes, loose) = nodes_of(part, nets, numbers);
            let [a, b] = nodes.as_slice() else {
                return None;
            };
            if !loose.is_empty() {
                return None;
            }
            let (a, b) = match doc
                .native_component_class(id)
                .and_then(native::element_kind)
            {
                Some(kind @ ('I' | 'V')) => native::source_terminals(kind, part, a, b)?,
                _ => (a.as_str(), b.as_str()),
            };
            let branch = reference.map(|name| {
                fault_model(doc, part).map_or_else(|| name.clone(), |fault| fault.branch(name))
            });
            (
                VoltageOutput::named(label, a.to_owned(), b.to_owned()),
                branch,
                false,
            )
        }
    };
    let parallel_branch = match doc
        .native_component_class(id)
        .and_then(native::element_kind)
    {
        Some('C' | 'L') => Some(format!("R_TIARA_RPAR_{}", id.number())),
        Some('I') => Some(format!("R_TIARA_SOURCE_{}", id.number())),
        _ => None,
    };
    Some(ResultBranch {
        id,
        terminals,
        branch,
        parallel_branch,
        output,
    })
}

/// Electrical targets for a point solution, including named meter and marker outputs.
///
/// # Errors
/// Reports unconnected or ambiguous output markers.
pub fn result_targets(document: &Document) -> Result<(Vec<ResultNode>, Vec<ResultBranch>), String> {
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    let nodes = node_targets(document, &nets, &numbers);
    let references = element_references(document);
    let mut branches: Vec<_> = document
        .parts()
        .iter()
        .filter(|p| !p.hidden && !document.is_jumper(p) && !document.is_power_marker(p))
        .filter_map(|p| component(document, p, references.get(&p.id), &nets, &numbers))
        .collect();
    branches.extend(
        markers::resolve_marker_nodes(document, NoteKind::Output, &nets, &numbers)?
            .into_iter()
            .map(|m| ResultBranch {
                id: m.note.id,
                terminals: VoltageOutput::named(&m.note.text, m.signal, m.reference),
                branch: None,
                parallel_branch: None,
                output: true,
            }),
    );
    Ok((nodes, branches))
}
