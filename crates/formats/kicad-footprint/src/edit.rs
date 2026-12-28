//! Source-preserving edits of a single modern footprint.
//!
//! Indexes refer to direct children of the original expression. Only edited
//! spans (and board-frame orientations affected by rotation) are replaced.
//! The parsed footprint projection is never used to reserialize the input.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;
use tiara_kicad_sexpr::{Node, parse_document, parse_record};

mod geometry;
mod origin;
mod protect;
#[cfg(test)]
mod tests;
mod validate;

pub use origin::recenter;

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Record {
    pub index: usize,
    pub tag: String,
    pub text: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub index: Option<usize>,
    pub text: String,
}

type Result<T> = std::result::Result<T, String>;
const MAX_DOCUMENT: usize = 16 * 1024 * 1024;
const MAX_RECORDS: usize = 65_536;

fn document(source: &str) -> Result<(Node, Vec<Range<usize>>)> {
    if source.len() > MAX_DOCUMENT {
        return Err("Footprint exceeds 16 MiB".into());
    }
    let (root, spans) = parse_document(source, "footprint").map_err(|e| e.to_string())?;
    if root.at(1).is_none_or(str::is_empty) || spans.len() > MAX_RECORDS {
        return Err("Missing footprint name or excessive footprint record count".into());
    }
    Ok((root, spans))
}

fn tag(node: &Node) -> &str {
    node.at(0).or_else(|| node.text()).unwrap_or_default()
}

fn editable(node: &Node, board: bool) -> bool {
    match tag(node) {
        "locked" | "placed" => true,
        _ if node.text().is_some() => false,
        "at" => board,
        "layer"
        | "descr"
        | "tags"
        | "height"
        | "attr"
        | "private_layers"
        | "property"
        | "solder_mask_margin"
        | "solder_paste_margin"
        | "solder_paste_ratio"
        | "solder_paste_margin_ratio"
        | "clearance"
        | "zone_connect"
        | "thermal_width"
        | "thermal_gap"
        | "autoplace_cost90"
        | "autoplace_cost180"
        | "pad"
        | "model"
        | "group"
        | "zone"
        | "fp_text"
        | "fp_text_box"
        | "fp_line"
        | "fp_circle"
        | "fp_rect"
        | "fp_curve"
        | "fp_arc"
        | "fp_poly" => true,
        _ => false,
    }
}

/// List editable items with exact original spelling and stable source indexes.
///
/// # Errors
/// Requires one bounded footprint document.
pub fn records(source: &str, board: bool) -> Result<Vec<Record>> {
    let (root, spans) = document(source)?;
    Ok(root
        .items()
        .iter()
        .zip(spans)
        .enumerate()
        .skip(2)
        .filter(|(_, (node, _))| editable(node, board))
        .map(|(index, (node, span))| Record {
            index,
            tag: tag(node).into(),
            text: source[span].into(),
        })
        .collect())
}

fn replacement(text: &str, board: bool) -> Result<Node> {
    let node = if matches!(text, "locked" | "placed") {
        Node::Atom(text.into())
    } else {
        let token = text
            .strip_prefix('(')
            .unwrap_or("")
            .trim_start()
            .split(|c: char| c.is_whitespace() || matches!(c, '(' | ')'))
            .next()
            .unwrap_or("");
        parse_record(text, token).map_err(|e| e.to_string())?.0
    };
    if !editable(&node, board) {
        return Err("Unsupported or protected footprint item".into());
    }
    Ok(node)
}

fn flag(node: &Node, name: &str) -> Result<bool> {
    let start = match tag(node) {
        "footprint" | "model" | "group" | "fp_text_box" => 2,
        "pad" => 4,
        "property" | "fp_text" => 3,
        _ => 1,
    };
    let mut flags = node
        .items()
        .iter()
        .skip(start)
        .filter(|child| tag(child) == name);
    let Some(value) = flags.next() else {
        return Ok(false);
    };
    if flags.next().is_some() {
        return Err(format!("Duplicate {name} flag"));
    }
    match value.items() {
        [] | [_] => Ok(true),
        [_, state] if state.text() == Some("yes") => Ok(true),
        [_, state] if state.text() == Some("no") => Ok(false),
        _ => Err(format!("Invalid {name} flag")),
    }
}

#[derive(Default)]
struct Plan<'a> {
    edits: BTreeMap<usize, &'a str>,
    additions: Vec<&'a str>,
    angle: Option<f64>,
    unlocked: bool,
}

impl<'a> Plan<'a> {
    fn prepare(root: &Node, board: bool, changes: &'a [Change]) -> Result<Self> {
        let mut plan = Self::default();
        if changes.len() > MAX_RECORDS {
            return Err("Too many footprint changes".into());
        }
        let mut budget = MAX_DOCUMENT;
        for change in changes {
            budget = budget
                .checked_sub(change.text.len())
                .ok_or("Excessive footprint changes")?;
            let text = change.text.trim();
            let previous = if let Some(index) = change.index {
                let old = root
                    .items()
                    .get(index)
                    .filter(|n| index >= 2 && editable(n, board))
                    .ok_or("Invalid or protected footprint index")?;
                if plan.edits.insert(index, text).is_some() {
                    return Err("Duplicate footprint change index".into());
                }
                Some(old)
            } else {
                if text.is_empty() {
                    return Err("Cannot append an empty record".into());
                }
                plan.additions.push(text);
                None
            };
            let next = if text.is_empty() {
                None
            } else {
                Some(replacement(text, board)?)
            };
            protect::check(previous, next.as_ref(), board)?;
            if let Some(node) = &next {
                validate::record(node).map_err(|e| format!("Invalid {}: {e}", tag(node)))?;
            }
            if previous.is_some_and(|n| tag(n) == "locked") {
                plan.unlocked = next.as_ref().is_none_or(|n| n.at(1) == Some("no"));
            }
            if let Some(at) = next
                .as_ref()
                .filter(|n| tag(n) == "at" && previous != Some(*n))
            {
                plan.angle = Some(validate::angle(at)?);
            }
        }
        Ok(plan)
    }

    fn rotation(&self, root: &Node) -> Result<f64> {
        let Some(angle) = self.angle else {
            return Ok(0.0);
        };
        if root.child("transform").is_some() {
            return Err("Unsupported board transform".into());
        }
        let old = root.need("at").map_err(|e| e.to_string())?;
        if flag(root, "locked")? && !self.unlocked {
            return Err("Unlock the footprint before moving it".into());
        }
        Ok((angle - validate::angle(old)?) % 360.)
    }

    fn render(self, source: &str, root: &Node, spans: Vec<Range<usize>>) -> Result<String> {
        let delta = self.rotation(root)?;
        let mut output = String::with_capacity(source.len());
        let mut cursor = 0;
        for (index, span) in spans.into_iter().enumerate() {
            let node = &root.items()[index];
            output.push_str(&source[cursor..span.start]);
            cursor = span.end;
            let text = self
                .edits
                .get(&index)
                .copied()
                .unwrap_or_else(|| &source[span]);
            if delta != 0.0
                && !text.is_empty()
                && index >= 2
                && matches!(
                    node.at(0),
                    Some("pad" | "property" | "fp_text" | "fp_text_box")
                )
            {
                output.push_str(&rotated(text, tag(node), delta)?);
            } else if matches!(text, "locked" | "placed") && node.text().is_none() {
                // A list can touch other atoms. A bare flag cannot, since it
                // would merge into the footprint name or its adjacent flag.
                output.push(' ');
                output.push_str(text);
                output.push(' ');
            } else {
                output.push_str(text);
            }
        }
        let indent = if source.contains("\r\n") {
            "\r\n  "
        } else {
            "\n  "
        };
        for extra in self.additions {
            output.push_str(indent);
            output.push_str(extra);
        }
        output.push_str(&source[cursor..]);
        Ok(output)
    }
}

// File positions are footprint-local but pad and text angles are absolute.
// Replace only the angle token, keeping whitespace, comments and trailing
// tokens such as "unlocked" in old fp_text records.
fn rotated(text: &str, key: &str, delta: f64) -> Result<String> {
    let (item, ranges) = parse_record(text, key).map_err(|e| e.to_string())?;
    let (name, index) = if key == "fp_text_box" {
        ("angle", 1)
    } else {
        ("at", 3)
    };
    let mut positions = item
        .items()
        .iter()
        .zip(&ranges)
        .filter(|(n, _)| n.at(0) == Some(name));
    let Some((pose, span)) = positions.next() else {
        return match key {
            "fp_text_box" => Ok(format!("{} (angle {delta}))", &text[..text.len() - 1])),
            "property" => Ok(text.into()),
            _ => Err(format!("Missing {key} orientation")),
        };
    };
    if positions.next().is_some() {
        return Err(format!("Duplicate {key} orientation"));
    }
    let (_, tokens) = parse_record(&text[span.clone()], name).map_err(|e| e.to_string())?;
    let mut result = text.to_string();
    if pose.at(index).is_some_and(|s| s != "unlocked") {
        let current = validate::number(pose, index)?;
        let range = &tokens[index];
        result.replace_range(
            span.start + range.start..span.start + range.end,
            &format!("{}", (current + delta) % 360.),
        );
    } else {
        let after = tokens
            .get(index - 1)
            .ok_or("Incomplete footprint orientation")?
            .end;
        result.insert_str(span.start + after, &format!(" {delta}"));
    }
    Ok(result)
}

/// Apply a batch to the original source. All indexes are evaluated before
/// deletions. An absent index appends a record and empty text deletes one.
///
/// # Errors
/// Invalid records, ambiguous references, unsafe placement changes and
/// electrical identity changes are rejected without emitting partial edits.
pub fn apply(source: &str, board: bool, changes: &[Change]) -> Result<String> {
    let (root, spans) = document(source)?;
    if changes.is_empty() {
        return Ok(source.into());
    }
    let plan = Plan::prepare(&root, board, changes)?;
    let needs_unlock = plan.angle.is_some() && flag(&root, "locked")?;
    let output = plan.render(source, &root, spans)?;
    let (next, _) = document(&output)?;
    if next.at(1) != root.at(1) {
        return Err("Footprint name must not change".into());
    }
    if needs_unlock && flag(&next, "locked")? {
        return Err("Unlock the footprint before moving it".into());
    }
    protect::verify(&next)?;
    Ok(output)
}
