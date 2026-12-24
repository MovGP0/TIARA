//! Validate the choices offered to the macro wizard before publishing any.
use std::collections::BTreeSet;
use std::io;
use tiara_circuit::model_library::SubcircuitSignature;
use tiara_format_ports::ImportMapper;

use crate::codec::Subcircuit;

pub struct Signatures;

impl ImportMapper<[Subcircuit], Vec<SubcircuitSignature>> for Signatures {
    type Error = io::Error;

    fn to_model(&self, records: &[Subcircuit]) -> io::Result<Vec<SubcircuitSignature>> {
        let mut names = BTreeSet::new();
        records
            .iter()
            .map(|record| {
                let problem = |why: &str| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "SPICE library line {} ({}): {why}",
                            record.line, record.name
                        ),
                    )
                };
                if record.name.trim().is_empty() || !names.insert(record.name.to_ascii_uppercase())
                {
                    return Err(problem("Missing or ambiguous subcircuit name."));
                }
                if record.nodes.is_empty() {
                    return Err(problem("A macro needs at least one terminal."));
                }
                let mut pins = BTreeSet::new();
                for node in &record.nodes {
                    if node.trim().is_empty() || !pins.insert(node.to_ascii_uppercase()) {
                        return Err(problem("Missing or duplicate terminal."));
                    }
                }
                let mut optional_terminals = Vec::new();
                for pin in &record.optional {
                    if pin.name.trim().is_empty()
                        || pin.default_node.trim().is_empty()
                        || !pins.insert(pin.name.to_ascii_uppercase())
                    {
                        return Err(problem("Missing or duplicate optional terminal."));
                    }
                    optional_terminals.push((pin.name.clone(), pin.default_node.clone()));
                }
                Ok(SubcircuitSignature {
                    optional_terminals,
                    name: record.name.clone(),
                    terminals: record.nodes.clone(),
                    defaults: record.parameters.clone(),
                })
            })
            .collect()
    }
}
