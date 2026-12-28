use tiara_circuit::{
    component_registry::{Entry, Identity},
    schematic_document::Part,
};

use super::{ComponentLibrary, FinderTarget, native_registry_kind};

impl ComponentLibrary {
    // A saved component carries its semantic registry ID, not an inventory
    // key. Match the electrical binding before offering a fresh selection.
    pub(super) fn saved_registration(&self, saved: &Identity) -> Result<(String, Entry), String> {
        let variant = saved
            .id
            .rsplit_once('@')
            .filter(|(_, suffix)| suffix.parse::<i32>() == Ok(saved.code));
        let mut fallback = None;
        let mut found = false;
        for (i, group) in self.registry.groups().iter().enumerate() {
            for (j, family) in group.entries.iter().enumerate() {
                let key = if family.id == saved.id {
                    self.registry.entry_key(i, j)
                } else if variant.is_some_and(|(id, _)| id == family.id) {
                    format!("{}@{}", self.registry.entry_key(i, j), saved.code)
                } else {
                    continue;
                };
                found = true;
                let Ok(entry) = self.component_entry(&key) else {
                    continue;
                };
                let Some(current) = entry.identity() else {
                    continue;
                };
                if current.id == saved.id
                    && current.code == saved.code
                    && current.handler == saved.handler
                    && current.library == saved.library
                {
                    if current.name == saved.name {
                        return Ok((key, entry));
                    }
                    fallback.get_or_insert((key, entry));
                }
            }
        }
        fallback.ok_or_else(|| {
            if found {
                format!(
                    "{}: the registered component changed. Its stored identity is retained.",
                    saved.name
                )
            } else {
                format!(
                    "{}: this registry component is no longer available.",
                    saved.name
                )
            }
        })
    }

    /// Resolves a saved origin to a fresh selection in this loaded inventory.
    /// # Errors
    /// Names missing, ambiguous or changed origins without substituting a part.
    pub(crate) fn last_component_target(&self, part: &Part) -> Result<FinderTarget, String> {
        if part.registry.is_some() && part.catalogue.is_some() {
            return Err(format!("{} has conflicting component origins.", part.label));
        }
        if let Some(identity) = &part.registry {
            let (key, _) = self.saved_registration(identity)?;
            return Ok(FinderTarget::Component(self.identity.component(&key)));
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
            other => self.registry.groups().iter().enumerate()
                .find_map(|(i,group)|group.entries.iter().position(|entry|native_registry_kind(entry)==Some(other))
                    .map(|j|self.registry.entry_key(i,j)))
                .map(|key| FinderTarget::Component(self.identity.component(&key)))
                .ok_or_else(|| format!(
                    "{}: {other} has no supported placement origin. Select its library component.",
                    part.label
                )),
        }
    }
}

#[cfg(test)]
mod tests;
