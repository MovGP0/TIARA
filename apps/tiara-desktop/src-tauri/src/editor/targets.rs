use std::collections::BTreeMap;

use serde::Serialize;
use tiara_circuit::schematic_document::{Id, ScopeStep};

use super::{Editor, Snapshot};

#[derive(Debug, Default)]
pub(super) struct Targets {
    optimization: BTreeMap<Vec<ScopeStep>, Id>,
    control: BTreeMap<Vec<ScopeStep>, Id>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OptimizationTarget {
    pub id: u32,
    pub label: String,
    pub node: Option<String>,
}

impl Editor {
    /// Chooses a visible component independently of ordinary selection.
    /// # Errors
    /// Missing IDs and non-component targets leave the previous choice intact.
    pub fn set_optimization_target(&mut self, id: Option<u32>) -> Result<Snapshot, String> {
        let part = self.visible_pick(id, "optimization target")?;
        let scope = self.sheet.scope_path();
        if let Some(id) = part {
            self.targets.optimization.insert(scope, id);
        } else {
            self.targets.optimization.remove(&scope);
        }
        Ok(self.snapshot())
    }

    /// Chooses a control component independently of the target and selection.
    /// # Errors
    /// Missing IDs and non-component targets leave both choices intact.
    pub fn set_control_object(&mut self, id: Option<u32>) -> Result<Snapshot, String> {
        let part = self.visible_pick(id, "control object")?;
        let scope = self.sheet.scope_path();
        if let Some(id) = part {
            self.targets.control.insert(scope, id);
        } else {
            self.targets.control.remove(&scope);
        }
        Ok(self.snapshot())
    }

    fn visible_pick(&self, id: Option<u32>, role: &str) -> Result<Option<Id>, String> {
        id.map(|id| {
            self.sheet
                .document()
                .parts()
                .iter()
                .find(|part| !part.hidden && part.id.number() == id)
                .map(|part| part.id)
                .ok_or_else(|| format!("Choose a visible component as the {role}."))
        })
        .transpose()
    }

    #[must_use]
    pub fn optimization_target(&self) -> Option<OptimizationTarget> {
        self.picked_component(&self.targets.optimization)
    }

    #[must_use]
    pub fn control_object(&self) -> Option<OptimizationTarget> {
        self.picked_component(&self.targets.control)
    }

    fn picked_component(&self, picks: &BTreeMap<Vec<ScopeStep>, Id>) -> Option<OptimizationTarget> {
        let id = picks.get(&self.sheet.scope_path())?;
        let document = self.sheet.document();
        let part = document
            .parts()
            .iter()
            .find(|part| part.id == *id && !part.hidden)?;
        Some(OptimizationTarget {
            id: id.number(),
            label: if part.label.is_empty() {
                part.kind.clone()
            } else {
                part.label.clone()
            },
            node: part
                .joins()
                .first()
                .and_then(|at| tiara_circuit::spice_netlist::node_at(document, *at)),
        })
    }
}
