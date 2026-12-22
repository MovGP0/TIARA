//! SVG-only asset loading. Raster documents are unrelated to application icons.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use iced::widget::svg;

pub type Drawings = HashMap<String, svg::Handle>;

pub fn packaged(defaults: &[(&str, &[u8])]) -> Drawings {
    defaults
        .iter()
        .map(|(name, bytes)| ((*name).to_owned(), svg::Handle::from_memory(bytes.to_vec())))
        .collect()
}

pub fn load(directory: &Path) -> Drawings {
    let mut drawings = Drawings::new();
    let Ok(entries) = std::fs::read_dir(directory) else {
        return drawings;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file()
            || !path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
        {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|name| name.to_str()) else {
            continue;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if is_vector(&bytes) {
            drawings.insert(name.to_owned(), svg::Handle::from_memory(bytes));
        }
    }
    drawings
}

/// Low-to-high precedence: packaged data, executable folder, working folder,
/// then the optional user override. Missing files never mask packaged vectors.
pub fn installed(folder: &str, defaults: &[(&str, &[u8])]) -> Drawings {
    let mut drawings = packaged(defaults);
    for root in roots() {
        drawings.extend(load(&root.join(folder)));
    }
    drawings
}

fn roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(executable) = std::env::current_exe() {
        if let Some(parent) = executable.parent() {
            roots.push(parent.join("glyph"));
        }
    }
    if let Ok(directory) = std::env::current_dir() {
        roots.push(directory.join("glyph"));
    }
    if let Some(directory) = std::env::var_os("TIARA_GLYPHS") {
        roots.push(PathBuf::from(directory));
    }
    roots
}

/// An SVG wrapper around a raster image is still a bitmap and is rejected.
pub fn is_vector(bytes: &[u8]) -> bool {
    xmltree::Element::parse(bytes).is_ok_and(|root| root.name == "svg" && vector_element(&root))
}

fn vector_element(element: &xmltree::Element) -> bool {
    matches!(
        element.name.as_str(),
        "svg"
            | "title"
            | "desc"
            | "g"
            | "path"
            | "circle"
            | "rect"
            | "ellipse"
            | "line"
            | "polyline"
            | "polygon"
    ) && element.attributes.iter().all(|(key, value)| {
        !key.to_ascii_lowercase().starts_with("on")
            && !key.contains("href")
            && !value.to_ascii_lowercase().contains("url(")
    }) && element.children.iter().all(|child| {
        if let xmltree::XMLNode::Element(child) = child {
            vector_element(child)
        } else {
            true
        }
    })
}

#[cfg(test)]
#[path = "vector_icons_tests.rs"]
mod vector_icons_tests;
