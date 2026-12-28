//! Compare the complete package before selecting one visible unit.

use super::{
    BTreeMap, BTreeSet, Document, Layout, PackageMapper, PadPermutation, Pdb, Terminal, invalid,
    io, targets,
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

impl From<Layout> for Definition {
    fn from(layout: Layout) -> Self {
        let mut assignments = BTreeMap::<_, Vec<_>>::new();
        for connection in layout.connections {
            assignments
                .entry((connection.terminal, connection.unit))
                .or_default()
                .push(connection.pad);
        }
        Self {
            pads: layout.pads,
            assignments,
        }
    }
}

impl PackageMapper<'_> {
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
        let old = self.definition(document, "Original")?;
        let new = PackageMapper(Pdb {
            footprint: replacement,
            ..self.0
        })
        .definition(document, "Replacement")?;
        if old.pads != new.pads {
            return Err(invalid(
                "The replacement must have the same physical pads, including NC pads.".into(),
            ));
        }
        let mut moved = BTreeSet::new();
        for permutation in permutations {
            // Validate every row separately, even if later rows undo it.
            targets(&old.pads, permutation).map_err(|why| invalid(why.into()))?;
            targets(&new.pads, permutation).map_err(|why| invalid(why.into()))?;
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

    fn definition(&self, document: &Document<'_>, role: &str) -> io::Result<Definition> {
        let request = self.0;
        let selection = PackageSelection {
            id: PackageId {
                component: request.component.to_owned(),
                footprint: request.footprint.to_owned(),
                unit: request.unit,
            },
            permutations: Vec::new(),
        };
        selection
            .validate()
            .map_err(|why| invalid(why.into()))
            .and_then(|()| self.select(document, |layout| Ok(layout.into())))
            .map_err(|why| {
                io::Error::new(
                    why.kind(),
                    format!("{role} footprint {}: {why}", request.footprint),
                )
            })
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
