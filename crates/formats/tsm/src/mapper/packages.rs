//! Translate between TSM instance paths and native package selections.
//! Pad labels are resolved later, from the active PCB library.
use crate::{Error, codec::PackageRecord};
use std::collections::BTreeMap;
use tiara_circuit::{
    package::{PackageId, PackageSelection, PadPermutation},
    schematic_document::Document,
};

pub(super) fn restore(document: Document, records: &[PackageRecord]) -> Result<Document, Error> {
    let mut selections = BTreeMap::new();
    for record in records {
        let mut permutations = Vec::with_capacity(record.permutations.len());
        for row in &record.permutations {
            let sources: BTreeMap<_, _> = row.iter().cloned().collect();
            if sources.len() != row.len() {
                return Err(Error::NotAMacro);
            }
            permutations.push(PadPermutation { sources });
        }
        let selection = PackageSelection {
            id: PackageId {
                component: record.component.clone(),
                footprint: record.footprint.clone(),
                unit: record.unit,
            },
            permutations,
        };
        if selections
            .insert(record.path.clone(), (record.class, selection))
            .is_some()
        {
            return Err(Error::NotAMacro);
        }
    }
    document
        .with_package_selections(selections)
        .map_err(|_| Error::NotAMacro)
}

pub(super) fn capture(document: &Document) -> Result<Vec<PackageRecord>, Error> {
    let mut records = Vec::new();
    append(document, &mut Vec::new(), &mut records)?;
    Ok(records)
}

fn append(
    document: &Document,
    path: &mut Vec<u32>,
    records: &mut Vec<PackageRecord>,
) -> Result<(), Error> {
    for part in document.parts() {
        path.push(part.id.number());
        if let Some(selection) = part.native_package_selection() {
            let class = document
                .native_component_class(part.id)
                .ok_or_else(|| Error::Io("Missing native class for package selection.".into()))?;
            let id = &selection.id;
            records.push(PackageRecord {
                path: path.clone(),
                class,
                component: id.component.clone(),
                footprint: id.footprint.clone(),
                unit: id.unit,
                permutations: selection
                    .permutations
                    .iter()
                    .map(|row| {
                        row.sources
                            .iter()
                            .map(|(to, from)| (to.clone(), from.clone()))
                            .collect()
                    })
                    .collect(),
            });
        }
        if let Some(body) = document.macro_body(part.id) {
            append(body, path, records)?;
        }
        path.pop();
    }
    Ok(())
}
