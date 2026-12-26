use crate::{
    MAX_RESPONSE,
    codec::{Details, Endpoints, Entry},
    invalid,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Error, Result},
};
use tiara_format_ports::{Import, ImportMapper};
use tiara_parts::{Field, database::Part, remote::Choice};

pub struct Categories;
pub struct Choices;
pub struct PartDetails<'a> {
    pub requested: &'a str,
    pub listed_name: &'a str,
}

fn parse<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    if bytes.len() > MAX_RESPONSE {
        return Err(invalid("HTTP library response exceeds 4 MiB."));
    }
    serde_json::from_slice(bytes).map_err(|_| invalid("Invalid HTTP library response."))
}

/// Check the presence of the documented resources. The server cannot redirect requests.
/// # Errors
/// Returns an error when the v1 discovery response is malformed.
pub fn validate_endpoints(bytes: &[u8]) -> Result<()> {
    parse::<Endpoints>(bytes).map(|_| ())
}

fn validate_id(id: &str) -> Result<()> {
    if id.trim().is_empty()
        || id.len() > 512
        || matches!(id, "." | "..")
        || id.contains(['/', '\\', '%', '?', '#'])
        || id.chars().any(char::is_control)
    {
        return Err(invalid("Invalid HTTP library identifier."));
    }
    Ok(())
}

fn entries(bytes: &[u8], category: bool) -> Result<Vec<Choice>> {
    let rows: Vec<Entry> = parse(bytes)?;
    if rows.len() > 50_000 {
        return Err(invalid("Too many HTTP library entries."));
    }
    let mut ids = BTreeSet::new();
    let mut choices = Vec::new();
    for row in rows {
        validate_id(&row.id)?;
        if !ids.insert(row.id.clone()) || (category && row.name.trim().is_empty()) {
            return Err(invalid("Duplicate ID or missing category name."));
        }
        let name = if row.name.is_empty() {
            row.id.clone()
        } else {
            row.name
        };
        choices.push(Choice {
            id: row.id,
            name,
            description: row.description,
            fields: row
                .fields
                .into_iter()
                .map(|(name, f)| Field {
                    name,
                    value: f.value,
                })
                .collect(),
        });
    }
    Ok(choices)
}

impl Import<Vec<Choice>> for Categories {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Vec<Choice>> {
        entries(bytes, true)
    }
}
impl Import<Vec<Choice>> for Choices {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Vec<Choice>> {
        entries(bytes, false)
    }
}

fn flag(value: &str) -> Result<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "y" => Ok(true),
        "0" | "false" | "no" | "n" => Ok(false),
        _ => Err(invalid("Invalid HTTP library boolean.")),
    }
}

fn name(field: &str) -> &str {
    match field.to_ascii_lowercase().as_str() {
        "footprint" => "Footprint",
        "value" => "Value",
        "reference" => "Reference",
        "datasheet" => "Datasheet",
        "description" => "Description",
        "keywords" => "ki_keywords",
        _ => field,
    }
}

fn reference(s: &str) -> Result<(&str, &str)> {
    s.split_once(':')
        .filter(|(l, n)| !l.trim().is_empty() && !n.trim().is_empty() && !n.contains(':'))
        .ok_or_else(|| invalid("Invalid library reference in HTTP part."))
}

impl Import<Part> for PartDetails<'_> {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Part> {
        self.to_model(&parse::<Details>(bytes)?)
    }
}
impl ImportMapper<Details, Part> for PartDetails<'_> {
    type Error = Error;
    fn to_model(&self, doc: &Details) -> Result<Part> {
        let row = &doc.entry;
        validate_id(&row.id)?;
        if row.id != self.requested {
            return Err(invalid("Server returned a different part ID."));
        }
        let (library, symbol) = reference(&doc.symbol_id)?;
        let key = if row.name.is_empty() {
            self.listed_name
        } else {
            &row.name
        };
        if key.trim().is_empty()
            || key.contains(':')
            || key.chars().any(char::is_control)
            || row.fields.len() > 4093
        {
            return Err(invalid("Invalid part name or excessive field count."));
        }
        let mut fields = BTreeMap::new();
        for (n, f) in &row.fields {
            let field = name(n);
            if field.trim().is_empty()
                || field.starts_with("TIARA_")
                || fields.insert(field, f.value.clone()).is_some()
            {
                return Err(invalid("Empty, reserved or ambiguous field in HTTP part."));
            }
            if field == "Footprint" && !matches!(f.value.as_str(), "" | "~") {
                reference(&f.value)?;
            }
            if let Some(visible) = &f.visible {
                flag(visible)?;
            }
        }
        if !row.description.is_empty() {
            fields
                .entry("Description")
                .or_insert_with(|| row.description.clone());
        }
        if let Some(keywords) = &doc.keywords {
            fields
                .entry("ki_keywords")
                .or_insert_with(|| keywords.clone());
        }
        if !doc.footprint_filters.is_empty() {
            fields
                .entry("ki_fp_filters")
                .or_insert_with(|| doc.footprint_filters.join(" "));
        }
        Ok(Part {
            key: key.into(),
            library: library.into(),
            symbol: symbol.into(),
            fields: fields
                .into_iter()
                .map(|(name, value)| Field {
                    name: name.into(),
                    value,
                })
                .collect(),
            exclude_bom: doc.exclude_from_bom.as_deref().map(flag).transpose()?,
            exclude_board: doc.exclude_from_board.as_deref().map(flag).transpose()?,
            exclude_sim: doc.exclude_from_sim.as_deref().map(flag).transpose()?,
        })
    }
}
