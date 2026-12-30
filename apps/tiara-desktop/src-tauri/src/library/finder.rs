use tiara_core::component_finder::{CatalogEntry, CatalogPass, CatalogueInventorySource};

use super::{ComponentLibrary, Source, basic_kind, device_catalogue};

#[derive(Debug, Clone)]
pub enum FinderTarget {
    Basic(&'static str),
    Model(usize),
    Component(String),
}

#[derive(Debug, Default)]
pub struct FinderInventory {
    pub entries: Vec<CatalogEntry>,
    targets: Vec<FinderTarget>,
}

impl FinderInventory {
    fn append(
        &mut self,
        target: FinderTarget,
        name: String,
        category: String,
        pass: CatalogPass,
    ) -> Result<(), String> {
        let component_id = u32::try_from(self.targets.len())
            .map_err(|_| "The component inventory exceeds the supported size")?;
        self.entries.push(CatalogEntry {
            component_id,
            name,
            category,
            pass,
        });
        self.targets.push(target);
        Ok(())
    }

    /// # Errors
    /// Refuses identifiers outside this Rust-owned finder inventory.
    pub fn target(&self, id: u32) -> Result<&FinderTarget, String> {
        usize::try_from(id)
            .ok()
            .and_then(|id| self.targets.get(id))
            .ok_or_else(|| "This component is not in the current finder inventory.".into())
    }
}

impl CatalogueInventorySource for FinderInventory {
    fn append_tina_models(&self, lines: &mut Vec<String>) -> usize {
        let before = lines.len();
        for (entry, target) in self.entries.iter().zip(&self.targets) {
            if matches!(target, FinderTarget::Model(_)) {
                lines.push(format!("{}\t{}", entry.name, entry.category));
            }
        }
        lines.len() - before
    }

    fn append_shared_catalogue(&self, lines: &mut Vec<String>) -> usize {
        let before = lines.len();
        for (entry, target) in self.entries.iter().zip(&self.targets) {
            if !matches!(target, FinderTarget::Model(_)) {
                lines.push(format!("{}\t{}", entry.name, entry.category));
            }
        }
        lines.len() - before
    }
}

impl ComponentLibrary {
    /// Builds opaque session-local identifiers over the complete runtime sources.
    /// Category selectors and unresolved family selectors are not insertable parts.
    /// # Errors
    /// Refuses an inventory too large for the recovered result identifier width.
    pub fn finder_inventory(&self) -> Result<FinderInventory, String> {
        let mut inventory = FinderInventory::default();
        for (id, entry) in self
            .catalogue
            .entries()
            .iter()
            .enumerate()
            .filter(|(_, entry)| !entry.is_internal())
        {
            let pass = if matches!(
                entry.kind,
                device_catalogue::Kind::NativeMacro | device_catalogue::Kind::VhdlMacro
            ) {
                CatalogPass::AllMacros
            } else {
                CatalogPass::Tina
            };
            inventory.append(
                FinderTarget::Model(self.model_id(id)?),
                entry.name.clone(),
                entry.category.clone(),
                pass,
            )?;
        }
        for (i, group) in self.registry.groups().iter().enumerate() {
            for (j, family) in group.entries.iter().enumerate() {
                let id = self.registry.entry_key(i, j);
                self.append_finder_component(&mut inventory, &id, &group.caption())?;
                for code in tiara_core::registry_variants::codes(family)
                    .into_iter()
                    .filter(|code| self.variant_symbols.contains_key(code))
                {
                    self.append_finder_component(
                        &mut inventory,
                        &format!("{id}@{code}"),
                        &group.caption(),
                    )?;
                }
            }
        }
        for (kind, name) in [
            ("R", "Resistor"),
            ("C", "Capacitor"),
            ("L", "Inductor"),
            ("D", "Diode"),
            ("V", "Voltage source"),
            ("I", "Current source"),
        ]
        .into_iter()
        .chain(tiara_circuit::draft_symbols::power_symbols())
        .chain(super::DRAFT_METERS)
        .chain(tiara_circuit::draft_symbols::bench_instruments())
        {
            if !inventory
                .targets
                .iter()
                .any(|target| matches!(target, FinderTarget::Basic(existing) if *existing == kind))
            {
                inventory.append(
                    FinderTarget::Basic(kind),
                    name.to_owned(),
                    tiara_circuit::draft_symbols::power_group(kind)
                        .unwrap_or_else(|| {
                            if tiara_circuit::draft_symbols::is_instrument(kind) {
                                "Instruments"
                            } else {
                                "Basic"
                            }
                        })
                        .to_owned(),
                    CatalogPass::Shared,
                )?;
            }
        }
        Ok(inventory)
    }

    fn append_finder_component(
        &self,
        inventory: &mut FinderInventory,
        id: &str,
        category: &str,
    ) -> Result<(), String> {
        let entry = self.component_entry(id)?;
        let Some(identity) = entry.identity() else {
            return Ok(());
        };
        let pass = if matches!(identity.symbol, device_catalogue::Symbol::Macro(_)) {
            CatalogPass::AllMacros
        } else {
            CatalogPass::Shared
        };
        let target = basic_kind(&entry).map_or_else(
            || FinderTarget::Component(self.identity.component(id)),
            FinderTarget::Basic,
        );
        // The component bar's source contains UI categories as well as libraries.
        // Only the concrete entries resolved above can reach a placement tool.
        if matches!(entry.source, Source::Library(_)) {
            let name = if id.rsplit_once('@').is_some() {
                self.component_variant_name(entry.code)
            } else {
                entry.caption()
            };
            let category = match &target {
                FinderTarget::Basic(kind) => {
                    tiara_circuit::draft_symbols::power_group(kind).unwrap_or(category)
                }
                _ => category,
            };
            inventory.append(target, name, category.to_owned(), pass)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "finder_tests.rs"]
mod tests;
