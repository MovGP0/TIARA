use crate::schematic_document::{Document, Part};

use super::ComponentRecord;

/// Collects the verified physical classes from the active editing scope.
///
/// The class exclusions follow `FUN_0198a580`, `FUN_0199c7c0` and `FUN_019a5aa0`.
/// `FUN_01cf1bc0` proves that a native tag is the runtime class plus 0x201.
/// Native package-instance grouping and PCB exclusions still have to be
/// qualified before a complete native report can be generated.
///
/// # Errors
/// Names unsupported class identities, native metadata, excessive macro depth,
/// and text that cannot be represented in the recovered tab-separated format.
pub fn from_document(document: &Document) -> Result<Vec<ComponentRecord>, String> {
    let mut records = Vec::new();
    collect(document, 0, &mut records)?;
    Ok(records)
}

fn candidates(document: &Document) -> impl Iterator<Item = &Part> {
    document
        .parts()
        .iter()
        .filter(|part| !document.is_power_marker(part))
}

fn collect(
    document: &Document,
    depth: usize,
    records: &mut Vec<ComponentRecord>,
) -> Result<(), String> {
    if depth > 32 {
        return Err("The Bill of Materials macro hierarchy exceeds 32 levels.".into());
    }
    for part in candidates(document) {
        let class = component_class(document, part)?;
        if excluded(class) {
            continue;
        }
        if document.native_component_class(part.id).is_some() {
            return Err(format!(
                "{}: native Bill of Materials metadata is not supported yet. No partial report was generated.",
                part.label
            ));
        }
        // model names and symbol identities must not stand in for them.
        if let Some(body) = document.macro_body(part.id)
            && has_components_beyond_ports(body)?
        {
            collect(body, depth + 1, records)?;
        } else {
            records.push(ComponentRecord::from_eligible_part(part, "")?);
        }
    }
    Ok(())
}

impl ComponentRecord {
    /// Collect all seven report fields after eligibility and package grouping
    /// have been resolved. User parameters belong to the component itself.
    ///
    /// # Errors
    /// A separator or line break would corrupt the tab-separated report.
    pub fn from_eligible_part(part: &Part, footprint: &str) -> Result<Self, String> {
        let [one, two, three, four] = part.native_bom_parameters().cloned().unwrap_or_default();
        let fields = [
            part.label.clone(),
            part.value.clone(),
            footprint.to_owned(),
            one,
            two,
            three,
            four,
        ];
        if fields
            .iter()
            .any(|text| text.contains(['\t', '\r', '\n', '\0']))
        {
            return Err(format!(
                "{}: use material fields without tabs, line breaks, or NUL characters.",
                part.label
            ));
        }
        Ok(Self {
            eligible: true,
            fields,
        })
    }
}

fn component_class(document: &Document, part: &Part) -> Result<u16, String> {
    let class = match (
        document.native_component_class(part.id),
        &part.registry,
        &part.catalogue,
        document.macro_body(part.id),
    ) {
        (Some(tag), _, _, _) => tag.checked_sub(0x201),
        (_, Some(registry), _, body) => u16::try_from(registry.code)
            .ok()
            .filter(|code| *code > 0)
            .or_else(|| body.map(|_| 0x39)),
        // A model's drawing does not prove the physical runtime class.
        (_, _, Some(_), _) => None,
        (_, _, _, Some(_)) => Some(0x39),
        _ => crate::stock_components::code_for_name(&part.kind),
    };
    class.ok_or_else(|| format!("{}: no verified Bill of Materials component class is available. No partial report was generated.", part.label))
}

// FUN_019af180 stops expansion when a schematic body contains only macro
// ports (0x3a/0x96) or non-component objects. Such a macro stays one item.
fn has_components_beyond_ports(document: &Document) -> Result<bool, String> {
    for part in candidates(document) {
        if !matches!(
            component_class(document, part)?,
            2 | 3 | 0x95 | 0xa0 | 0x3a | 0x96
        ) {
            return Ok(true);
        }
    }
    Ok(false)
}

const fn excluded(class: u16) -> bool {
    matches!(class,
        2..=8 | 0x0d..=0x10 | 0x21 | 0x22 | 0x3a | 0x43 | 0x62 | 0x77 | 0x95 | 0x96 | 0xa0 | 0xa4
        | 0xd9 | 0xda | 0x3ec | 0x3fe | 0x45f | 0x4b0 | 0x4b1 | 0x28fd..=0x28ff | 0x2901 | 0x2902)
}

#[cfg(test)]
#[path = "collector_tests.rs"]
mod tests;
