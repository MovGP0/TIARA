use tiara_circuit::schematic_document::Part;

use super::{ComponentLibrary, FinderTarget, native_registry_kind};

impl ComponentLibrary {
    /// Resolves a saved origin to a fresh selection in this loaded inventory.
    /// # Errors
    /// Names missing, ambiguous or changed origins without substituting a part.
    pub(crate) fn last_component_target(&self, part: &Part) -> Result<FinderTarget, String> {
        if part.registry.is_some() && part.catalogue.is_some() {
            return Err(format!("{} has conflicting component origins.", part.label));
        }
        if let Some(identity) = &part.registry {
            let entry = self
                .component_entry(&identity.id)
                .map_err(|reason| format!("{}: {reason}", identity.name))?;
            let current = entry
                .identity()
                .ok_or("The last registry entry is not a concrete component.")?;
            if current.code != identity.code
                || current.handler != identity.handler
                || current.library != identity.library
            {
                return Err(format!(
                    "{}: the registered component definition changed.",
                    identity.name
                ));
            }
            return Ok(FinderTarget::Component(
                self.identity.component(&identity.id),
            ));
        }
        if let Some(identity) = &part.catalogue {
            let mut matches = self
                .catalogue
                .entries()
                .iter()
                .enumerate()
                .filter(|(_, entry)| !entry.is_internal() && entry.identity() == *identity);
            let found = matches.next().ok_or_else(|| {
                format!(
                    "{} is no longer in the current model catalogue.",
                    identity.name
                )
            })?;
            if matches.next().is_some() {
                return Err(format!(
                    "{} has an ambiguous catalogue identity.",
                    identity.name
                ));
            }
            return Ok(FinderTarget::Model(self.model_id(found.0)?));
        }
        match part.kind.as_str() {
            "R" => Ok(FinderTarget::Basic("R")),
            "C" => Ok(FinderTarget::Basic("C")),
            "L" => Ok(FinderTarget::Basic("L")),
            "D" => Ok(FinderTarget::Basic("D")),
            // Stock code 14 is named VS; V is its existing palette alias.
            "V" | "VS" => Ok(FinderTarget::Basic("V")),
            "I" | "IS" => Ok(FinderTarget::Basic("I")),
            "GND" => Ok(FinderTarget::Basic("GND")),
            other => self.registry.groups().iter().flat_map(|group| &group.entries)
                .find(|entry| native_registry_kind(entry) == Some(other))
                .map(|entry| FinderTarget::Component(self.identity.component(&entry.id)))
                .ok_or_else(|| format!(
                    "{}: {other} has no supported placement origin. Select its library component.",
                    part.label
                )),
        }
    }
}

#[cfg(test)]
mod tests;
