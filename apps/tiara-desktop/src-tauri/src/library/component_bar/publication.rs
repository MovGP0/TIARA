//! Prepare replacement bytes first, then verify the runtime projection
//! before publishing a new library revision to the editor.
use super::{ComponentLibrary, Document, Item, LibraryReload, Session, Tab, Workspace, bindings};
use tiara_circuit::component_registry::Registry;

impl Session {
    pub(super) fn publish(
        &self,
        library: &mut ComponentLibrary,
        workspace: &mut Workspace,
    ) -> Result<LibraryReload, String> {
        let mut private = Vec::new();
        for tab in self.tabs.iter().filter(|tab| !tab.installed) {
            let bytes = if tab.dirty {
                tab.document.as_ref().map_err(Clone::clone)?.encode()?
            } else {
                self.original.entries()[tab.id].bytes.clone()
            };
            private.push((tab.name.clone(), bytes));
        }
        let root = library.root.as_deref();
        let folder = library
            .user_catalogue
            .as_deref()
            .ok_or("Missing private catalogue folder.")?;
        let replacement = self.original.publish(&private, || {
            let replacement = ComponentLibrary::with_user_catalogue(root, folder);
            for tab in self.tabs.iter().filter(|t| t.dirty) {
                let doc = tab.document.as_ref().map_err(Clone::clone)?;
                let original = self
                    .original
                    .entries()
                    .get(tab.id)
                    .map(|file| Document::open(&file.bytes))
                    .transpose()?
                    .map_or_else(Vec::new, |document| document.rows());
                // Recheck at OK. A drawing or model may have disappeared
                // between applying the edit and accepting the dialog.
                bindings::validate_changes(&replacement, &original, &doc.rows())?;
                verify(tab, doc, &replacement.registry)?;
            }
            Ok(replacement)
        })?;
        Ok(workspace.replace_library(library, replacement))
    }
}

fn verify(tab: &Tab, doc: &Document, registry: &Registry) -> Result<(), String> {
    let mut groups = registry
        .groups()
        .iter()
        .enumerate()
        .filter(|(index, _)| registry.registration(*index) == Some(tab.name.as_str()))
        .map(|(_, group)| group);
    let mut entries = None;
    let mismatch = || {
        format!(
            "{}: the saved groups and bindings could not be verified. Check include order and registry size.",
            tab.name
        )
    };
    for row in doc.rows() {
        match &row.item {
            Item::Group {
                name,
                visible,
                icon,
            } => {
                let group = groups.next().ok_or_else(mismatch)?;
                if group.id != *name
                    || group.shown != *visible
                    || group.icon_path.as_deref().unwrap_or_default() != icon
                {
                    return Err(mismatch());
                }
                entries = Some(group.entries.iter());
            }
            Item::Component { .. } => {
                if let Some(expected) = &mut entries
                    && expected.next() != bindings::entry(&row.item).as_ref()
                {
                    return Err(mismatch());
                }
            }
            // An include can define its own groups. Following rows before a
            // fresh local header are protected by the document editor.
            Item::Include { .. } => entries = None,
        }
    }
    if groups.next().is_some() {
        return Err(mismatch());
    }
    Ok(())
}
