use std::f64::consts::SQRT_2;

use serde::Serialize;
use tiara_circuit::spice_netlist::{MeterBinding, Netlist};
use tiara_core::editor_settings::AcBaseFunction;
use tiara_simulation::ac_solver::{ImpedanceNetwork, PortImpedance};

use super::{AnalysisRun, analysis::display_exact_value, nodal_probe::branch_current};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PhasorDiagram {
    pub(super) frequency: f64,
    pub(super) basis: AcBaseFunction,
    pub(super) vectors: Vec<PhasorVector>,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct PhasorVector {
    pub(super) name: String,
    pub(super) unit: &'static str,
    pub(super) real: f64,
    pub(super) imaginary: f64,
    pub(super) amplitude: f64,
    pub(super) phase: Option<f64>,
}

pub(super) fn project(
    mut solution: AnalysisRun,
    circuit: tiara_simulation::instrument::CircuitId,
    netlist: &Netlist,
    meters: &[MeterBinding],
    frequency: f64,
    basis: AcBaseFunction,
) -> Result<AnalysisRun, String> {
    let point = solution.nodal_point(circuit)?;
    let mut impedance = None;
    let mut vectors = Vec::with_capacity(meters.len());
    for meter in meters {
        let (name, unit, (real, imaginary), scale) = match meter {
            MeterBinding::Voltage(output) => (
                &output.name,
                "V",
                point
                    .voltage(&output.node, &output.reference)
                    .map_err(|why| format!("{}: {why}", output.name))?,
                SQRT_2,
            ),
            MeterBinding::Current { name, branch } => {
                (name, "A", branch_current(&point, branch, name)?, SQRT_2)
            }
            MeterBinding::Power { voltage, branch } => {
                let name = &voltage.name;
                let (vr, vi) = point
                    .voltage(&voltage.node, &voltage.reference)
                    .map_err(|why| format!("{name}: {why}"))?;
                let (ir, ii) = branch_current(&point, branch, name)?;
                (
                    name,
                    "VA",
                    (vr.mul_add(ir, vi * ii), vi.mul_add(ir, -vr * ii)),
                    1.0,
                )
            }
            MeterBinding::Impedance(port) => {
                let network = impedance
                    .get_or_insert_with(|| ImpedanceNetwork::from_netlist(netlist, Some(frequency)))
                    .as_ref()
                    .map_err(|why| format!("{}: {why}", port.name))?;
                let value = network
                    .measure(port.terminals.each_ref().map(Option::as_deref))
                    .map_err(|why| format!("{}: {why}", port.name))?;
                let coordinates = match value {
                    PortImpedance::Short => (0.0, 0.0),
                    PortImpedance::Finite { impedance, .. } => {
                        (impedance.real, impedance.imaginary)
                    }
                    PortImpedance::Open => {
                        return Err(format!(
                            "{}: an open circuit has no finite impedance vector.",
                            port.name
                        ));
                    }
                };
                (&port.name, "Ω", coordinates, 1.0)
            }
        };
        let (real, imaginary) = (real * scale, imaginary * scale);
        let amplitude = real.hypot(imaginary);
        if !amplitude.is_finite() {
            return Err(format!("{name}: phasor amplitude is out of range."));
        }
        let phase = (amplitude != 0.0).then(|| imaginary.atan2(real).to_degrees());
        vectors.push(PhasorVector {
            name: name.clone(),
            unit,
            real,
            imaginary,
            amplitude,
            phase,
        });
    }
    solution.summary = format!(
        "{} Hz · {} basis · Peak voltage and current",
        display_exact_value(frequency),
        basis.name()
    );
    solution.phasor_diagram = Some(PhasorDiagram {
        frequency,
        basis,
        vectors,
    });
    Ok(solution)
}
