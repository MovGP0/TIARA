use std::collections::BTreeMap;

use tiara_circuit::component_registry::{Entry, Source};
use tiara_circuit::logic_gate;
use tiara_circuit::schematic_document::{Document, Part};

use super::ComponentLibrary;

impl ComponentLibrary {
    /// Class names are data from the registry, not deductions from part labels.
    /// # Errors
    /// Names ambiguous kinds, changed stored identities and model/gate aliases.
    pub(crate) fn logic_classes(
        &self,
        document: &Document,
    ) -> Result<BTreeMap<String, String>, String> {
        let mut classes = BTreeMap::new();
        for part in document.parts().iter().filter(|part| !part.hidden) {
            let matching: Vec<_> = self
                .registry
                .groups()
                .iter()
                .flat_map(|group| &group.entries)
                .filter(|entry| entry.caption() == part.kind || entry.id == part.kind)
                .collect();
            let stored_gate = part
                .registry
                .as_ref()
                .is_some_and(|identity| logic_gate::of_class(&identity.handler).is_some());
            let current_gate = matching
                .iter()
                .any(|entry| logic_gate::of_class(&entry.handler).is_some());
            if !stored_gate && !current_gate {
                continue;
            }
            if part.catalogue.is_some() {
                return Err(format!(
                    "{}: a catalogue model cannot be substituted for a registry logic gate.",
                    part.label
                ));
            }
            let class = if let Some(identity) = &part.registry {
                let (_, current) = self
                    .saved_registration(identity)
                    .map_err(|why| format!("{}: {why}", part.label))?;
                verify_identity(part, &current)?;
                current.handler
            } else {
                let mut handlers = matching.iter().map(|entry| entry.handler.as_str());
                let first = handlers
                    .next()
                    .ok_or_else(|| format!("{} has no registered logic class.", part.label))?;
                if handlers.any(|handler| handler != first) {
                    return Err(format!(
                        "{}: {} has ambiguous registry classes.",
                        part.label, part.kind
                    ));
                }
                first.to_owned()
            };
            if let Some(previous) = classes.insert(part.kind.clone(), class.clone())
                && previous != class
            {
                return Err(format!(
                    "{}: {} has conflicting stored logic classes.",
                    part.label, part.kind
                ));
            }
        }
        Ok(classes)
    }
}

fn verify_identity(part: &Part, current: &Entry) -> Result<(), String> {
    let Some(identity) = &part.registry else {
        return Ok(());
    };
    let different_kind = identity.name != part.kind;
    if different_kind
        || identity.id != current.id
        || identity.code != current.code
        || identity.handler != current.handler
        || !matches!(&current.source, Source::Library(library) if *library == identity.library)
    {
        return Err(format!(
            "{}: the registered component changed. Its stored identity is retained.",
            part.label
        ));
    }
    Ok(())
}
