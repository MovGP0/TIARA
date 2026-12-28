//! Open branches carry no current. Faulted resistors have a finite
//! conductance and use the exact deck terminal order. Only ideal shorts
//! have a voltage-source current column in the solver's result.
use super::{BTreeMap, Document, Netlist, Table, spice_netlist};
use crate::editor::analysis::Id;
use spice_netlist::FaultModel;

fn resistor_current(deck: &Netlist, table: &Table, branch: &str, ohms: f64) -> Result<f64, String> {
    let (a, b) = deck
        .lines
        .iter()
        .find_map(|card| {
            let mut words = card.split_whitespace();
            if words.next()? != branch {
                return None;
            }
            Some((words.next()?, words.next()?))
        })
        .ok_or_else(|| format!("{branch}: missing faulted resistor."))?;
    let voltage = |node: &str| {
        if node == spice_netlist::GROUND {
            return Ok(0.0);
        }
        let name = format!("V({node})");
        table
            .columns
            .iter()
            .position(|column| column.eq_ignore_ascii_case(&name))
            .and_then(|column| table.rows.first()?.get(column).copied())
            .ok_or_else(|| format!("{branch}: missing {name} in the DC result."))
    };
    let current = (voltage(a)? - voltage(b)?) / ohms;
    if !current.is_finite() {
        return Err(format!("{branch}: current exceeds the measurement range."));
    }
    Ok(current)
}

pub(super) fn resolve(
    document: &Document,
    deck: &Netlist,
    table: &Table,
    sources: &mut BTreeMap<Id, String>,
) -> Result<BTreeMap<Id, f64>, String> {
    let mut additional = BTreeMap::new();
    let mut faults = BTreeMap::new();
    if document.faults_enabled() {
        for part in document.parts() {
            if let Some(model) = spice_netlist::fault_model(document, part) {
                faults.insert(part.id, model);
            }
        }
    }
    sources.retain(|id, name| faults.contains_key(id) || name.starts_with(['V', 'v']));
    for (id, name) in sources {
        let Some(&model) = faults.get(id) else {
            continue;
        };
        *name = model.branch(name);
        let current = match model {
            FaultModel::Open => 0.0,
            FaultModel::Resistance(ohms) => resistor_current(deck, table, name, ohms)?,
            FaultModel::Short => continue,
        };
        additional.insert(*id, current);
    }
    Ok(additional)
}
