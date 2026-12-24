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
    /// Solve the DC bias of the edited circuit, independent of sweep directives.
    ///
    /// # Errors
    /// Return a located card error or a circuit-wide error (empty range at
    /// byte zero). Never return partial, missing or nonfinite readings.
    pub fn dc_nodal_voltages(mut self) -> Result<Vec<NodeVoltage>, Diagnostic> {
        let mut nodes = BTreeMap::new();
        let mut branches = 0;
        for element in &self.elements {
            if let Some(model) = &element.model {
                return Err(Diagnostic {
                    bytes: model.bytes.clone(),
                    message: format!(
                        "{} requires diode model {}. DC analysis cannot apply this model yet.",
                        element.reference.text, model.text
                    ),
                });
            }
            if element.reference.text.starts_with(['V', 'v']) {
                branches += 1;
            }
            for node in &element.nodes {
                if node.text != GROUND {
                    nodes
                        .entry(node.text.to_ascii_uppercase())
                        .or_insert(node.text.as_str());
                }
            }
            // Limit both the library matrix and the alternate DC stamp used
            // for resistances below the library minimum before allocating.
            if nodes.len() + branches > spicesharp::MAX_DENSE_UNKNOWNS {
                return Err(Diagnostic {
                    bytes: element.reference.bytes.clone(),
                    message: spicesharp::Error::TooLarge(nodes.len() + branches).to_string(),
                });
            }
        }
        // Model cards follow all devices. At this point no device references
        // a model, so unused declarations do not participate in this solve.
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
