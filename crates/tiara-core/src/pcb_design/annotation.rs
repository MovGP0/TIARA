//! Preview changes against authoritative schematic pad assignments. The caller
//! keeps the original project until the complete proposal has been reviewed.
use super::{BTreeMap, BTreeSet, Layout, MAX_SHAPES, Package, handoff};
use serde::Serialize;
use tiara_circuit::pcb::{Board, Component};
use tiara_parts::Footprint;

mod copper;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FieldChange {
    pub reference: String,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PadChange {
    pub reference: String,
    pub number: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NetRename {
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardChanges {
    /// New packages have no placement. References are never inferred from order.
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// A pad set change requires fresh geometry even with an unchanged name.
    pub footprints: Vec<FieldChange>,
    pub values: Vec<FieldChange>,
    /// One entry per changed electrical pad, even for compound lands.
    pub pads: Vec<PadChange>,
    pub renamed_nets: Vec<NetRename>,
    /// Zero-based indices in the original project.
    pub removed_tracks: Vec<usize>,
    pub removed_rules: Vec<String>,
}

type Contact<'a> = (&'a str, &'a str);
type Assignments<'a> = BTreeMap<Contact<'a>, Option<&'a str>>;

impl ForwardChanges {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    fn connections(&mut self, old: &Assignments<'_>, new: &Assignments<'_>) {
        let keys: BTreeSet<_> = old.keys().chain(new.keys()).copied().collect();
        for (reference, number) in keys {
            let before = old.get(&(reference, number)).copied().flatten();
            let after = new.get(&(reference, number)).copied().flatten();
            if before != after {
                self.pads.push(PadChange {
                    reference: reference.to_owned(),
                    number: number.to_owned(),
                    before: before.map(str::to_owned),
                    after: after.map(str::to_owned),
                });
            }
        }
    }

    fn packages(
        &mut self,
        layout: &Layout,
        board: &Board,
        connections: &Assignments<'_>,
        mut lookup: impl FnMut(&str) -> Result<Footprint, String>,
    ) -> Result<Vec<Package>, String> {
        let mut current = BTreeMap::new();
        for part in &board.parts {
            if current
                .insert(part.reference.to_ascii_lowercase(), part)
                .is_some()
            {
                return Err(format!("Duplicate PCB reference {}.", part.reference));
            }
        }
        let mut available = MAX_SHAPES;
        let mut fresh = |part: &Component, available: usize| {
            let context = |why: String| format!("{} ({}): {why}", part.reference, part.footprint);
            let footprint = lookup(&part.footprint).map_err(context)?;
            if footprint.pads.len() > available {
                return Err(context(
                    "Too many physical lands for the PCB editor.".into(),
                ));
            }
            Ok(Package {
                reference: part.reference.clone(),
                value: part.value.clone(),
                footprint: part.footprint.clone(),
                at: None,
                rotation: 0,
                pads: handoff::lands(part, footprint, connections).map_err(context)?,
                fpl: None,
                graphics: Vec::new(),
            })
        };

        // Preserve the saved order for retained parts. A reordered schematic
        // alone must not change the layout or create a spurious diff.
        let mut result = Vec::with_capacity(board.parts.len());
        for old in &layout.parts {
            let Some(part) = current.remove(&old.reference.to_ascii_lowercase()) else {
                self.removed.push(old.reference.clone());
                continue;
            };
            if old.reference != part.reference {
                return Err(format!(
                    "Ambiguous PCB reference {} versus {}. Match the exact spelling.",
                    old.reference, part.reference
                ));
            }
            if old.value != part.value {
                self.values.push(FieldChange {
                    reference: part.reference.clone(),
                    before: old.value.clone(),
                    after: part.value.clone(),
                });
            }
            let package = if compatible(old, part) {
                let mut retained = old.clone();
                retained.value.clone_from(&part.value);
                for pad in &mut retained.pads {
                    if !pad.number.is_empty() {
                        pad.net = connections[&(part.reference.as_str(), pad.number.as_str())]
                            .map(str::to_owned);
                    }
                }
                retained
            } else {
                self.footprints.push(FieldChange {
                    reference: part.reference.clone(),
                    before: old.footprint.clone(),
                    after: part.footprint.clone(),
                });
                Package {
                    at: old.at,
                    rotation: old.rotation,
                    ..fresh(part, available)?
                }
            };
            available = available
                .checked_sub(package.pads.len())
                .ok_or("Too many physical lands for the PCB editor.")?;
            result.push(package);
        }
        if result.is_empty() {
            return Err("No PCB references match the schematic. Start a new project.".into());
        }
        for part in current.into_values() {
            self.added.push(part.reference.clone());
            let package = fresh(part, available)?;
            available -= package.pads.len();
            result.push(package);
        }
        Ok(result)
    }
}

fn compatible(package: &Package, part: &Component) -> bool {
    if package.footprint != part.footprint {
        return false;
    }
    let numbers: BTreeSet<_> = package
        .pads
        .iter()
        .filter(|p| !p.number.is_empty())
        .map(|p| &p.number)
        .collect();
    part.pads.len() == numbers.len() && part.pads.iter().all(|n| numbers.contains(n))
}

fn saved_assignments(layout: &Layout) -> Result<Assignments<'_>, String> {
    let mut pads = Assignments::new();
    for package in &layout.parts {
        let first = pads.len();
        for pad in &package.pads {
            if pad.number.is_empty() != (pad.kind == "np_thru_hole") {
                return Err(format!(
                    "Invalid physical pad assignment on {}.",
                    package.reference
                ));
            }
            if !pad.number.is_empty() {
                pads.insert((&package.reference, &pad.number), pad.net.as_deref());
            }
        }
        if first == pads.len() {
            return Err(format!(
                "{} has no physical pad mapping.",
                package.reference
            ));
        }
    }
    Ok(pads)
}

impl Layout {
    /// Build a forward-annotation candidate without modifying the saved board.
    /// Only added and replaced packages require library lookups. As with
    /// [`Self::from_board`], the caller can attach their source and artwork.
    ///
    /// # Errors
    /// Refuses unverified pad assignments, ambiguous references, incompatible
    /// library geometry and boards exceeding the editor's limits.
    pub fn forward(
        &self,
        board: &Board,
        lookup: impl FnMut(&str) -> Result<Footprint, String>,
    ) -> Result<(Self, ForwardChanges), String> {
        self.validate()?;
        let old = saved_assignments(self)?;
        let new = handoff::assignments(board)?;
        let mut changes = ForwardChanges::default();
        let parts = changes.packages(self, board, &new, lookup)?;
        let mut candidate = Self {
            width: self.width,
            height: self.height,
            parts,
            legends: self.legends.clone(),
            tracks: Vec::new(),
            rules: super::Rules {
                nets: Vec::new(),
                ..self.rules.clone()
            },
        };
        candidate.validate()?;
        changes.connections(&old, &new);
        copper::transfer(self, &mut candidate, &old, &new, &mut changes)?;
        candidate.validate()?;
        Ok((candidate, changes))
    }
}
