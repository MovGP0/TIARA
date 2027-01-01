use super::{ClipboardPaper, Dom, select};
use std::collections::HashMap;
use wasm_bindgen::JsCast;
use web_sys::{Element, SvgElement, SvgsvgElement};

const PAINT: &[&str] = &[
    "color",
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "opacity",
    "display",
    "visibility",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "text-decoration",
    "text-anchor",
    "dominant-baseline",
    "white-space",
    "vector-effect",
];
const DECORATIONS: &str = concat!(
    ".result-playback-position, .result-zoom-box, .result-selection, ",
    ".phasor-hit-target, .phasor-drawing-hit, .phasor-drawing-preview, .phasor-drawing-target, .curve-drawing-interactions, ",
    "[data-result-text-preview], [data-result-text-placement], .result-text-overlay, [data-equation-link], ",
    "rect[data-annotation-hit], line[data-annotation-hit][stroke=\"transparent\"], title",
);

#[derive(Clone, Copy)]
pub(super) enum Destination {
    Clipboard,
    Picture,
}

fn renamed(value: &str, ids: &HashMap<String, String>) -> String {
    let mut result = String::new();
    let mut rest = value;
    while let Some((head, tail)) = rest.split_once("url(") {
        result.push_str(head);
        result.push_str("url(");
        let Some((raw, after)) = tail.split_once(')') else {
            rest = tail;
            break;
        };
        let key = raw.trim().trim_matches(['\'', '"']);
        if let Some(name) = key.strip_prefix('#').and_then(|id| ids.get(id)) {
            result.push('#');
            result.push_str(name);
        } else {
            result.push_str(raw);
        }
        result.push(')');
        rest = after;
    }
    result.push_str(rest);
    result
}

fn sanitize(node: &Element, ids: &HashMap<String, String>) -> Dom<()> {
    let attributes = node.attributes();
    // Removing an attribute changes the live NamedNodeMap immediately.
    for slot in (0..attributes.length()).rev() {
        let Some(attribute) = attributes.item(slot) else {
            continue;
        };
        let name = attribute.name();
        if matches!(name.as_str(), "class" | "tabindex" | "role")
            || name.starts_with("aria-")
            || name.starts_with("data-")
        {
            node.remove_attribute(&name)?;
            continue;
        }
        let value = attribute.value();
        if value.contains("url(") {
            node.set_attribute(&name, &renamed(&value, ids))?;
        } else if matches!(name.as_str(), "href" | "xlink:href")
            && let Some(target) = value.strip_prefix('#').and_then(|id| ids.get(id))
        {
            node.set_attribute(&name, &format!("#{target}"))?;
        }
    }
    Ok(())
}

impl ClipboardPaper {
    fn resolve_paint(&self, source: &Element, copy: &Element) -> Dom<()> {
        let Some(style) = self.window.get_computed_style(source)? else {
            return Ok(());
        };
        let target = copy.unchecked_ref::<SvgElement>().style();
        for property in PAINT {
            let value = style.get_property_value(property)?;
            if !value.is_empty() {
                target.set_property(property, &value)?;
            }
        }
        Ok(())
    }

    pub(super) fn detach(
        &self,
        source: &Element,
        prefix: &str,
        destination: Destination,
    ) -> Dom<SvgsvgElement> {
        let copy: SvgsvgElement = source.clone_node_with_deep(true)?.unchecked_into();
        self.resolve_paint(source, &copy)?;
        for (original, clone) in select(source, "*")?.iter().zip(select(&copy, "*")?) {
            self.resolve_paint(original, &clone)?;
        }
        for element in select(&copy, DECORATIONS)? {
            element.remove();
        }
        if matches!(destination, Destination::Clipboard) {
            for cursor in select(&copy, ".result-cursor, .digital-cursor")? {
                cursor.remove();
            }
        }
        let children = select(&copy, "*")?;
        let nodes = std::iter::once(copy.unchecked_ref::<Element>()).chain(&children);
        let mut ids = HashMap::new();
        for element in nodes.clone() {
            if let Some(id) = element.get_attribute("id").filter(|id| !id.is_empty()) {
                let name = format!("{prefix}-{}", ids.len());
                element.set_attribute("id", &name)?;
                ids.insert(id, name);
            }
        }
        for element in nodes {
            sanitize(element, &ids)?;
        }
        Ok(copy)
    }
}
