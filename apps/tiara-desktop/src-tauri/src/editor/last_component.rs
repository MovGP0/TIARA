use serde::Serialize;

use super::Editor;
use crate::{ComponentLibrary, library::FinderTarget};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastComponentChoice {
    pub owner: String,
    pub tool: String,
    pub name: String,
}

impl Editor {
    /// Main's `last_placed` uses the active sheet's final part, not palette history.
    /// # Errors
    /// Refuses a changed owner, missing origin, unsupported native mode or symbol.
    pub fn last_component(
        &mut self,
        owner: &str,
        library: &ComponentLibrary,
    ) -> Result<LastComponentChoice, String> {
        if owner != self.interactive_owner() {
            return Err("The circuit or scope changed. Select Last Component again.".into());
        }
        let part = self
            .sheet
            .document()
            .parts()
            .last()
            .ok_or("The active sheet has no last component.")?
            .clone();
        if self.native_file && part.native_speaker_channel().is_some() {
            return Ok(LastComponentChoice {
                owner: owner.to_owned(),
                tool: "Speaker".to_owned(),
                name: "Speaker".to_owned(),
            });
        }
        let draft_tool = crate::library::DRAFT_METERS
            .into_iter()
            .chain(tiara_circuit::draft_symbols::bench_instruments())
            .chain(tiara_circuit::draft_symbols::power_symbols())
            .find(|(kind, _)| part.kind == *kind);
        if !self.native_file
            && part.registry.is_none()
            && part.catalogue.is_none()
            && super::draft_layout_supported(&part)
            && let Some((kind, name)) = draft_tool
        {
            return Ok(LastComponentChoice {
                owner: owner.to_owned(),
                tool: kind.to_owned(),
                name: name.to_owned(),
            });
        }
        let target = library.last_component_target(&part)?;
        let (tool, name) = match target {
            FinderTarget::Basic(kind) => {
                if self.native_file
                    && !tiara_circuit::draft_symbols::definition(kind)
                        .is_some_and(|symbol| symbol.native_stock)
                {
                    return Err(format!("Native TSC placement is not supported for {kind}."));
                }
                (kind.to_owned(), kind.to_owned())
            }
            FinderTarget::Component(id) => {
                let entry = library.component(&id)?;
                if self.native_file && crate::library::native_registry_kind(&entry).is_none() {
                    return Err(
                        "Registry component placement into native TSC is not supported yet.".into(),
                    );
                }
                self.preview_component(&entry)?;
                (format!("component:{id}"), entry.caption())
            }
            FinderTarget::Model(id) => {
                if self.native_file {
                    return Err(
                        "Catalogue model placement into native TSC is not supported yet.".into(),
                    );
                }
                let entry = library.model(id)?;
                self.preview_model(entry)?;
                (format!("model:{id}"), entry.name.clone())
            }
        };
        Ok(LastComponentChoice {
            owner: owner.to_owned(),
            tool,
            name,
        })
    }
}

#[cfg(test)]
mod tests;
