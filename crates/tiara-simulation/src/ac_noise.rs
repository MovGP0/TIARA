//! Thermal noise in the reciprocal linear subset of the AC solver.

use std::collections::BTreeMap;

use super::{
    Complex, Error, Excitations, eliminate, ends_of, frequency_matrix, nodes_of, read_netlist,
};
use crate::noise::{NoiseChannel, NoiseInput, NoiseInputKind};
use crate::spice_netlist::{GROUND, Netlist, VoltageOutput};

const BOLTZMANN: f64 = 1.380_649e-23;
const DEFAULT_TEMPERATURE_KELVIN: f64 = 300.15;

// The native compiler has already applied the value law to the resistor.
// Its TEMP field is the local Celsius temperature, including any offset.
fn resistor_noise(line: &str, name: &str, ohms: f64) -> Result<f64, Error> {
    if !ohms.is_finite() || ohms <= 0. {
        return Err(Error::Beyond(format!(
            "{name} has nonpositive resistance for thermal noise"
        )));
    }
    let mut temperatures = line.split_whitespace().skip(4).filter_map(|word| {
        let (key, value) = word.split_once('=')?;
        key.eq_ignore_ascii_case("TEMP").then_some(value)
    });
    let kelvin = if let Some(text) = temperatures.next() {
        let invalid = || Error::Beyond(format!("{name} has invalid TEMP for thermal noise"));
        let kelvin = text.parse::<f64>().map_err(|_| invalid())? + 273.15;
        if !kelvin.is_finite() || kelvin <= 0. || temperatures.next().is_some() {
            return Err(invalid());
        }
        kelvin
    } else {
        DEFAULT_TEMPERATURE_KELVIN
    };
    Ok((4.0 * BOLTZMANN * kelvin).sqrt() / ohms.sqrt())
}

#[derive(Clone, Copy)]
struct Endpoints(Option<usize>, Option<usize>);

impl Endpoints {
    fn of_probe(
        output: &VoltageOutput,
        nodes: &BTreeMap<String, usize>,
        branches: &BTreeMap<&str, usize>,
        current_monitors: &BTreeMap<String, String>,
    ) -> Result<Self, Error> {
        if let Some(branch) = current_monitors.get(&output.node) {
            // In the symmetric MNA system the current through an ideal
            // ammeter is the unknown of its zero-volt source. The adjoint
            // drive is one volt on that row, with all node RHSs zero.
            let index = branches.get(branch.as_str()).copied().ok_or_else(|| {
                Error::Beyond(format!("{} has no sensing branch {branch}", output.name))
            })?;
            return Ok(Self(Some(index), None));
        }
        let resolve = |node: &str| match (node, nodes.get(node)) {
            (GROUND, _) => Ok(None),
            (_, Some(&index)) => Ok(Some(index)),
            _ => Err(Error::Beyond(format!(
                "{} has an unavailable noise output node {node}",
                output.name,
            ))),
        };
        Ok(Self(resolve(&output.node)?, resolve(&output.reference)?))
    }

    fn difference(self, solution: &[Complex]) -> Complex {
        let value = |node: Option<usize>| node.map_or(Complex::ZERO, |at| solution[at]);
        value(self.0).minus(value(self.1))
    }
}

enum InputTransfer {
    VoltageBranch(usize),
    CurrentTerminals(Endpoints),
}

impl InputTransfer {
    fn gain(&self, reciprocal: &[Complex]) -> f64 {
        match *self {
            Self::VoltageBranch(at) => reciprocal[at].size(),
            Self::CurrentTerminals(terminals) => terminals.difference(reciprocal).size(),
        }
    }
}

/// Solve once per output and frequency with a unit current across the probe.
/// The symmetric MNA matrix gives the transfer from each resistor's Norton
/// source to that output as the reciprocal voltage across its terminals.
pub fn thermal_spectra(
    deck: &Netlist,
    input: &NoiseInput,
    outputs: &[VoltageOutput],
    frequencies: &[f64],
    current_monitors: &BTreeMap<String, String>,
) -> Result<Vec<NoiseChannel>, Error> {
    use crate::dc_solver::Part;

    let parts = read_netlist(deck)?;
    if !parts.iter().flat_map(ends_of).any(|node| node == GROUND) {
        return Err(Error::NoGround);
    }
    let nodes = nodes_of(&parts);
    let mut driving = Excitations::default();
    let mut branches = BTreeMap::new();
    let mut transfer = None;
    let mut resistors = Vec::new();
    let terminals = |part| {
        let [from, to] = ends_of(part);
        Endpoints(nodes.get(from).copied(), nodes.get(to).copied())
    };
    for (line, part) in deck.lines.iter().zip(&parts) {
        let name = line.split_whitespace().next().unwrap_or_default();
        let selected = name.eq_ignore_ascii_case(&input.name);
        match part {
            Part::Voltage { .. } => {
                branches.insert(name, nodes.len() + driving.voltages.len());
                if selected && input.kind == NoiseInputKind::Voltage {
                    transfer = Some(InputTransfer::VoltageBranch(
                        nodes.len() + driving.voltages.len(),
                    ));
                }
                driving.voltages.push(Complex::ZERO);
            }
            Part::Current { .. } => {
                if selected && input.kind == NoiseInputKind::Current {
                    transfer = Some(InputTransfer::CurrentTerminals(terminals(part)));
                }
                driving.currents.push(Complex::ZERO);
            }
            Part::Resistor { ohms, .. } => {
                resistors.push((terminals(part), resistor_noise(line, name, *ohms)?));
            }
            Part::Capacitor { .. } | Part::Inductor { .. } => {}
            Part::Diode { .. }
            | Part::Transistor { .. }
            | Part::Vccs { .. }
            | Part::Vcvs { .. } => {
                return Err(Error::Beyond(format!(
                    "{name} needs an external noise model"
                )));
            }
        }
    }
    let transfer = transfer
        .ok_or_else(|| Error::Beyond(format!("{} is unavailable as a noise input", input.name)))?;
    let output_nodes: Vec<_> = outputs
        .iter()
        .map(|output| Endpoints::of_probe(output, &nodes, &branches, current_monitors))
        .collect::<Result<_, _>>()?;
    let mut channels: Vec<_> = outputs
        .iter()
        .map(|output| NoiseChannel {
            name: output.name.clone(),
            output_kind: NoiseInputKind::Voltage,
            output_density: Vec::with_capacity(frequencies.len()),
            input_density: Vec::with_capacity(frequencies.len()),
        })
        .collect();
    for &frequency in frequencies {
        let passive = frequency_matrix(&parts, &driving, frequency, &nodes)?;
        let size = passive.len();
        for (&Endpoints(positive, reference), channel) in output_nodes.iter().zip(&mut channels) {
            let mut matrix = passive.clone();
            if let Some(node) = positive {
                matrix[node][size] = Complex::of(1.0);
            }
            if let Some(node) = reference {
                matrix[node][size] = matrix[node][size].minus(Complex::of(1.0));
            }
            let reciprocal = eliminate(matrix, size)?;
            let output = resistors
                .iter()
                .fold(0.0_f64, |sum, (terminals, current_density)| {
                    sum.hypot(terminals.difference(&reciprocal).size() * current_density)
                });
            let gain = transfer.gain(&reciprocal);
            let input = if gain == 0. {
                None
            } else {
                Some(output / gain)
            };
            if !output.is_finite() || input.is_some_and(|v| !v.is_finite()) || !gain.is_finite() {
                return Err(Error::DoesNotSettle);
            }
            channel.output_density.push(output);
            channel.input_density.push(input);
        }
    }
    Ok(channels)
}
