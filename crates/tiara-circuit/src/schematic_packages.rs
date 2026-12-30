//! Restore native metadata by instance path. The same part number may occur
//! in several independent macro instances.
use super::{Arc, BTreeMap, BTreeSet, Document, Id, Sheet};
use crate::package::{PackageId, PackageSelection};
use crate::schematic_file::{passive_owner, supports_package};

/// One row of the active sheet's footprint name report.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FootprintRow {
    pub id: Id,
    pub class: u16,
    pub label: String,
    pub component: String,
    pub unit: u32,
    pub footprint: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub swapped: bool,
    pub restriction: Option<&'static str>,
}

/// One physical unit requiring catalogue validation before a batch can be saved.
pub struct FootprintReplacement<'a> {
    pub part: &'a super::Part,
    pub class: u16,
    pub previous: &'a PackageSelection,
    pub replacement: PackageSelection,
}

/// Identify the exact selection the user saw when opening the editor.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootprintChange {
    pub id: Id,
    pub previous: String,
    pub footprint: String,
}

impl Document {
    /// Class-bound packages on this sheet only. An opaque imported record
    /// must never be treated as an unassigned stock part.
    pub fn footprints(&self) -> impl Iterator<Item = FootprintRow> {
        self.parts.iter().filter_map(|part| {
            let class = self.native_component_class(part.id)?;
            if part.catalogue.is_some()
                || part.registry.is_some()
                || !supports_package(class, &part.kind)
            {
                return None;
            }
            let (component, unit, footprint, swapped) =
                if let Some(p) = part.native_package_selection() {
                    (
                        p.id.component.as_str(),
                        p.id.unit,
                        p.id.footprint.as_str(),
                        !p.permutations.is_empty(),
                    )
                } else {
                    let owner = if self.native_source().is_some() {
                        part.stock_footprint?
                    } else {
                        passive_owner(class)?
                    };
                    (owner, 1, "", false)
                };
            Some(FootprintRow {
                id: part.id,
                class,
                label: part.label.clone(),
                component: component.to_owned(),
                unit,
                footprint: footprint.to_owned(),
                swapped,
                restriction: if class == crate::schematic_file::MACRO_RECORD_TAG {
                    Some("The native macro owns its footprint.")
                } else if part.locked {
                    Some("Unlock the component before changing its footprint.")
                } else {
                    None
                },
            })
        })
    }
}

impl Sheet {
    pub(crate) fn load_stock_footprint(&mut self, id: Id, class: u16) {
        if let Some(part) = self.document.parts.iter_mut().rev().find(|p| p.id == id) {
            part.stock_footprint = passive_owner(class);
        }
    }

    /// Apply a report as one undoable operation. Other units sharing a
    /// component reference must keep the same footprint on this sheet.
    ///
    /// # Errors
    /// Rejects stale, conflicting, restricted or unrepresentable assignments.
    pub fn set_footprints(&mut self, changes: &[FootprintChange]) -> Result<(), &'static str> {
        self.set_footprints_checked(changes, |_| {
            Err("Changing saved swaps or package units requires a PCB library.")
        })
    }

    /// Validate every swapped or multi-unit package against the same catalogue
    /// snapshot before touching history. Unassigned and simple single-unit
    /// names remain editable without a library.
    ///
    /// # Errors
    /// Rejects stale edits, ambiguous unit groups and failed mapping checks.
    pub fn set_footprints_checked<E: From<&'static str>>(
        &mut self,
        changes: &[FootprintChange],
        validate: impl FnOnce(&[FootprintReplacement<'_>]) -> Result<(), E>,
    ) -> Result<(), E> {
        let doc = self.document();
        let rows: BTreeMap<_, _> = doc.footprints().map(|row| (row.id, row)).collect();
        let mut units = BTreeMap::new();
        for row in rows.values() {
            units
                .entry((row.class, &row.label, &row.component))
                .or_insert_with(Vec::new)
                .push(row);
        }
        let mut seen = BTreeSet::new();
        let mut pending = BTreeMap::new();
        for change in changes {
            let row = rows
                .get(&change.id)
                .ok_or("Missing or unsupported footprint owner.")?;
            if !seen.insert(change.id) || row.footprint != change.previous {
                return Err("Duplicate or stale footprint assignment.".into());
            }
            if row.footprint == change.footprint {
                continue;
            }
            let group = &units[&(row.class, &row.label, &row.component)];
            let linked = !row.label.is_empty() && group.len() > 1;
            let mut numbers = BTreeSet::new();
            for target in group.iter().filter(|other| linked || other.id == row.id) {
                if let Some(reason) = target.restriction {
                    return Err(reason.into());
                }
                if !numbers.insert(target.unit) || target.footprint != row.footprint {
                    return Err(
                        "Ambiguous units or inconsistent footprints for this reference.".into(),
                    );
                }
                if pending
                    .insert(target.id, (&change.footprint, linked))
                    .is_some_and(|(prior, _)| prior != &change.footprint)
                {
                    return Err("Units of the same component require one footprint.".into());
                }
            }
        }
        let mut assignments = BTreeMap::new();
        let mut checks = Vec::new();
        for part in &doc.parts {
            let Some(&(name, linked)) = pending.get(&part.id) else {
                continue;
            };
            let row = &rows[&part.id];
            let mut replacement = PackageSelection {
                id: PackageId {
                    component: row.component.clone(),
                    unit: row.unit,
                    footprint: name.clone(),
                },
                permutations: Vec::new(),
            };
            if row.swapped || row.unit != 1 || linked {
                let previous = part
                    .native_package_selection()
                    .ok_or("Missing package selection.")?;
                replacement.permutations.clone_from(&previous.permutations);
                replacement.validate()?;
                checks.push(FootprintReplacement {
                    part,
                    class: row.class,
                    previous,
                    replacement,
                });
            } else {
                replacement.validate()?;
                assignments.insert(part.id, replacement);
            }
        }
        if !checks.is_empty() {
            validate(&checks)?;
            assignments.extend(
                checks
                    .into_iter()
                    .map(|check| (check.part.id, check.replacement)),
            );
        }
        if !assignments.is_empty() {
            self.remember();
            for part in &mut self.document.parts {
                if let Some(selection) = assignments.remove(&part.id) {
                    if part.native_module.is_some() {
                        part.native_module = Some(Arc::new(
                            crate::schematic_file::module_name::Module::assigned(&selection),
                        ));
                    }
                    part.native_package = Some(Arc::new(selection));
                }
            }
        }
        Ok(())
    }
}

type Selections = BTreeMap<Vec<u32>, (u16, PackageSelection)>;

impl Document {
    /// Attach class-bound selections to an imported circuit. Each path names
    /// the enclosing macro instances followed by the part on the innermost sheet.
    ///
    /// # Errors
    /// Rejects ambiguous or missing owners and inconsistent component identities.
    pub fn with_package_selections(self, selections: Selections) -> Result<Self, &'static str> {
        self.with_bindings(selections, |part, class, selection| {
            if !crate::schematic_file::supports_package(class, &part.kind)
                || part.native_package.is_some()
            {
                return Err("Package does not match the native component.");
            }
            selection.validate()?;
            if crate::schematic_file::supports_module_name(class) {
                part.native_module = Some(Arc::new(
                    crate::schematic_file::module_name::Module::assigned(&selection),
                ));
            }
            part.native_package = Some(Arc::new(selection));
            Ok(())
        })
    }

    pub(super) fn with_bindings<T>(
        mut self,
        mut bindings: BTreeMap<Vec<u32>, (u16, T)>,
        attach: impl Fn(&mut super::Part, u16, T) -> Result<(), &'static str>,
    ) -> Result<Self, &'static str> {
        if !bindings.is_empty() {
            self.restore_bindings(&mut Vec::new(), &mut bindings, &attach)?;
            if !bindings.is_empty() {
                return Err("Missing part for native assignment.");
            }
        }
        Ok(self)
    }

    fn restore_bindings<T>(
        &mut self,
        path: &mut Vec<u32>,
        bindings: &mut BTreeMap<Vec<u32>, (u16, T)>,
        attach: &impl Fn(&mut super::Part, u16, T) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        let mut seen = BTreeSet::new();
        for part in &mut self.parts {
            if part.id == Id::none() || !seen.insert(part.id) {
                return Err("Ambiguous part identity for native assignment.");
            }
            path.push(part.id.number());
            if let Some((class, value)) = bindings.remove(path.as_slice()) {
                if self.native_classes.get(&part.id) != Some(&class)
                    || part.catalogue.is_some()
                    || part.registry.is_some()
                {
                    return Err("Assignment does not match the native component.");
                }
                attach(part, class, value)?;
            }
            if let Some(body) = self.macro_bodies.get_mut(&part.id) {
                body.restore_bindings(path, bindings, attach)?;
            }
            path.pop();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        package::PackageId,
        schematic_document::{Point, Sheet},
    };

    #[test]
    fn footprint_batch_checks_every_owner_before_remembering() -> Result<(), &'static str> {
        let mut sheet = Sheet::default();
        let a = sheet.place("R", Point::new(0, 0));
        let b = sheet.place("R", Point::new(1, 0));
        for id in [a, b] {
            sheet.load_native_identity(id, 0x020a, vec![], true);
        }
        let edit = |id, name: &str| FootprintChange {
            id,
            previous: String::new(),
            footprint: name.into(),
        };
        sheet.set_selection_locked(true);
        assert!(sheet.set_footprints(&[edit(a, "S"), edit(b, "L")]).is_err());
        sheet.undo();
        sheet.mark_saved();
        for bad in [
            edit(b, " "),
            edit(b, "NOPCB"),
            edit(b, "F (C)"),
            edit(b, "µ"),
            edit(b, &"A".repeat(251)),
            edit(a, "A"),
            edit(Id::none(), "L"),
        ] {
            assert!(sheet.set_footprints(&[edit(a, "S"), bad]).is_err());
            assert!(!sheet.document().is_modified());
            assert!(
                sheet
                    .document()
                    .footprints()
                    .all(|row| row.footprint.is_empty())
            );
        }
        let edits = [edit(a, "S"), edit(b, "L")];
        sheet.set_footprints(&edits)?;
        assert!(sheet.set_footprints(&edits).is_err());
        sheet.undo();
        assert!(!sheet.document().is_modified());
        sheet.redo();
        assert!(
            sheet
                .document()
                .footprints()
                .map(|r| r.footprint)
                .eq(["S", "L"])
        );
        Ok(())
    }

    #[test]
    fn footprint_units_share_one_name_only_for_the_same_reference() -> Result<(), &'static str> {
        let mut sheet = Sheet::default();
        for (x, label, unit) in [(0, "U1", 1), (2, "U1", 2), (4, "U2", 2)] {
            let id = sheet.place("R", Point::new(x, 0));
            sheet.rename(id, label);
            sheet.load_native_identity(id, 0x020a, vec![], true);
            sheet.load_native_package(
                id,
                PackageSelection {
                    id: PackageId {
                        component: "Array".into(),
                        footprint: "A".into(),
                        unit,
                    },
                    permutations: vec![],
                },
            );
        }
        let change = |i: usize, name: &str| FootprintChange {
            id: sheet.document().parts()[i].id,
            previous: "A".into(),
            footprint: name.into(),
        };
        let edits = [change(0, "B"), change(1, "C")];
        assert!(
            sheet
                .set_footprints_checked(&edits, |_| Ok::<_, &'static str>(()))
                .is_err()
        );
        assert!(sheet.set_footprints(&edits[..1]).is_err());
        sheet.set_footprints_checked(&edits[..1], |checks| -> Result<(), &'static str> {
            assert_eq!(checks.len(), 2);
            assert_eq!(checks[0].previous.id.unit, 1);
            assert_eq!(checks[1].replacement.id.unit, 2);
            Ok(())
        })?;
        assert!(
            sheet
                .document()
                .footprints()
                .map(|r| (r.footprint, r.unit))
                .eq([("B".into(), 1), ("B".into(), 2), ("A".into(), 2)])
        );
        Ok(())
    }

    #[test]
    fn package_bindings_require_a_matching_owner_and_affect_content_equality()
    -> Result<(), &'static str> {
        let mut sheet = Sheet::default();
        let id = sheet.place("R", Point::new(0, 0));
        sheet.load_native_identity(id, 0x020a, Vec::new(), true);
        let original = sheet.project_document();
        let bind = |number, class| {
            let selection = PackageSelection {
                id: PackageId {
                    component: "R".into(),
                    footprint: "Demo".into(),
                    unit: 1,
                },
                permutations: Vec::new(),
            };
            original
                .clone()
                .with_package_selections(BTreeMap::from([(vec![number], (class, selection))]))
        };
        let bound = bind(id.number(), 0x020a)?;
        assert!(!bound.same_contents(&original));
        assert!(bound.same_contents(&bind(id.number(), 0x020a)?));
        assert!(bind(id.number(), 0x020b).is_err());
        assert!(bind(id.number() + 1, 0x020a).is_err());
        Ok(())
    }
}
