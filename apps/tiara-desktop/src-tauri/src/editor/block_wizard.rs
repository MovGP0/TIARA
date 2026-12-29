//! Sessions use the same owner, cancellation and one-shot placement as macros.
use super::{Editor, ModelPreview, NEXT, Ordering, Origin, STALE, Session, Stage};
use serde::{Deserialize, Serialize};
use tiara_circuit::{
    schematic_document::{Id, Sheet, block::BlockSymbol},
    symbol_library::SymbolLibrary,
};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BlockSpec {
    name: String,
    top: String,
    right: String,
    bottom: String,
    left: String,
}

#[derive(Debug, Serialize)]
pub struct BlockDraft {
    token: String,
    name: String,
}

#[derive(Debug, Serialize)]
pub struct SymbolDraft {
    token: String,
    spec: BlockSpec,
}

impl Editor {
    pub(crate) fn begin_symbol_edit(
        &mut self,
        owner: &str,
        id: u32,
    ) -> Result<SymbolDraft, String> {
        let Origin(context) = self.wizard_context(owner)?;
        let document = self.sheet.document();
        let id = super::super::selected_unlocked_component(document, id)?.id;
        let symbol = document.editable_symbol(id)?;
        let mut names = symbol.pins.iter();
        let [top, right, bottom, left] = symbol.counts.map(|count| {
            names
                .by_ref()
                .take(count)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        });
        let spec = BlockSpec {
            name: symbol.name,
            top,
            right,
            bottom,
            left,
        };
        let token = format!("symbol-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        self.wizard = Some(Session {
            token: token.clone(),
            context,
            stage: Stage::SymbolEdit(id),
        });
        Ok(SymbolDraft { token, spec })
    }

    fn edited_sheet(&self, id: Id, spec: &BlockSpec) -> Result<Sheet, String> {
        let symbol = BlockSymbol::parse(
            &spec.name,
            [&spec.top, &spec.right, &spec.bottom, &spec.left],
        )?;
        let mut candidate = self.sheet.clone();
        candidate.edit_symbol(id, &symbol)?;
        Ok(candidate)
    }

    pub(crate) fn commit_symbol_edit(
        &mut self,
        token: &str,
        spec: &BlockSpec,
    ) -> Result<super::Snapshot, String> {
        let Stage::SymbolEdit(id) = self.wizard_for(token)?.stage else {
            return Err(STALE.into());
        };
        let snapshot = self.accept_sheet(self.edited_sheet(id, spec)?, false)?;
        self.wizard = None;
        Ok(snapshot)
    }

    pub(crate) fn begin_block(&mut self, owner: &str) -> Result<BlockDraft, String> {
        let Origin(context) = self.wizard_context(owner)?;
        let token = format!("block-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let used = self
            .sheet
            .document()
            .parts()
            .iter()
            .filter_map(|p| p.value.strip_prefix("Block "))
            .collect::<std::collections::BTreeSet<_>>();
        let index = (1..=used.len() + 1)
            .find(|n| !used.contains(n.to_string().as_str()))
            .ok_or("Cannot allocate a block name.")?;
        let name = format!("Block {index}");
        self.wizard = Some(Session {
            token: token.clone(),
            context,
            stage: Stage::Block,
        });
        Ok(BlockDraft { token, name })
    }

    pub(crate) fn block_preview(
        &mut self,
        token: &str,
        spec: &BlockSpec,
        stage: bool,
    ) -> Result<ModelPreview, String> {
        match self.wizard_for(token)?.stage {
            Stage::SymbolEdit(id) if !stage => {
                let candidate = self.edited_sheet(id, spec)?;
                let body = candidate.document().macro_body(id).ok_or(STALE)?;
                return Self::resolve_preview(&mut SymbolLibrary::at(None), body.clone());
            }
            Stage::Block => (),
            _ => return Err(STALE.into()),
        }
        let body = BlockSymbol::body(
            &spec.name,
            [&spec.top, &spec.right, &spec.bottom, &spec.left],
        )?;
        // Drafting a name can produce many intermediate symbols. Cache only the placed one.
        let preview = Self::resolve_preview(&mut SymbolLibrary::at(None), body.clone())?;
        if stage {
            self.wizard.as_mut().ok_or(STALE)?.stage = Stage::Placement {
                body: Box::new(body),
                check: None,
            };
        }
        Ok(preview)
    }
}

#[cfg(test)]
#[path = "block_wizard_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "block_simulation_tests.rs"]
mod simulation_tests;
