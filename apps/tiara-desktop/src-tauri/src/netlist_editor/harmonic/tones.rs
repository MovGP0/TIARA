use super::{Diagnostic, Report, ResultData, diagnostic};
use serde::{Deserialize, Serialize};
use tiara_core::{
    analysis_request::{AcTransferSettings, Spacing, StartingPoint},
    editable_netlist::Program,
    spice_netlist::{GROUND, VoltageOutput},
};
use tiara_simulation::multisine;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Tones {
    source: Option<String>,
    output: Option<String>,
    start_frequency: String,
    end_frequency: String,
    points: String,
    sweep_type: Spacing,
    amplitude: String,
    cycles: u32,
    settling: String,
    starting_point: StartingPoint,
    impulse_width: Option<String>,
}

impl Default for Tones {
    fn default() -> Self {
        Self {
            source: None,
            output: None,
            start_frequency: "1k".into(),
            end_frequency: "4k".into(),
            points: "4".into(),
            sweep_type: Spacing::Linear,
            amplitude: "10m".into(),
            cycles: 2,
            settling: "1m".into(),
            starting_point: StartingPoint::CalculateOperatingPoint,
            impulse_width: None,
        }
    }
}

// The multisine driver replaces one source in a compiled deck, so it
// cannot apply overrides that live only in the model-binding solver.
fn validate(program: &Program) -> Result<(), Diagnostic> {
    if super::super::unsupported_overrides(program) {
        return Err(diagnostic(
            "AC Multisine cannot apply these .OPTIONS overrides.",
        ));
    }
    if !program.models.is_empty() {
        return Err(diagnostic("AC Multisine cannot bind .MODEL declarations."));
    }
    if let Some(part) = program.elements.iter().find(|p| {
        p.reference.text.starts_with(['R', 'r', 'C', 'c', 'L', 'l']) && p.arguments.len() > 1
    }) {
        return Err(Diagnostic {
            bytes: part.bytes.clone(),
            message: format!(
                "AC Multisine cannot apply extra parameters on {}.",
                part.reference.text
            ),
        });
    }
    Ok(())
}

impl Tones {
    pub(super) fn solve(
        &self,
        program: &Program,
        report: &mut Report,
    ) -> Result<String, Diagnostic> {
        validate(program)?;
        let mut seen = std::collections::BTreeSet::new();
        for element in &program.elements {
            if element.reference.text.starts_with(['V', 'v']) {
                report.sources.push(element.reference.text.clone());
            }
            for node in &element.nodes {
                if node.text != GROUND && seen.insert(node.text.to_ascii_uppercase()) {
                    report.nodes.push(node.text.clone());
                }
            }
        }
        if report.sources.is_empty() || report.nodes.is_empty() {
            return Err(diagnostic(
                "AC Multisine needs an independent voltage source and a non-ground node.",
            ));
        }
        if self.source.is_none() && self.output.is_none() {
            return Ok("Select the source and output node for AC Multisine.".into());
        }
        let select = |choices: &[String], name: Option<&str>, field: &str| {
            choices
                .iter()
                .find(|s| s.eq_ignore_ascii_case(name.unwrap_or_default()))
                .cloned()
                .ok_or_else(|| diagnostic(format!("Choose an available {field}.")))
        };
        let source = select(&report.sources, self.source.as_deref(), "voltage source")?;
        let node = select(&report.nodes, self.output.as_deref(), "output node")?;
        let settings = multisine::Settings {
            sweep: AcTransferSettings {
                start_frequency: self.start_frequency.clone(),
                end_frequency: self.end_frequency.clone(),
                points: self.points.clone(),
                sweep_type: self.sweep_type,
                ..AcTransferSettings::default()
            },
            source,
            amplitude: self.amplitude.clone(),
            cycles: self.cycles,
            settling: self.settling.clone(),
            starting_point: self.starting_point,
            impulse_width: self.impulse_width.clone(),
        };
        let output = VoltageOutput {
            name: node.clone(),
            node,
            reference: GROUND.into(),
        };
        let table = settings
            .run(&program.netlist, &[output])
            .map_err(diagnostic)?;
        let message = format!("AC Multisine at {} frequencies.", table.rows.len());
        report.result = Some(ResultData::Response { rows: table.rows });
        Ok(message)
    }
}
