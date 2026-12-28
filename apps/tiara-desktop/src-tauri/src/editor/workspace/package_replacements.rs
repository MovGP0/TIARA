//! Check against the files on disk at Apply time. The display cache may be
//! stale, and contains only one unit, without disconnected pads.
use std::collections::{BTreeMap, BTreeSet};

use tiara_circuit::schematic_document::FootprintReplacement;
use tiara_format_pdb::mapper::CheckedPackage;

use super::{Key, Libraries, key_for_class, library_key, pads_for};

impl Libraries {
    pub(in crate::editor) fn validate_replacements(
        &self,
        checks: &[FootprintReplacement<'_>],
    ) -> Result<(), String> {
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for check in checks {
            if check.previous.id.component != check.replacement.id.component {
                return Err("Cannot change the package owner during replacement.".into());
            }
            let old = key_for_class(check.part, check.class)
                .ok_or("Unknown PCB section for this component.")?;
            let new = (old.0, check.replacement.clone());
            let (stem, _) = library_key(&check.previous.id.component);
            groups
                .entry(stem.to_ascii_uppercase())
                .or_default()
                .push((check, old, new));
        }
        // Open and parse each PDB once for the whole transaction, including
        // every linked unit. Release the input before loading another library.
        for (stem, group) in groups {
            let keys: BTreeSet<_> = group
                .iter()
                .flat_map(|(_, old, new)| [old.clone(), new.clone()])
                .collect();
            let mut selected = BTreeMap::new();
            self.resolve(&stem, keys, |key, result| {
                selected.insert(key, result);
            });
            for (check, old, new) in group {
                validate(&selected, check, &old, &new).map_err(|why| {
                    format!(
                        "{} ({} unit {}), {} → {}: {why}",
                        check.part.label,
                        check.previous.id.component,
                        check.previous.id.unit,
                        check.previous.id.footprint,
                        check.replacement.id.footprint
                    )
                })?;
            }
        }
        Ok(())
    }
}

fn validate(
    selected: &BTreeMap<Key, Result<CheckedPackage, String>>,
    check: &FootprintReplacement<'_>,
    old: &Key,
    new: &Key,
) -> Result<(), String> {
    let get = |key: &Key| {
        selected
            .get(key)
            .ok_or("Missing package lookup")?
            .as_ref()
            .map_err(|why| format!("{}: {why}", key.1.id.footprint))
    };
    let before = get(old)?;
    let after = get(new)?;
    before
        .validate_replacement(after)
        .map_err(|why| why.to_string())?;
    // A valid package definition can still be wrong for this drawing, e.g.
    // a storage element whose logical pins do not match the saved pin order.
    for package in [before.package(), after.package()] {
        let pads = pads_for(&check.part.pins, Some(check.class), old.0, package);
        if pads.is_empty() || pads.iter().any(Vec::is_empty) {
            return Err(format!(
                "Cannot map every schematic pin to {}.",
                package.id().footprint
            ));
        }
    }
    Ok(())
}
