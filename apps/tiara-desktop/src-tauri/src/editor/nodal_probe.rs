use std::f64::consts::SQRT_2;

use super::context::meter_channel;
use serde::{Deserialize, Serialize};
use tiara_circuit::{
    schematic_document::{Id, Point},
    spice_netlist::{self, MeterBinding, VoltageOutput},
};
use tiara_core::editor_settings::AcBaseFunction;
use tiara_simulation::ac_solver::ComplexQuantity;
use tiara_simulation::instrument::{CircuitId, NodalPoint, PointReading, Port};

use super::{AnalysisRun, Editor, analysis::RunTable, context::DocumentContext};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NodalProbeTarget {
    pub result_id: String,
    pub at: Point,
    pub wire: Option<Id>,
    pub part: Option<Id>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NodalVoltageReading {
    Dc {
        node: String,
        voltage: f64,
    },
    Ac {
        node: String,
        #[serde(flatten)]
        reading: AcPhasorReading,
    },
    DcMeter {
        meter: String,
        unit: &'static str,
        value: f64,
    },
    AcMeter {
        meter: String,
        unit: &'static str,
        #[serde(flatten)]
        reading: AcPhasorReading,
    },
    AcPower {
        meter: String,
        frequency: f64,
        watts: f64,
        vars: f64,
        #[serde(rename = "voltAmperes")]
        volt_amperes: f64,
        phase: Option<f64>,
        #[serde(rename = "powerFactor")]
        power_factor: Option<f64>,
    },
    Impedance {
        meter: String,
        frequency: Option<f64>,
        impedance: Option<ComplexQuantity>,
        admittance: Option<ComplexQuantity>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcPhasorReading {
    pub frequency: f64,
    pub rms: f64,
    pub peak: f64,
    pub real: f64,
    pub imaginary: f64,
    pub basis: AcBaseFunction,
    pub phase: Option<f64>,
    pub reference: Option<String>,
    pub relative_phase: Option<f64>,
}

#[derive(Debug)]
pub(super) struct AcNodalProbe {
    pub(super) basis: AcBaseFunction,
    pub(super) reference: Option<(String, f64)>,
}

impl AcNodalProbe {
    fn phasor(
        &self,
        table: &RunTable,
        label: &str,
        rms: f64,
        angle: Option<f64>,
    ) -> Result<AcPhasorReading, String> {
        let frequency = sample(table, "frequency").ok_or("The AC result has no frequency.")?;
        let peak = rms * SQRT_2;
        if !peak.is_finite() {
            return Err(format!("The peak reading for {label} is out of range."));
        }
        let phase = angle.map(signed_phase);
        let relative_phase = phase
            .zip(self.reference.as_ref())
            .map(|(phase, (_, source))| signed_phase(phase - source));
        let (sine, cosine) = phase.unwrap_or(0.0).to_radians().sin_cos();
        Ok(AcPhasorReading {
            frequency,
            rms,
            peak,
            real: peak * cosine,
            imaginary: peak * sine,
            basis: self.basis,
            phase,
            reference: self.reference.as_ref().map(|(name, _)| name.clone()),
            relative_phase,
        })
    }
}

pub(super) fn signed_phase(degrees: f64) -> f64 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

#[derive(Debug)]
pub(super) enum ProbeKind {
    Dc,
    Ac(AcNodalProbe),
}

#[derive(Debug)]
pub(super) struct NodalProbeSource {
    result_id: String,
    context: DocumentContext,
    kind: ProbeKind,
}

impl NodalProbeSource {
    pub(super) fn new(editor: &Editor, result_id: &str, kind: ProbeKind) -> Self {
        Self {
            result_id: result_id.to_owned(),
            context: DocumentContext::capture(editor),
            kind,
        }
    }

    fn read(&self, node: String, table: &RunTable) -> Result<NodalVoltageReading, String> {
        let voltage = node_voltage(table, &node)?;
        let ProbeKind::Ac(probe) = &self.kind else {
            return Ok(NodalVoltageReading::Dc { node, voltage });
        };
        let phase = if voltage == 0.0 {
            None
        } else {
            Some(
                sample(table, &format!("P({node})"))
                    .ok_or_else(|| format!("This result has no phase for node {node}."))?,
            )
        };
        let reading = probe.phasor(table, &format!("node {node}"), voltage, phase)?;
        Ok(NodalVoltageReading::Ac { node, reading })
    }

    fn read_meter(
        &self,
        id: Id,
        binding: MeterBinding,
        page: &AnalysisRun,
    ) -> Result<NodalVoltageReading, String> {
        let (meter, port) = match binding {
            MeterBinding::Voltage(output) => (
                output.name,
                Port::Terminals([Some(output.node), Some(output.reference)]),
            ),
            MeterBinding::Current { name, branch } => (name, Port::Branch(branch)),
            MeterBinding::Power { voltage, branch } => {
                return self.read_power(voltage, &branch, page);
            }
            MeterBinding::Impedance(port) => return self.read_impedance(id, port.name, page),
        };
        let circuit = self.context.circuit();
        let connection = circuit.connect(meter_channel(circuit, id), port)?;
        let reading = page
            .nodal_point(circuit)?
            .read(&connection)
            .map_err(|why| {
                if matches!(connection.port(), Port::Branch(_)) {
                    format!("This result has no current for meter {meter}. {why}")
                } else {
                    why
                }
            })?;
        let (unit, (real, imaginary)) = match reading {
            PointReading::DcVolts(value) => ("V", (value, 0.0)),
            PointReading::DcAmperes(value) => ("A", (value, 0.0)),
            PointReading::AcVolts { rms, .. } => ("V", rms),
            PointReading::AcAmperes { rms, .. } => ("A", rms),
        };
        let ProbeKind::Ac(probe) = &self.kind else {
            return Ok(NodalVoltageReading::DcMeter {
                meter,
                unit,
                value: real,
            });
        };
        let rms = real.hypot(imaginary);
        let angle = (rms != 0.0).then(|| imaginary.atan2(real).to_degrees());
        Ok(NodalVoltageReading::AcMeter {
            reading: probe.phasor(&page.table, &meter, rms, angle)?,
            meter,
            unit,
        })
    }

    fn read_impedance(
        &self,
        id: Id,
        meter: String,
        page: &AnalysisRun,
    ) -> Result<NodalVoltageReading, String> {
        let value = page
            .nodal
            .impedances
            .get(&id)
            .ok_or_else(|| format!("This result has no reading for {meter}."))?
            .as_ref()
            .map_err(|why| format!("{meter}: {why}"))?;
        let frequency = match self.kind {
            ProbeKind::Dc => None,
            ProbeKind::Ac(_) => {
                Some(sample(&page.table, "frequency").ok_or("The AC result has no frequency.")?)
            }
        };
        let (impedance, admittance) = value.quantities();
        Ok(NodalVoltageReading::Impedance {
            meter,
            frequency,
            impedance,
            admittance,
        })
    }

    fn read_power(
        &self,
        output: VoltageOutput,
        branch: &str,
        page: &AnalysisRun,
    ) -> Result<NodalVoltageReading, String> {
        let point = page.nodal_point(self.context.circuit())?;
        let (vr, vi) = point.voltage(&output.node, &output.reference)?;
        let (ir, ii) = branch_current(&point, branch, &output.name)?;
        let watts = vr.mul_add(ir, vi * ii);
        let vars = vi.mul_add(ir, -vr * ii);
        let volt_amperes = watts.hypot(vars);
        let meter = output.name;
        if !volt_amperes.is_finite() {
            return Err(format!("The power reading for {meter} is out of range."));
        }
        if matches!(self.kind, ProbeKind::Dc) {
            return Ok(NodalVoltageReading::DcMeter {
                meter,
                unit: "W",
                value: watts,
            });
        }
        let frequency =
            sample(&page.table, "frequency").ok_or("The AC result has no frequency.")?;
        let (phase, power_factor) = if volt_amperes == 0.0 {
            (None, None)
        } else {
            (
                Some(vars.atan2(watts).to_degrees()),
                Some(watts / volt_amperes),
            )
        };
        Ok(NodalVoltageReading::AcPower {
            meter,
            frequency,
            watts,
            vars,
            volt_amperes,
            phase,
            power_factor,
        })
    }
}

impl AnalysisRun {
    pub(super) fn nodal_point(&self, circuit: CircuitId) -> Result<NodalPoint<'_>, String> {
        NodalPoint::new(
            circuit,
            &self.table.columns,
            &self.table.rows,
            &self.nodal.currents,
        )
    }
}

pub(super) fn branch_current(
    point: &NodalPoint<'_>,
    branch: &str,
    meter: &str,
) -> Result<(f64, f64), String> {
    point
        .current(branch)
        .map_err(|_| format!("This result has no current for meter {meter}."))
}

fn node_voltage(table: &RunTable, node: &str) -> Result<f64, String> {
    if node == spice_netlist::GROUND {
        return Ok(0.0);
    }
    sample(table, &format!("V({node})"))
        .ok_or_else(|| format!("This result has no voltage for node {node}."))
}

fn sample(table: &RunTable, name: &str) -> Option<f64> {
    let [row] = table.rows.as_slice() else {
        return None;
    };
    let index = table
        .columns
        .iter()
        .position(|column| column.eq_ignore_ascii_case(name))?;
    row.get(index).copied().filter(|value| value.is_finite())
}

impl Editor {
    pub(super) fn nodal_probe_page(&self) -> Option<&str> {
        self.current_nodal_probe().map(|(_, page)| page.id.as_str())
    }

    fn current_nodal_probe(&self) -> Option<(&NodalProbeSource, &AnalysisRun)> {
        let source = self.nodal_probe.as_ref()?;
        let page = self.result_pages.current()?;
        (page.id == source.result_id && source.context.is_current(self)).then_some((source, page))
    }

    /// Reads the last nodal solution at a terminal, junction or wire.
    ///
    /// # Errors
    /// Rejects stale circuits or results and names missing solver samples.
    pub fn probe_nodal_voltage(
        &self,
        target: &NodalProbeTarget,
    ) -> Result<Option<NodalVoltageReading>, String> {
        let changed = "The circuit or result changed. Run nodal analysis again.";
        let (source, page) = self
            .current_nodal_probe()
            .filter(|(_, page)| page.id == target.result_id)
            .ok_or(changed)?;
        let document = self.sheet.document();
        if let Some((id, binding)) = target
            .part
            .and_then(|id| spice_netlist::meter_at(document, id).map(|binding| (id, binding)))
        {
            return source.read_meter(id, binding?, page).map(Some);
        }
        // A source body reads branch current in card polarity. Picking one
        // of its terminals or a wire still measures the voltage there.
        if let Some(id) = target.part
            && target.wire.is_none()
            && let Some(binding) = page.nodal.dc_sources.get(&id)
            && let Some(part) = document.parts().iter().find(|part| part.id == id)
            && !part.joins().contains(&target.at)
        {
            return source.read_meter(id, binding.clone(), page).map(Some);
        }
        let Some(node) = spice_netlist::probe_node(document, target.at, target.wire) else {
            return Ok(None);
        };
        source.read(node, &page.table).map(Some)
    }
}
