//! An imported PCB owns its placed footprints, even when they share a library name.
use super::{
    Arc, BTreeMap, BTreeSet, Document, Footprint, Item, MAX_BYTES, MAX_PART, Node, Parsed, Path,
    Resource, Result, Source, error, files, parse_document, read, reference, resources,
};

fn identity(node: &Node) -> Option<&str> {
    node.value("uuid").or_else(|| node.value("tstamp"))
}

fn locked_members(root: &Node) -> Result<BTreeSet<&str>> {
    let mut groups = BTreeMap::new();
    let mut pending = Vec::new();
    for group in root.children("group") {
        let members = group
            .need("members")
            .map_err(error)?
            .items()
            .iter()
            .skip(1)
            .map(|member| member.text().ok_or("Malformed group member."))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if group.flag("locked", false).map_err(error)? {
            pending.extend(members.iter().copied());
        }
        if let Some(id) = identity(group).or_else(|| group.value("id"))
            && groups.insert(id, members).is_some()
        {
            return Err("Duplicate board group identifier.".into());
        }
    }
    let mut locked = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if locked.insert(id)
            && let Some(nested) = groups.get(id)
        {
            pending.extend(nested.iter().copied());
        }
    }
    Ok(locked)
}

pub(super) fn label(root: &Node, slot: usize) -> String {
    let reference = root
        .children("property")
        .find(|p| p.at(1) == Some("Reference"))
        .or_else(|| {
            root.children("fp_text")
                .find(|p| p.at(1) == Some("reference"))
        })
        .and_then(|p| p.at(2))
        .filter(|r| !r.is_empty())
        .unwrap_or("?");
    format!(
        "{reference} · {} · #{}",
        root.at(1).unwrap_or_default(),
        slot + 1
    )
}

pub(in super::super) fn board(path: &Path) -> Result<Vec<Item>> {
    let input = String::from_utf8(read(path, MAX_BYTES)?).map_err(error)?;
    let (root, spans) = parse_document(&input, "kicad_pcb").map_err(error)?;
    if root.child("module").is_some() {
        return Err("Upgrade legacy board modules in KiCad before editing.".into());
    }
    let name = files::name(path)?;
    let library = format!("{name}.kicad_pcb");
    let locked = locked_members(&root)?;
    let spans: Vec<_> = root
        .items()
        .iter()
        .zip(spans)
        .filter_map(|(node, span)| (node.at(0) == Some("footprint")).then_some(span))
        .collect();
    if spans.is_empty() || spans.len() > 50_000 || spans.iter().any(|span| span.len() > MAX_PART) {
        return Err("Choose a board with 1–50,000 footprints of up to 16 MiB each.".into());
    }
    let document = Arc::new(Document {
        name,
        board: true,
        input,
        spans,
        attachments: resources(&root)
            .map_err(error)?
            .into_iter()
            .map(|file| (file.name.clone(), file))
            .collect(),
    });
    root.children("footprint")
        .enumerate()
        .map(|(slot, footprint)| {
            let source = Source {
                document: Arc::clone(&document),
                slot,
                revision: 0,
                changed: None,
                group_locked: identity(footprint).is_some_and(|id| locked.contains(id)),
            };
            let mut item = Parsed::from_tree(footprint, &document)?.item(path, &library, source)?;
            item.name = label(footprint, slot);
            item.search.push('\n');
            item.search.push_str(&item.name.to_lowercase());
            Ok(item)
        })
        .collect()
}

// The PCB can carry shared embedded data. Resolve only explicit references,
// never an arbitrary name from a different footprint or from disk.
pub(super) fn attach_models(
    files: &mut Vec<Resource>,
    footprint: &Footprint,
    document: &Document,
) -> Result<()> {
    for model in &footprint.models {
        let Ok(name) = reference(&model.path) else {
            continue;
        };
        let Some(file) = document
            .attachments
            .get(name)
            .filter(|file| file.kind == "model")
        else {
            continue;
        };
        if files.iter().any(|entry| entry.name == name) {
            continue;
        }
        if files.len() >= 256 {
            return Err("Too many attached footprint resources.".into());
        }
        files.push(file.clone());
    }
    Ok(())
}
