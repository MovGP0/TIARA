//! Check against the files on disk at Apply time. The display cache may be
//! stale, and contains only one unit, without disconnected pads.
use std::collections::BTreeMap;

use tiara_circuit::schematic_document::FootprintReplacement;
use tiara_format_pdb::{Pdb, codec::Document, mapper::PackageMapper};

use super::{Libraries, key_for_class, library_key, pads_for};

impl Libraries {
    pub(in crate::editor) fn validate_replacements(
        &self,
        checks: &[FootprintReplacement<'_>],
    ) -> Result<(), String> {
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for check in checks {
            let (stem, _) = library_key(&check.previous.id.component);
            groups
                .entry(stem.to_ascii_uppercase())
                .or_default()
                .push(check);
        }
        // Open and parse each PDB once for the whole transaction, including
        // every linked unit. Release the input before loading another library.
        for (stem, group) in groups {
            let bytes = self.read(&stem).ok_or_else(|| format!(
                "Cannot uniquely resolve {stem}.PDB in the selected PCB library. Both footprints must be available."
            ))?;
            let database =
                Document::parse(&bytes).map_err(|why| format!("Cannot read {stem}.PDB: {why}"))?;
            for check in group {
                validate(&database, check).map_err(|why| {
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

fn validate(database: &Document<'_>, check: &FootprintReplacement<'_>) -> Result<(), String> {
    let (section, _) =
        key_for_class(check.part, check.class).ok_or("Unknown PCB section for this component.")?;
    let old = &check.previous.id;
    let new = &check.replacement.id;
    let (_, component) = library_key(&old.component);
    let request = Pdb {
        section,
        component,
        footprint: &old.footprint,
        unit: old.unit,
    };
    let swaps = &check.previous.permutations;
    PackageMapper(request)
        .validate_replacement(database, &new.footprint, swaps)
        .map_err(|why| why.to_string())?;
    // A valid package definition can still be wrong for this drawing, e.g.
    // a storage element whose logical pins do not match the saved pin order.
    for footprint in [&old.footprint, &new.footprint] {
        let package = PackageMapper(Pdb {
            footprint,
            ..request
        })
        .with_permutations(database, swaps)
        .map_err(|why| why.to_string())?;
        let pads = pads_for(&check.part.pins, Some(check.class), section, &package);
        if pads.is_empty() || pads.iter().any(Vec::is_empty) {
            return Err(format!("Cannot map every schematic pin to {footprint}."));
        }
    }
    Ok(())
}
