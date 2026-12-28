use super::{
    BTreeMap, BTreeSet, Document, MeterBinding, Netlist, NodalSamples, Table, ac_solver,
    dc_nodal_currents, spice_netlist,
};

#[cfg(test)]
mod fault_tests;
mod faults;

fn display_name(label: &str, fallback: &str) -> String {
    let name = label.trim();
    if name.is_empty() || name.contains(['(', ')']) || name.chars().any(char::is_control) {
        fallback.to_owned()
    } else {
        name.to_owned()
    }
}

impl NodalSamples {
    pub(super) fn record_dc_sources(
        &mut self,
        document: &Document,
        deck: &Netlist,
        table: &mut Table,
        external: bool,
    ) -> Result<(), String> {
        // Resolve signed samples before replacing built-in ordinal captions.
        // The shared solver's sweep and transient tables retain their convention.
        self.currents = dc_nodal_currents(deck, table, external)?;
        let mut sources = spice_netlist::element_references(document);
        let additional = faults::resolve(document, deck, table, &mut sources)?;
        if !document.parts().iter().any(|part| {
            sources.get(&part.id).is_some_and(|name| {
                document.native_component_class(part.id).is_some() || name != &part.label
            })
        }) {
            return Ok(());
        }
        // Build a simultaneous substitution for *all* voltage cards, including
        // meter branches. V2 can be the first card and V1 the second.
        let branches: BTreeMap<_, _> = ac_solver::voltage_branches(deck)
            .enumerate()
            .map(|(index, branch)| {
                let key = if external {
                    format!("I({})", branch.to_ascii_uppercase())
                } else {
                    format!("I(V{})", index + 1)
                };
                (key, branch)
            })
            .collect();
        // Keep meter and internal voltage branches, plus inductor and other
        // solver-supplied currents, distinct from user-visible captions.
        let source_names: BTreeSet<_> = sources.values().map(String::as_str).collect();
        let mut reserved = BTreeSet::new();
        for column in &table.columns {
            let key = column.to_ascii_uppercase();
            if let Some(&branch) = branches.get(&key) {
                if !source_names.contains(branch) {
                    reserved.insert(branch.to_owned());
                }
            } else if let Some(name) = key.strip_prefix("I(").and_then(|v| v.strip_suffix(')')) {
                reserved.insert(name.to_owned());
            }
        }
        let mut names = document
            .parts()
            .iter()
            .filter_map(|part| {
                let branch = sources.get(&part.id)?;
                Some((part.id, display_name(&part.label, branch)))
            })
            .collect();
        spice_netlist::unique_references(&mut names, &reserved);
        let mut captions = BTreeMap::new();
        let solver_columns = table.columns.len();
        for (id, name) in names {
            let branch = &sources[&id];
            if let Some(&current) = additional.get(&id) {
                self.currents
                    .insert(branch.to_ascii_uppercase(), (current, 0.0));
                table.columns.push(format!("I({name})"));
                table.rows[0].push(current);
            }
            captions.insert(branch.as_str(), format!("I({name})"));
            self.dc_sources.insert(
                id,
                MeterBinding::Current {
                    name,
                    branch: branch.clone(),
                },
            );
        }
        for column in &mut table.columns[..solver_columns] {
            if let Some(&branch) = branches.get(&column.to_ascii_uppercase()) {
                *column = captions
                    .get(branch)
                    .cloned()
                    .unwrap_or_else(|| format!("I({branch})"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
