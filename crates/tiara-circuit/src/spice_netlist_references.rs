//! Schematic captions belong to the user. SPICE element names, on the other
//! hand, are unique within a deck even when compared without case.
use super::{BTreeMap, BTreeSet, Document, Id, Part, native};

#[cfg(test)]
#[path = "spice_netlist_reference_tests.rs"]
mod tests;

/// Stock cards use the caption as entered. A native class chooses its own
/// element prefix, regardless of the caption. Other model families have
/// separate validation and naming rules.
fn requested(document: &Document, part: &Part) -> Option<String> {
    if part.hidden || document.macro_body(part.id).is_some() || document.is_jumper(part) {
        return None;
    }
    if let Some(class) = document.native_component_class(part.id) {
        return native::element_kind(class).map(|kind| native::reference(part, kind));
    }
    if part.registry.is_some() || part.catalogue.is_some() {
        return None;
    }
    let prefix = match part.kind.as_str() {
        "R" => 'R',
        "L" => 'L',
        "C" => 'C',
        "V" | "VS" | "VG" => 'V',
        "I" | "IS" | "IG" => 'I',
        _ => return None,
    };
    (part
        .label
        .starts_with([prefix, prefix.to_ascii_lowercase()])
        && !part.label.contains(char::is_whitespace))
    .then(|| part.label.clone())
}

/// Solver identifiers for visible native and draft linear components by ID.
///
/// Bringing a part to the front cannot change the target of an existing sweep.
#[must_use]
pub fn element_references(document: &Document) -> BTreeMap<Id, String> {
    let mut references: BTreeMap<_, _> = document
        .parts()
        .iter()
        .filter_map(|part| requested(document, part).map(|name| (part.id, name)))
        .collect();
    unique_references(&mut references, &BTreeSet::new());
    references
}

/// Disambiguate solver or display names in ID order, ignoring ASCII case.
///
/// Reserve all requested names before generating suffixes. A later explicit
/// name such as `R1_2` takes precedence over a suffix for a second R1.
pub fn unique_references(references: &mut BTreeMap<Id, String>, fixed: &BTreeSet<String>) {
    let mut reserved: BTreeSet<_> = fixed
        .iter()
        .chain(references.values())
        .map(|name| name.to_ascii_uppercase())
        .collect();
    let mut next: BTreeMap<_, _> = fixed
        .iter()
        .map(|name| (name.to_ascii_uppercase(), 2_usize))
        .collect();
    for name in references.values_mut() {
        let key = name.to_ascii_uppercase();
        if let Some(suffix) = next.get_mut(&key) {
            loop {
                let candidate = format!("{name}_{suffix}");
                *suffix += 1;
                if reserved.insert(candidate.to_ascii_uppercase()) {
                    *name = candidate;
                    break;
                }
            }
        } else {
            next.insert(key, 2_usize);
        }
    }
}

/// Look up a single stock or native linear element. For a whole sheet use
/// [`element_references`] once and join by [`Id`], never by display caption.
#[must_use]
pub fn element_reference(document: &Document, part: &Part) -> Option<String> {
    element_references(document).remove(&part.id)
}
