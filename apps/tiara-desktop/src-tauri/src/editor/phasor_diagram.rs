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

/// Reconstruct physical steady-state waveforms from peak phasors. Power
/// and impedance are complex ratios/products, not peak waveform samples.
pub(super) fn time_function(mut run: AnalysisRun, cycles: u32) -> Result<AnalysisRun, String> {
    const SAMPLES: u32 = 128;
    let diagram = run.phasor_diagram.take().ok_or("Missing AC solution")?;
    let count = cycles * SAMPLES;
    if diagram.vectors.len().saturating_mul(count as usize + 1) > 2_000_000 {
        return Err(
            "AC Time Function has too many samples. Select fewer cycles or outputs.".into(),
        );
    }
    let period = diagram.frequency.recip();
    if !(period > 0.0 && (period * f64::from(cycles)).is_finite()) {
        return Err("AC period is outside the supported time range.".into());
    }
    run.table.columns = vec!["Time (s)".into()];
    for vector in &diagram.vectors {
        if !matches!(vector.unit, "V" | "A") {
            return Err(format!(
                "{} is a {} measurement. AC Time Function requires voltage or current.",
                vector.name, vector.unit
            ));
        }
        run.table
            .columns
            .push(format!("{} ({})", vector.name, vector.unit));
    }
    run.table.rows = (0..=count)
        .map(|i| {
            let turns = f64::from(i) / f64::from(SAMPLES);
            let phase = std::f64::consts::TAU * turns.fract();
            let (sin, cos) = phase.sin_cos();
            let mut row = Vec::with_capacity(run.table.columns.len());
            row.push(period * turns);
            row.extend(diagram.vectors.iter().map(|v| match diagram.basis {
                AcBaseFunction::Cosine => v.real.mul_add(cos, -v.imaginary * sin),
                AcBaseFunction::Sine => v.real.mul_add(sin, v.imaginary * cos),
            }));
            row
        })
        .collect();
    run.domain = "time";
    run.plots = None;
    run.nodal = super::analysis::NodalSamples::default();
    run.summary = format!(
        "{} Hz · {} cycles · Steady state",
        display_exact_value(diagram.frequency),
        cycles
    );
    Ok(run)
}
