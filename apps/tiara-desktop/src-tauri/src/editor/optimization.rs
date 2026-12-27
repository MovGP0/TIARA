use serde::Serialize;
use tiara_circuit::schematic_document::{Document, Part, ScopeStep};
use tiara_circuit::spice_netlist::{self, Netlist};
use tiara_simulation::optimizer::{self, Goal};

use super::Editor;

mod ac;
mod thermal;
pub use ac::{
    AcOptimizationDraft, AcOptimizationInfo, AcOptimizationReport, CompletedAcOptimization,
    PreparedAcOptimization,
};
pub use thermal::{
    CompletedTemperatureOptimization, PreparedTemperatureOptimization,
    TemperatureOptimizationDraft, TemperatureOptimizationInfo,
};

#[derive(Debug, Default)]
pub(super) struct OptimizationState {
    last: Option<CompletedOptimization>,
    ac_session: Option<ac::Session>,
    last_ac: Option<CompletedAcOptimization>,
    temperature_session: Option<thermal::Session>,
    last_temperature: Option<CompletedTemperatureOptimization>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizationReport {
    pub control: String,
    pub target: String,
    pub node: String,
    pub goal: f64,
    pub from: f64,
    pub to: f64,
    pub value: f64,
    pub reached: f64,
    pub text: String,
}

#[derive(Debug, Clone)]
struct OptimizationSource {
    generation: u64,
    project: Document,
    scope: Document,
    path: Vec<ScopeStep>,
    target: u32,
    control: u32,
}

impl OptimizationSource {
    fn is_current(&self, editor: &Editor) -> bool {
        editor.document_generation == self.generation
            && editor.sheet.scope_path() == self.path
            && editor.sheet.document().same_contents(&self.scope)
            && editor.sheet.project_document().same_contents(&self.project)
            && editor
                .optimization_target()
                .is_some_and(|pick| pick.id == self.target)
            && editor
                .control_object()
                .is_some_and(|pick| pick.id == self.control)
    }
}

#[derive(Debug, Clone)]
pub struct PreparedOptimization {
    source: OptimizationSource,
    netlist: Netlist,
    control: String,
    target: String,
    goal: Goal,
    from: f64,
    to: f64,
}

#[derive(Debug)]
pub struct CompletedOptimization {
    source: OptimizationSource,
    report: OptimizationReport,
}

// Pasted parts can share a caption. Resolve the selected identity before
// matching a solver card, keeping the previous names for custom components.
fn control_name(document: &Document, part: &Part) -> String {
    spice_netlist::element_reference(document, part).unwrap_or_else(|| {
        if part.label.is_empty() {
            part.kind.clone()
        } else {
            part.label.clone()
        }
    })
}

impl Editor {
    /// Captures the main-reference DC search without changing the circuit.
    /// # Errors
    /// Refuses missing choices, unsupported parts, invalid values and ranges.
    pub fn prepare_dc_optimization(&self) -> Result<PreparedOptimization, String> {
        self.prepare_voltage_control(true)
    }

    fn prepare_voltage_control(&self, read_goal: bool) -> Result<PreparedOptimization, String> {
        if self.native_file {
            return Err("Native circuit optimization remains disabled in this draft.".into());
        }
        let target = self
            .optimization_target()
            .ok_or("Choose an optimization target with Select Optimization Target.")?;
        let control = self
            .control_object()
            .ok_or("Choose a control component with Select Control Object.")?;
        let netlist = spice_netlist::of(self.sheet.document(), "TIARA DC optimization");
        if !netlist.wanting.is_empty() {
            return Err(netlist.wanting.join("\n"));
        }
        let node = target
            .node
            .filter(|node| {
                node != spice_netlist::GROUND
                    && netlist.lines.iter().any(|line| {
                        line.split_whitespace()
                            .skip(1)
                            .take(2)
                            .any(|name| name == node)
                    })
            })
            .ok_or("Choose an optimization target with a non-ground SPICE signal node.")?;
        let parts = self.sheet.document().parts();
        let target_part = parts
            .iter()
            .find(|part| part.id.number() == target.id)
            .ok_or("The optimization target is missing.")?;
        let control_part = parts
            .iter()
            .find(|part| part.id.number() == control.id)
            .ok_or("The control component is missing.")?;
        let name = control_name(self.sheet.document(), control_part);
        if netlist
            .lines
            .iter()
            .filter(|line| {
                line.split_whitespace()
                    .next()
                    .is_some_and(|word| word.eq_ignore_ascii_case(&name))
            })
            .count()
            != 1
        {
            return Err(format!(
                "Control {name} must have one unique emitted SPICE name."
            ));
        }
        if !matches!(
            name.as_bytes().first().map(u8::to_ascii_uppercase),
            Some(b'R' | b'V' | b'I')
        ) {
            return Err(format!(
                "Control {name} is beyond the DC optimizer; choose a resistor or independent source."
            ));
        }
        let value = if read_goal {
            number(
                &target_part.value,
                &format!("Target {} voltage goal", target.label),
            )?
        } else {
            0.0
        };
        let now = number(&control_part.value, &format!("Control {name} value"))?;
        let (from, to) = (now / 1e3, now * 1e3);
        if !(from > 0.0 && to > from && to.is_finite()) {
            return Err(format!(
                "Control {name} needs a positive value with a finite search range from value/1000 to value*1000."
            ));
        }
        Ok(PreparedOptimization {
            source: OptimizationSource {
                generation: self.document_generation,
                project: self.sheet.project_document(),
                scope: self.sheet.document().clone(),
                path: self.sheet.scope_path(),
                target: target.id,
                control: control.id,
            },
            netlist,
            control: name,
            target: target.label,
            goal: Goal { node, value },
            from,
            to,
        })
    }

    /// Publishes a suggestion only for the unchanged circuit and both choices.
    /// # Errors
    /// A stale completion retains the last successful report.
    pub fn finish_dc_optimization(
        &mut self,
        result: CompletedOptimization,
    ) -> Result<OptimizationReport, String> {
        if !result.source.is_current(self) {
            return Err(
                "The circuit, scope, target or control object changed. Run DC Optimization again."
                    .into(),
            );
        }
        let report = result.report.clone();
        self.optimization.last = Some(result);
        Ok(report)
    }

    #[must_use]
    pub fn optimization_result(&self) -> Option<&OptimizationReport> {
        self.optimization.last.as_ref().map(|last| &last.report)
    }

    #[must_use]
    pub fn optimization_result_is_current(&self) -> bool {
        self.optimization
            .last
            .as_ref()
            .is_some_and(|last| last.source.is_current(self))
    }
}

impl PreparedOptimization {
    /// Runs the core DC search without holding the editor lock.
    /// # Errors
    /// Returns named solver/refusal errors and rejects invalid numeric results.
    pub fn execute(self) -> Result<CompletedOptimization, String> {
        let found =
            optimizer::optimise(&self.netlist, &self.control, &self.goal, self.from, self.to)
                .map_err(|error| {
                    format!(
                        "DC Optimization of {} toward V({}) = {} V: {error}",
                        self.control, self.goal.node, self.goal.value
                    )
                })?;
        if !found.value.is_finite()
            || !found.reached.is_finite()
            || !(self.from..=self.to).contains(&found.value)
        {
            return Err(
                "DC Optimization did not yield a finite result inside the search range.".into(),
            );
        }
        let text = format!(
            "DC Optimization\nSuggested {} = {:.9e}\nTarget {}: V({})\nVoltage goal from the target component value: {:.9e} V\nReached: {:.9e} V\nSearch range: {:.9e} to {:.9e}\n\nEnter the suggested control value in Properties to use it.",
            self.control,
            found.value,
            self.target,
            self.goal.node,
            self.goal.value,
            found.reached,
            self.from,
            self.to
        );
        Ok(CompletedOptimization {
            source: self.source,
            report: OptimizationReport {
                control: self.control,
                target: self.target,
                node: self.goal.node,
                goal: self.goal.value,
                from: self.from,
                to: self.to,
                value: found.value,
                reached: found.reached,
                text,
            },
        })
    }
}

fn number(text: &str, field: &str) -> Result<f64, String> {
    let value =
        tiara_circuit::expression::evaluate(text).map_err(|error| format!("{field}: {error}"))?;
    if !value.is_finite() {
        return Err(format!("{field} must be finite."));
    }
    Ok(value)
}

#[cfg(test)]
#[path = "optimization_tests.rs"]
mod optimization_tests;
