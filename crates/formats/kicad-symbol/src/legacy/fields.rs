use super::{Result, Symbol};
use crate::dcm::Documentation;
use std::collections::BTreeSet;
use std::fmt::Write;

pub(super) fn quote(text: &str) -> String {
    let mut result = String::new();
    crate::edit::quote(&mut result, text);
    result
}

pub(super) fn mil(text: &str) -> Result<i32> {
    text.parse::<i32>()
        .ok()
        .filter(|n| n.unsigned_abs() <= 39_370)
        .ok_or_else(|| format!("invalid mil dimension {text}"))
}

pub(super) fn mm(text: &str) -> Result<String> {
    Ok(format!("{:.4}", f64::from(mil(text)?) * 0.0254))
}

// Quoted fields and graphical text support escaped quotes. Keep ordinary
// backslashes, e.g. in Windows datasheet paths, until S-expression quoting.
pub(super) fn words(line: &str) -> Result<Vec<String>> {
    let mut rest = line.trim_ascii_start();
    let mut tokens = Vec::new();
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('"') {
            let mut chars = after.chars();
            let mut text = String::new();
            loop {
                match chars.next().ok_or("unfinished quoted text")? {
                    '"' => break,
                    '\\' if chars.as_str().starts_with(['"', '\\']) => {
                        text.push(chars.next().ok_or("incomplete escape")?);
                    }
                    c => text.push(c),
                }
            }
            rest = chars.as_str();
            if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                return Err("unexpected text after quote".into());
            }
            tokens.push(text);
        } else {
            let at = rest.find(char::is_whitespace).unwrap_or(rest.len());
            tokens.push(rest[..at].to_string());
            rest = &rest[at..];
        }
        rest = rest.trim_ascii_start();
    }
    Ok(tokens)
}

pub(super) fn overbar(text: &str) -> String {
    if text == "~" || !text.contains('~') || text.contains("~{") {
        return text.into();
    }
    let mut active = false;
    let mut result = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '~' {
            if active && matches!(c, ' ' | ')' | '}') {
                result.push('}');
                active = false;
            }
            result.push(c);
        } else if chars.next_if_eq(&'~').is_some() {
            result.push('~');
        } else {
            result.push_str(if active { "}" } else { "~{" });
            active = !active;
        }
    }
    if active {
        result.push('}');
    }
    result
}

pub(super) fn effects(
    size: &str,
    h: &str,
    v: &str,
    bold: bool,
    italic: bool,
    hidden: bool,
) -> Result<String> {
    let size = mm(size)?;
    let mut result = format!("(effects (font (size {size} {size})");
    if bold {
        result.push_str(" (bold yes)");
    }
    if italic {
        result.push_str(" (italic yes)");
    }
    result.push(')');
    let x = match h {
        "L" => " left",
        "R" => " right",
        "C" => "",
        _ => return Err("invalid horizontal alignment".into()),
    };
    let y = match v {
        "T" => " top",
        "B" => " bottom",
        "C" => "",
        _ => return Err("invalid vertical alignment".into()),
    };
    if !x.is_empty() || !y.is_empty() {
        let _ = write!(result, " (justify{x}{y})");
    }
    if hidden {
        result.push_str(" (hide yes)");
    }
    result.push(')');
    Ok(result)
}

pub(super) struct Field {
    name: String,
    value: String,
    layout: String,
}

const MANDATORY: [&str; 4] = ["Reference", "Value", "Footprint", "Datasheet"];
const HIDDEN: &str = "(at 0 0 0) (hide yes) (effects (font (size 1.27 1.27)))";

impl Symbol {
    pub(super) fn field(&mut self, line: &str) -> Result<()> {
        let tokens = words(line)?;
        let [key, value, x, y, size, orient, visible, optional @ ..] = tokens.as_slice() else {
            return Err("incomplete property".into());
        };
        let id = key[1..]
            .parse::<u16>()
            .ok()
            .filter(|n| *n < 4096)
            .ok_or("invalid field ID")?;
        let (h, attr, name) = match optional {
            [] => ("C", "C", ""),
            [name] => ("C", "C", name.as_str()),
            [h, v, rest @ ..] if rest.len() <= 1 => (
                h.as_str(),
                v.as_str(),
                rest.first().map_or("", String::as_str),
            ),
            _ => return Err("invalid field attributes".into()),
        };
        let name = MANDATORY.get(usize::from(id)).map_or_else(
            || {
                if name.is_empty() {
                    format!("Field{id}")
                } else {
                    name.to_string()
                }
            },
            |key| (*key).into(),
        );
        let angle = match orient.as_str() {
            "H" => 0,
            "V" => 90,
            _ => return Err("invalid field orientation".into()),
        };
        let hidden = match visible.as_str() {
            "I" => true,
            "V" => false,
            _ => return Err("invalid field visibility".into()),
        };
        let (v, flags) = attr.split_at_checked(1).ok_or("invalid field alignment")?;
        let (italic, bold) = match flags {
            "" | "NN" => (false, false),
            "IN" => (true, false),
            "NB" => (false, true),
            "IB" => (true, true),
            _ => return Err("invalid field font style".into()),
        };
        let style = effects(size, h, v, bold, italic, false)?;
        let visibility = if hidden || id == 1 && self.hide_value {
            " (hide yes)"
        } else {
            ""
        };
        let layout = format!("(at {} {} {angle}){visibility} {style}", mm(x)?, mm(y)?);
        let value = if value == "~" {
            String::new()
        } else {
            overbar(value)
        };
        if self
            .fields
            .insert(
                id,
                Field {
                    name,
                    value,
                    layout,
                },
            )
            .is_some()
        {
            return Err(format!("duplicate field F{id}"));
        }
        Ok(())
    }

    pub(super) fn properties(
        &self,
        out: &mut String,
        name: &str,
        docs: &Documentation,
        derived: bool,
    ) -> Result<()> {
        let mut keys = BTreeSet::new();
        let mut add = |key: &str, value: &str, layout: &str| -> Result<()> {
            if !keys.insert(key.to_ascii_lowercase()) {
                return Err(format!("duplicate field {key}"));
            }
            let _ = write!(out, " (property {} {} {layout})", quote(key), quote(value));
            Ok(())
        };
        let doc = docs.get(name);
        let parent = docs.get(&self.name);
        for (index, key) in (0u16..).zip(MANDATORY) {
            let field = self.fields.get(&index);
            let default = if index == 0 && self.prefix != "~" {
                self.prefix.as_str()
            } else {
                ""
            };
            let text = field.map_or(default, |f| &f.value);
            let value = match index {
                1 => name,
                3 => doc
                    .filter(|d| !d.datasheet.is_empty())
                    .or_else(|| parent.filter(|d| !d.datasheet.is_empty()))
                    .map_or(text, |d| &d.datasheet),
                _ => text,
            };
            add(key, value, field.map_or(HIDDEN, |f| &f.layout))?;
        }
        let description = doc.map_or("", |d| d.description.as_str());
        if !description.is_empty()
            || !derived
                && !self
                    .fields
                    .values()
                    .any(|f| f.name.eq_ignore_ascii_case("Description"))
        {
            add("Description", description, HIDDEN)?;
        }
        if !derived {
            for (_, f) in self.fields.range(4..) {
                add(&f.name, &f.value, &f.layout)?;
            }
            if self.locked {
                add("ki_locked", "", HIDDEN)?;
            }
        }
        if let Some(doc) = doc
            && !doc.keywords.is_empty()
        {
            add("ki_keywords", &doc.keywords, HIDDEN)?;
        }
        if !self.filters.is_empty() {
            add("ki_fp_filters", &self.filters.join(" "), HIDDEN)?;
        }
        Ok(())
    }
}
