//! Remove a replaced model from a library copy only when its last link goes away.
use super::{Node, Result, reference, unique};
use std::collections::BTreeSet;
use tiara_kicad_sexpr::{parse, parse_document};

fn retain_links(node: &Node, removed: &mut BTreeSet<&str>) {
    if let Some(value) = node.text() {
        if let Some(name) = value.strip_prefix("kicad-embed://") {
            removed.remove(name);
        }
    } else {
        for child in node.items() {
            retain_links(child, removed);
        }
    }
}

/// Drop only embedded model files formerly used by explicit model records.
/// Keep pre-existing unused files and references shared with other records.
///
/// # Errors
/// Returns an error on malformed documents or ambiguous attachment tables.
pub fn remove_unlinked_models(before: &str, mut updated: String) -> Result<String> {
    if !before.contains("kicad-embed://") {
        return Ok(updated);
    }
    let old = parse(before.as_bytes(), "footprint")?;
    let mut removed = old
        .children("model")
        .filter_map(|item| reference(item.at(1)?).ok())
        .collect::<BTreeSet<_>>();
    if removed.is_empty() {
        return Ok(updated);
    }
    let (root, spans) = parse_document(&updated, "footprint")?;
    retain_links(&root, &mut removed);
    if removed.is_empty() || unique(&root, "embedded_files")?.is_none() {
        return Ok(updated);
    }
    let Some((_, span)) = root
        .items()
        .iter()
        .zip(spans)
        .find(|(n, _)| n.at(0) == Some("embedded_files"))
    else {
        return Ok(updated);
    };
    let (table, entries) = parse_document(&updated[span.clone()], "embedded_files")?;
    for (file, range) in table.items().iter().zip(entries).skip(1).rev() {
        if file.at(0) == Some("file")
            && file.value("type") == Some("model")
            && file.value("name").is_some_and(|s| removed.contains(s))
        {
            updated.replace_range(span.start + range.start..span.start + range.end, "");
        }
    }
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PreparedModel, resources};

    #[test]
    fn only_the_last_model_reference_releases_an_attachment() -> Result<()> {
        let placed = r#"(model "kicad-embed://part.stl")"#;
        let other = r#"(model "kicad-embed://extra.stl")"#;
        let source = format!(r#"(footprint "Example" (layer "F.Cu") {placed} {placed} {other})"#);
        let source = PreparedModel::new("part.stl", b"first")?.embed(&source)?;
        let source = PreparedModel::new("extra.stl", b"other")?
            .embed(&source)?
            .replace(other, "");
        let once = source.replacen(placed, "", 1);
        assert_eq!(remove_unlinked_models(&source, once.clone())?, once);
        let after = remove_unlinked_models(&once, once.replace(placed, ""))?;
        let files = resources(&parse(after.as_bytes(), "footprint")?)?;
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].decode()?, b"other");
        Ok(())
    }
}
