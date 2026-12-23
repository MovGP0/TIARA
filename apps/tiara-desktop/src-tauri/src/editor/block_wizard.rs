//! Sessions use the same owner, cancellation and one-shot placement as macros.
use super::{Editor, ModelPreview, NEXT, Ordering, Origin, STALE, Session, Stage};
use serde::{Deserialize, Serialize};
use tiara_circuit::{schematic_document::block::BlockSymbol, symbol_library::SymbolLibrary};

#[derive(Debug, Deserialize)]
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

impl Editor {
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
        if !matches!(self.wizard_for(token)?.stage, Stage::Block) {
            return Err(STALE.into());
        }
        let body = BlockSymbol::body(
            &spec.name,
            [&spec.top, &spec.right, &spec.bottom, &spec.left],
        )?;
        // Drafting a name can produce many intermediate symbols. Cache only the placed one.
        let preview = Self::resolve_preview(&mut SymbolLibrary::at(None), body.clone())?;
        if stage {
            self.wizard.as_mut().ok_or(STALE)?.stage = Stage::Placement { body, check: None };
        }
        Ok(preview)
    }
}

#[cfg(test)]
#[path = "block_wizard_tests.rs"]
mod tests;
