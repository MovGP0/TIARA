use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::spice_netlist::{self, Netlist};
use tiara_simulation::ac_optimizer::{self, Goal};

use super::{Editor, OptimizationSource, number};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcOptimizationDraft {
    pub node: String,
    pub frequency: String,
    pub magnitude: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcOptimizationInfo {
    pub session: String,
    pub document_id: String,
    pub control: String,
    pub unit: String,
    pub target: String,
    pub nodes: Vec<String>,
    pub draft: AcOptimizationDraft,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcOptimizationReport {
    pub control: String,
    pub target: String,
    pub node: String,
    pub frequency: f64,
    pub magnitude: f64,
    pub from: f64,
    pub to: f64,
    pub value: f64,
    pub reached: f64,
    pub text: String,
}

#[derive(Debug)]
pub(super) struct Session {
    token: String,
    source: OptimizationSource,
    netlist: Netlist,
    control: String,
    target: String,
    nodes: Vec<String>,
}

#[derive(Debug)]
pub struct PreparedAcOptimization {
    source: OptimizationSource,
    session: String,
    netlist: Netlist,
    control: String,
    target: String,
    goal: Goal,
    from: f64,
    to: f64,
}

#[derive(Debug)]
pub struct CompletedAcOptimization {
    source: OptimizationSource,
    session: String,
    report: AcOptimizationReport,
}

impl Editor {
    /// Capture the circuit and scoped choices for an AC optimization dialog.
    ///
    /// # Errors
    /// Refuses unsupported circuits, missing choices and invalid default brackets.
    pub fn open_ac_optimization(&mut self) -> Result<AcOptimizationInfo, String> {
        if self.native_file {
            return Err("Native circuit optimization remains disabled in this draft.".into());
        }
        let target = self
            .optimization_target()
            .ok_or("Choose an optimization target with Select Optimization Target.")?;
        let control = self
            .control_object()
            .ok_or("Choose a control component with Select Control Object.")?;
        let netlist = spice_netlist::of(self.sheet.document(), "TIARA AC optimization");
        let nodes = ac_optimizer::output_nodes(&netlist).map_err(|error| error.to_string())?;
        let part = self
            .sheet
            .document()
            .parts()
            .iter()
            .find(|part| part.id.number() == control.id)
            .ok_or("The control component is missing.")?;
        let name = if part.label.is_empty() {
            &part.kind
        } else {
            &part.label
        };
        let unit = match name.as_bytes().first().map(u8::to_ascii_uppercase) {
            Some(b'R') => "ohm",
            Some(b'L') => "H",
            Some(b'C') => "F",
            _ => {
                return Err(format!(
                    "AC control {name} is unsupported; choose R, L or C."
                ));
            }
        };
        let now = finite(&part.value, "Control value")?;
        let (from, to) = (now / 1e3, now * 1e3);
        if !(from > 0.0 && to > from && to.is_finite()) {
            return Err("The control value needs a positive, finite search bracket. Change its value in Properties.".into());
        }
        let selected = target
            .node
            .filter(|node| nodes.contains(node))
            .or_else(|| nodes.first().cloned())
            .ok_or("The circuit has no AC output nodes.")?;
        let token = format!(
            "ac-optimization-{}",
            NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
        );
        let info = AcOptimizationInfo {
            session: token.clone(),
            document_id: format!("document-{}", self.document_generation),
            control: name.clone(),
            unit: unit.into(),
            target: target.label.clone(),
            nodes: nodes.clone(),
            draft: AcOptimizationDraft {
                node: selected,
                frequency: String::new(),
                magnitude: String::new(),
                from: from.to_string(),
                to: to.to_string(),
            },
        };
        self.optimization.ac_session = Some(Session {
            token,
            source: OptimizationSource {
                generation: self.document_generation,
                project: self.sheet.project_document(),
                scope: self.sheet.document().clone(),
                path: self.sheet.scope_path(),
                target: target.id,
                control: control.id,
            },
            netlist,
            control: name.clone(),
            target: target.label,
            nodes,
        });
        Ok(info)
    }

    /// Prepare an owned AC search without changing retained analysis settings.
    ///
    /// # Errors
    /// Refuses stale sessions, changed circuits or choices, and invalid input.
    pub fn prepare_ac_optimization(
        &self,
        token: &str,
        draft: &AcOptimizationDraft,
    ) -> Result<PreparedAcOptimization, String> {
        let session = self
            .optimization
            .ac_session
            .as_ref()
            .filter(|session| session.token == token)
            .ok_or("This AC Optimization session is no longer active.")?;
        if !session.source.is_current(self) {
            return Err(
                "The circuit, scope, target or control changed. Reopen AC Optimization.".into(),
            );
        }
        if !session.nodes.contains(&draft.node) {
            return Err("Choose an available non-ground output node.".into());
        }
        let frequency = finite(&draft.frequency, "Frequency")?;
        let magnitude = finite(&draft.magnitude, "Voltage magnitude goal")?;
        let from = finite(&draft.from, "Lower control value")?;
        let to = finite(&draft.to, "Upper control value")?;
        if frequency <= 0.0 || magnitude < 0.0 || from <= 0.0 || to <= from {
            return Err("Use a positive frequency, a non-negative voltage magnitude, and 0 < lower control value < upper control value.".into());
        }
        Ok(PreparedAcOptimization {
            source: session.source.clone(),
            session: token.into(),
            netlist: session.netlist.clone(),
            control: session.control.clone(),
            target: session.target.clone(),
            goal: Goal {
                node: draft.node.clone(),
                frequency,
                magnitude,
            },
            from,
            to,
        })
    }

    /// Publish a suggestion only for its unchanged dialog and source circuit.
    ///
    /// # Errors
    /// A stale completion leaves the previous report intact.
    pub fn finish_ac_optimization(
        &mut self,
        completed: CompletedAcOptimization,
    ) -> Result<AcOptimizationReport, String> {
        if !completed.source.is_current(self)
            || self
                .optimization
                .ac_session
                .as_ref()
                .is_none_or(|session| session.token != completed.session)
        {
            return Err(
                "The AC Optimization session or circuit changed. Reopen AC Optimization.".into(),
            );
        }
        let report = completed.report.clone();
        self.optimization.last_ac = Some(completed);
        self.optimization.ac_session = None;
        Ok(report)
    }

    pub fn cancel_ac_optimization(&mut self, token: &str) {
        if self
            .optimization
            .ac_session
            .as_ref()
            .is_some_and(|session| session.token == token)
        {
            self.optimization.ac_session = None;
        }
    }

    #[must_use]
    pub fn ac_optimization_result(&self) -> Option<&AcOptimizationReport> {
        self.optimization
            .last_ac
            .as_ref()
            .map(|completed| &completed.report)
    }
}

impl PreparedAcOptimization {
    /// Calculate the complex AC response outside the editor lock.
    ///
    /// # Errors
    /// Refuses unbracketed targets, unsupported circuits and invalid solver output.
    pub fn execute(self) -> Result<CompletedAcOptimization, String> {
        let found =
            ac_optimizer::optimise(&self.netlist, &self.control, &self.goal, self.from, self.to)
                .map_err(|error| {
                    format!(
                        "AC Optimization of {} at {} Hz: {error}",
                        self.control, self.goal.frequency
                    )
                })?;
        if !found.value.is_finite()
            || !found.reached.is_finite()
            || !(self.from..=self.to).contains(&found.value)
        {
            return Err(
                "AC Optimization did not yield a finite result inside the search range.".into(),
            );
        }
        let text = format!(
            "AC Optimization\nSuggested {} = {:.9e} {}\nTarget component: {}\nOutput: |V({})| at {:.9e} Hz\nVoltage magnitude goal: {:.9e} V\nReached: {:.9e} V\nSearch range: {:.9e} to {:.9e}\n\nEnter the suggested control value in Properties to use it.",
            self.control,
            found.value,
            match self.control.as_bytes().first().map(u8::to_ascii_uppercase) {
                Some(b'R') => "ohm",
                Some(b'L') => "H",
                _ => "F",
            },
            self.target,
            self.goal.node,
            self.goal.frequency,
            self.goal.magnitude,
            found.reached,
            self.from,
            self.to
        );
        Ok(CompletedAcOptimization {
            source: self.source,
            session: self.session,
            report: AcOptimizationReport {
                control: self.control,
                target: self.target,
                node: self.goal.node,
                frequency: self.goal.frequency,
                magnitude: self.goal.magnitude,
                from: self.from,
                to: self.to,
                value: found.value,
                reached: found.reached,
                text,
            },
        })
    }
}

fn finite(text: &str, field: &str) -> Result<f64, String> {
    if text.len() > 256 {
        return Err(format!("{field} is too long."));
    }
    number(text, field)
}

#[cfg(test)]
mod tests;
