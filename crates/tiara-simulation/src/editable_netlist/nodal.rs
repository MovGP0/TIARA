use super::{Diagnostic, Program};
use crate::{
    dc_solver,
    spice_netlist::{Analysis, GROUND},
};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct NodeVoltage {
    pub node: String,
    pub volts: f64,
}

impl Program {
    pub(super) fn checked_nodes(
        elements: &[super::Element],
        ac: bool,
    ) -> Result<BTreeMap<String, &str>, Diagnostic> {
        let mut nodes = BTreeMap::new();
        let mut branches = 0;
        for element in elements {
            if element.reference.text.starts_with(['V', 'v', 'E', 'e'])
                || (ac && element.reference.text.starts_with(['L', 'l']))
            {
                branches += 1;
            }
            for line in &element.lines {
                branches += line.unknowns();
            }
            for node in &element.nodes {
                if node.text != GROUND {
                    nodes
                        .entry(node.text.to_ascii_uppercase())
                        .or_insert(node.text.as_str());
                }
            }
            // Locate the first card exceeding the sparse budget. TIARA Spice
            // also counts internal model nodes when it builds the circuit.
            if nodes.len() + branches > tiara_spice::MAX_SPARSE_UNKNOWNS {
                return Err(Diagnostic {
                    bytes: element.reference.bytes.clone(),
                    message: tiara_spice::Error::TooLarge(nodes.len() + branches).to_string(),
                });
            }
        }
        if nodes.is_empty() {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "The circuit has no non-ground nodes.".into(),
            });
        }
        Ok(nodes)
    }

    /// Solve the DC bias of the edited circuit, independent of sweep directives.
    ///
    /// # Errors
    /// Return a located card error or a circuit-wide error (empty range at
    /// byte zero). Never return partial, missing or nonfinite readings.
    pub fn dc_nodal_voltages(mut self) -> Result<Vec<NodeVoltage>, Diagnostic> {
        let mut nodes = Self::checked_nodes(&self.elements, false)?;
        if self.requires_binding() {
            return self.model_bias(&nodes);
        }
        // Unused declarations follow the devices and do not participate in DC.
        self.netlist.lines.truncate(self.elements.len());
        self.netlist.asking = Some(Analysis::OperatingPoint);
        let circuit_error = |message: String| Diagnostic {
            bytes: 0..0,
            message,
        };
        let table = dc_solver::operating_point(&self.netlist)
            .map_err(|why| circuit_error(why.to_string()))?;
        let missing =
            || circuit_error("The DC solution did not contain every node voltage.".into());
        let [values] = table.rows.as_slice() else {
            return Err(missing());
        };
        if values.len() != table.columns.len() || !values.iter().all(|v| v.is_finite()) {
            return Err(missing());
        }
        let mut readings = Vec::with_capacity(nodes.len());
        for (column, &volts) in table.columns.iter().zip(values) {
            let Some(label) = column.strip_prefix("V(").and_then(|n| n.strip_suffix(')')) else {
                continue;
            };
            let node = nodes
                .remove(&label.to_ascii_uppercase())
                .ok_or_else(missing)?;
            readings.push(NodeVoltage {
                node: node.to_owned(),
                volts,
            });
        }
        if readings.is_empty() || !nodes.is_empty() {
            return Err(missing());
        }
        Ok(readings)
    }
}
