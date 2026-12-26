//! Resolve probes without changing their loading or substituting other quantities.
use super::{BTreeMap, Document, Netlist, VoltageOutput, spice_netlist};
use crate::spice_netlist::MeterBinding;

pub(super) fn resolve(
    document: &Document,
    deck: &Netlist,
) -> Result<(Vec<VoltageOutput>, BTreeMap<String, String>), String> {
    let mut outputs = Vec::new();
    let mut monitors = BTreeMap::new();
    for meter in spice_netlist::phasor_meters(document)? {
        match meter {
            MeterBinding::Voltage(output) => outputs.push(output),
            MeterBinding::Current { name, branch } => {
                let node = format!("TIARA_NOISE_{}", outputs.len());
                let sensor = format!("H_{node}");
                if deck
                    .lines
                    .iter()
                    .flat_map(|line| line.split_whitespace())
                    .any(|token| {
                        token.eq_ignore_ascii_case(&node) || token.eq_ignore_ascii_case(&sensor)
                    })
                {
                    return Err(format!(
                        "{name} has a conflicting noise monitor name {node}."
                    ));
                }
                monitors.insert(node.clone(), branch);
                outputs.push(VoltageOutput {
                    name,
                    node,
                    reference: "0".into(),
                });
            }
            MeterBinding::Power { voltage, .. } => {
                return Err(format!(
                    "Power meter {} cannot report a supported Noise Analysis quantity.",
                    voltage.name
                ));
            }
            MeterBinding::Impedance(port) => {
                return Err(format!(
                    "Impedance meter {} needs an active test source and cannot measure passive noise.",
                    port.name
                ));
            }
        }
    }
    Ok((outputs, monitors))
}
