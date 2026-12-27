//! Patch the original property tokens. Re-encoding a resolved component would
//! flatten inheritance and lose layout, private flags and unsupported clauses.
use super::{Symbols, codec};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use tiara_kicad_sexpr::{MAX_CHILD_BYTES, Node, parse_record};
use tiara_parts::Field;

#[cfg(test)]
mod tests;

const MAX_FIELDS: usize = 4096;

struct Source {
    root: Node,
    spans: Vec<Range<usize>>,
}

impl Source {
    fn read(text: &str) -> Result<Self, String> {
        let (root, spans) = parse_record(text, "symbol").map_err(|e| e.to_string())?;
        if root.at(1).is_none_or(str::is_empty) {
            return Err("Missing symbol name".into());
        }
        Ok(Self { root, spans })
    }

    fn properties(&self) -> Result<Vec<codec::Property<'_>>, String> {
        let properties = codec::definition(&self.root)
            .map_err(|e| e.to_string())?
            .properties;
        if properties.len() > MAX_FIELDS {
            return Err("Too many symbol properties".into());
        }
        let mut keys = BTreeSet::new();
        for p in &properties {
            if p.key.trim().is_empty() || !keys.insert(p.key) {
                return Err("Missing or duplicate property name in symbol".into());
            }
        }
        Ok(properties)
    }

    fn replace(&self, text: &str, fields: &[Field]) -> Result<String, String> {
        let mut remaining = updates(fields)?;
        let mut output = String::with_capacity(text.len());
        let mut cursor = 0;
        let mut insertion = self.spans[1].end;
        let mut properties = self.properties()?.into_iter();
        for (item, span) in self.root.items().iter().zip(&self.spans).skip(2) {
            if item.at(0) == Some("extends") {
                insertion = span.end;
            }
            if item.at(0) != Some("property") {
                continue;
            }
            insertion = span.end;
            let p = properties.next().ok_or("Missing property")?;
            match remaining.remove(p.key) {
                Some(value) if value == p.value => (),
                Some(value) => {
                    let (_, items) =
                        parse_record(&text[span.clone()], "property").map_err(|e| e.to_string())?;
                    let token = &items[2 + usize::from(p.private)];
                    output.push_str(&text[cursor..span.start + token.start]);
                    quote(&mut output, value);
                    cursor = span.start + token.end;
                }
                None => {
                    output.push_str(&text[cursor..span.start]);
                    // Keep the surrounding tokens separate even for compact input.
                    if !output.ends_with(char::is_whitespace)
                        && !text[span.end..].starts_with(['(', ')'])
                        && !text[span.end..].starts_with(char::is_whitespace)
                    {
                        output.push(' ');
                    }
                    cursor = span.end;
                }
            }
        }
        output.push_str(&text[cursor..insertion]);
        for field in fields {
            if remaining.contains_key(field.name.as_str()) {
                output.push_str(" (property ");
                quote(&mut output, &field.name);
                output.push(' ');
                quote(&mut output, &field.value);
                output.push(')');
            }
        }
        output.push_str(&text[insertion..]);
        // Escaping or adding direct fields can exceed the parser's record limits.
        parse_record(&output, "symbol").map_err(|e| e.to_string())?;
        Ok(output)
    }
}

fn updates(fields: &[Field]) -> Result<BTreeMap<&str, &str>, String> {
    if fields.len() > MAX_FIELDS {
        return Err("Too many symbol properties".into());
    }
    let mut budget = MAX_CHILD_BYTES;
    let mut values = BTreeMap::new();
    for field in fields {
        budget = budget
            .checked_sub(field.name.len() + field.value.len())
            .ok_or("Symbol properties exceed the record limit")?;
        if field.name.trim().is_empty()
            || field.name.chars().any(char::is_control)
            || field.value.contains('\0')
            || values
                .insert(field.name.as_str(), field.value.as_str())
                .is_some()
        {
            return Err("Invalid or duplicate symbol property".into());
        }
    }
    Ok(values)
}

pub fn quote(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
}

impl Symbols {
    /// Return the name declared by a single source definition.
    ///
    /// # Errors
    /// The text must contain exactly one named symbol record.
    pub fn definition_name(text: &str) -> Result<String, String> {
        let source = Source::read(text)?;
        source
            .root
            .require(1)
            .map(String::from)
            .map_err(|e| e.to_string())
    }

    /// Read direct properties, preserving unexpanded values in source order.
    ///
    /// # Errors
    /// Rejects invalid definitions and missing or duplicate property names.
    pub fn definition_fields(text: &str) -> Result<Vec<Field>, String> {
        Ok(Source::read(text)?
            .properties()?
            .into_iter()
            .map(|p| Field {
                name: p.key.into(),
                value: p.value.into(),
            })
            .collect())
    }

    /// Replace the complete set of direct properties on one definition.
    ///
    /// Omitted keys are removed. Existing properties retain their order and
    /// formatting, and new keys follow them in the supplied order.
    ///
    /// # Errors
    /// Rejects invalid records, duplicate names and excessive property data.
    pub fn edit_definition(text: &str, fields: &[Field]) -> Result<String, String> {
        Source::read(text)?.replace(text, fields)
    }
}
