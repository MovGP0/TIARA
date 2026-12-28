//! Compare the complete package before selecting one visible unit.

use super::{
    BTreeMap, BTreeSet, Document, Layout, Package, PackageMapper, PadPermutation, Pdb, SectionKind,
    Terminal, invalid, io,
};
use tiara_circuit::package::{PackageId, PackageSelection};

#[derive(PartialEq, Eq)]
struct Definition {
    // Includes every physical pad, even those that have no terminal.
    pads: BTreeSet<String>,
    // None denotes a shared signal. Keep the order of repeated pads, just
    // like the ordinary mapper, when testing for ambiguous alternatives.
    assignments: BTreeMap<(Terminal, Option<u32>), Vec<String>>,
}

impl From<&Layout> for Definition {
    fn from(layout: &Layout) -> Self {
        let mut assignments = BTreeMap::<_, Vec<_>>::new();
        for connection in &layout.connections {
            assignments
                .entry((connection.terminal.clone(), connection.unit))
                .or_default()
                .push(connection.pad.clone());
        }
        Self {
            pads: layout.pads.clone(),
            assignments,
        }
    }
}

/// One verified package from a single catalogue, retaining the assignments
/// of every unit and unconnected pad until replacement checks are complete.
pub struct CheckedPackage {
    section: SectionKind,
    definition: Definition,
    package: Package,
    permutations: Vec<PadPermutation>,
}

impl PackageMapper<'_> {
    /// Resolve a complete native selection. A different catalogue may be
    /// tried only if the requested alias is absent.
    ///
    /// # Errors
    /// Returns [`io::ErrorKind::NotFound`] for an absent alias. A present
    /// but malformed, conflicting or incomplete mapping is invalid data.
    pub fn checked(
        &self,
        document: &Document<'_>,
        permutations: &[PadPermutation],
    ) -> io::Result<CheckedPackage> {
        let request = self.0;
        let selection = PackageSelection {
            id: PackageId {
                component: request.component.to_owned(),
                footprint: request.footprint.to_owned(),
                unit: request.unit,
            },
            permutations: permutations.to_vec(),
        };
        selection.validate().map_err(|why| invalid(why.into()))?;
        let (definition, package) = self.select(document, |layout| {
            let definition = Definition::from(&layout);
            self.project(layout, permutations)
                .map(|package| (definition, package))
        })?;
        Ok(CheckedPackage {
            section: request.section,
            definition,
            package,
            permutations: selection.permutations,
        })
    }

    /// Check a replacement in the same section for the same component and
    /// selected unit. Compare all declared units, including unplaced ones.
    /// Pad order may change, but each saved swap must still act on the same
    /// electrical terminals, including the same unit or a disconnected pad.
    ///
    /// # Errors
    /// Refuses unresolved, conflicting or schematic-only aliases, changes to
    /// pad or terminal membership, and invalid or reinterpreted permutations.
    pub fn validate_replacement(
        &self,
        document: &Document<'_>,
        replacement: &str,
        permutations: &[PadPermutation],
    ) -> io::Result<()> {
        let old = self.checked(document, permutations)?;
        let new = PackageMapper(Pdb {
            footprint: replacement,
            ..self.0
        })
        .checked(document, permutations)?;
        old.validate_replacement(&new)
    }
}

impl CheckedPackage {
    /// The selected unit with all saved permutations applied.
    #[must_use]
    pub const fn package(&self) -> &Package {
        &self.package
    }

    /// Discard the other units after validation.
    #[must_use]
    pub fn into_package(self) -> Package {
        self.package
    }

    /// Compare complete package definitions even when the two aliases
    /// were resolved from different catalogues.
    ///
    /// # Errors
    /// Fails if the saved component, swaps or electrical identity would change.
    pub fn validate_replacement(&self, replacement: &Self) -> io::Result<()> {
        let id = self.package.id();
        let other = replacement.package.id();
        if self.section != replacement.section
            || !id.component.eq_ignore_ascii_case(&other.component)
            || id.unit != other.unit
            || self.permutations != replacement.permutations
        {
            return Err(invalid(
                "The replacement changes the PCB section, component, unit or pin swaps.".into(),
            ));
        }
        let old = &self.definition;
        let new = &replacement.definition;
        if old.pads != new.pads {
            return Err(invalid(
                "The replacement must have the same physical pads, including NC pads.".into(),
            ));
        }
        let mut moved = BTreeSet::new();
        for permutation in &self.permutations {
            // Both selections validated every row, even if later rows undo it.
            for (to, from) in &permutation.sources {
                if to != from {
                    moved.insert(to.as_str());
                }
            }
        }
        if !old.assignments.keys().eq(new.assignments.keys()) {
            return Err(invalid(
                "The replacement changes the terminals or their component units.".into(),
            ));
        }
        for (key, pads) in &old.assignments {
            let other = &new.assignments[key];
            if pads.len() != other.len() {
                return Err(invalid(
                    "The replacement changes the number of pads on a terminal.".into(),
                ));
            }
            if !moved.is_empty() && affected(pads, &moved) != affected(other, &moved) {
                return Err(invalid(
                    "A saved pin swap would act on a different terminal, unit or NC pad.".into(),
                ));
            }
        }
        Ok(())
    }
}

fn affected<'a>(pads: &'a [String], moved: &BTreeSet<&str>) -> BTreeSet<&'a str> {
    pads.iter()
        .map(String::as_str)
        .filter(|pad| moved.contains(*pad))
        .collect()
}

#[cfg(test)]
mod tests;
