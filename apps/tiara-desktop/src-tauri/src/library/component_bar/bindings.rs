//! Match registrations using the same concrete bindings as the picker.
//! A DLL name identifies a component provider. No DLL is opened or executed.
use super::{ComponentLibrary, Item, Path, Row, Serialize};
use crate::library::basic_kind;
use std::collections::{BTreeMap, BTreeSet};
use tiara_circuit::{
    component_registry::{Entry, Source},
    macro_symbol,
};

#[derive(Serialize)]
pub(super) struct Template {
    label: String,
    item: Item,
}

pub(super) fn categories(library: &ComponentLibrary) -> Vec<String> {
    library
        .catalogue
        .categories()
        .into_iter()
        .map(|s| s.trim_matches(['[', ']']).to_owned())
        .collect()
}

fn template(entry: &Entry) -> Template {
    let source = match &entry.source {
        Source::Category(s) | Source::Library(s) => s.clone(),
    };
    Template {
        label: format!("{} · {} · {}", entry.caption(), entry.code, source),
        item: Item::Component {
            name: entry.id.clone(),
            code: entry.code,
            handler: entry.handler.clone(),
            source,
            icon: entry.icon,
            path: entry.icon_path.clone(),
        },
    }
}

pub(super) fn templates(library: &ComponentLibrary) -> Vec<Template> {
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    for (name, code, handler) in [
        ("resistor", 9, "TResistor"),
        ("capacitor", 10, "TCapacitor"),
        ("inductor", 11, "TInductor"),
        ("ground", 2, "TGnd"),
    ] {
        let entry = Entry {
            id: format!("id_component_{name}"),
            code,
            handler: handler.into(),
            source: Source::Library("AnaComps.dll".into()),
            icon: if code == 9 { 2 } else { 0 },
            icon_path: format!("basic/{name}"),
        };
        let row = template(&entry);
        seen.insert(row.label.clone());
        result.push(row);
    }
    for entry in library
        .registry
        .groups()
        .iter()
        .flat_map(|group| &group.entries)
    {
        let row = template(entry);
        if seen.insert(row.label.clone()) {
            result.push(row);
        }
    }
    result
}

pub(super) fn entry(item: &Item) -> Option<Entry> {
    let Item::Component {
        name,
        code,
        handler,
        source,
        icon,
        path,
    } = item
    else {
        return None;
    };
    Some(Entry {
        id: name.clone(),
        code: *code,
        handler: handler.clone(),
        icon: *icon,
        icon_path: path.clone(),
        source: if source.starts_with('[') && source.ends_with(']') {
            Source::Category(source.clone())
        } else {
            Source::Library(source.clone())
        },
    })
}

// Do not require the user to repair every old registration to make an
// unrelated edit. Validate added or changed bindings, including duplicates.
pub(super) fn validate_changes(
    library: &ComponentLibrary,
    old: &[Row],
    new: &[Row],
) -> Result<(), String> {
    let previous: BTreeMap<_, _> = old.iter().map(|row| (row.id, &row.item)).collect();
    let mut symbols = library.symbols();
    for row in new {
        if previous.get(&row.id).copied() == Some(&row.item) {
            continue;
        }
        let Some(candidate) = entry(&row.item) else {
            continue;
        };
        let invalid = |why: &str| format!("{}: {why}", candidate.id);
        if let Source::Category(category) = &candidate.source {
            if !categories(library).contains(&category.trim_matches(['[', ']']).to_owned()) {
                return Err(invalid(
                    "That model category is unavailable in this catalogue.",
                ));
            }
        } else if candidate.code < 0 {
            if !tiara_core::registry_variants::codes(&candidate)
                .iter()
                .any(|code| library.variant_symbols.contains_key(code))
            {
                return Err(invalid(
                    "No supported symbol variants are available for this family.",
                ));
            }
        } else if candidate.handler == "TMacroHandler" {
            let Source::Library(source) = &candidate.source else {
                return Err(invalid("Expected a macro file."));
            };
            let relative = source
                .strip_prefix("$TINA\\")
                .ok_or("Expected a $TINA macro reference.")?;
            check_macro(library, relative)?;
        } else if basic_kind(&candidate).is_none() {
            let mut symbol = candidate
                .identity()
                .ok_or_else(|| invalid("Unsupported component binding."))?
                .symbol;
            if symbols
                .drawing_with_component_fallback(&mut symbol)
                .is_none_or(|drawing| drawing.figures.is_empty())
            {
                return Err(invalid(
                    "No supported symbol drawing was found for this code.",
                ));
            }
        }
    }
    Ok(())
}

fn check_macro(library: &ComponentLibrary, relative: &str) -> Result<(), String> {
    let root = library
        .root
        .as_deref()
        .ok_or("Set up a TINA installation before selecting a macro.")?;
    let file = macro_symbol::file_in(root, relative)
        .ok_or("Choose a .tsm file under the installation's MACROLIB folder.")?;
    let root = root.canonicalize().map_err(|why| why.to_string())?;
    let actual = file
        .canonicalize()
        .map_err(|why| format!("Cannot find the selected macro: {why}"))?;
    if actual
        .strip_prefix(&root)
        .ok()
        .and_then(Path::to_str)
        .and_then(|path| macro_symbol::file_in(&root, path))
        .is_none()
    {
        return Err("The macro is outside the installation's MACROLIB folder.".into());
    }
    let metadata = actual.metadata().map_err(|why| why.to_string())?;
    if !metadata.is_file() || metadata.len() > 64 * 1024 * 1024 {
        return Err("Select a regular macro file up to 64 MiB.".into());
    }
    if macro_symbol::read(&actual).is_none_or(|drawing| drawing.figures.is_empty()) {
        return Err("This macro has no supported embedded TINA symbol.".into());
    }
    Ok(())
}

pub(super) fn picked_macro(library: &ComponentLibrary, file: &Path) -> Result<Item, String> {
    let root = library
        .root
        .as_deref()
        .ok_or("Set up a TINA installation before selecting a macro.")?
        .canonicalize()
        .map_err(|why| why.to_string())?;
    let actual = file.canonicalize().map_err(|why| why.to_string())?;
    let relative = actual
        .strip_prefix(&root)
        .ok()
        .and_then(Path::to_str)
        .ok_or("Choose a macro under the installation's MACROLIB folder.")?
        .replace('/', "\\");
    check_macro(library, &relative)?;
    let name = actual
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("The macro filename is invalid.")?;
    Ok(Item::Component {
        name: name.to_owned(),
        handler: "TMacroHandler".into(),
        icon: 0,
        code: 57,
        source: format!("$TINA\\{relative}"),
        path: String::new(),
    })
}
