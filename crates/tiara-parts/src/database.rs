//! Database parts refer to previously loaded symbols. No SQL or filesystem access.
use super::{Component, Field};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Kept in native memory only. Do not derive Debug or Serialize for credentials.
pub enum Connection {
    Dsn {
        name: String,
        username: String,
        password: String,
    },
    Driver {
        name: String,
        connection_string: String,
    },
}

#[derive(Serialize)]
pub struct Profile {
    pub name: String,
    pub description: String,
    pub global_keys: bool,
    pub timeout_seconds: u32,
    pub tables: Vec<Table>,
    #[serde(skip)]
    pub connection: Connection,
}

#[derive(Serialize)]
pub struct Table {
    pub prefix: String,
    pub table: String,
    pub key: String,
    pub symbol: String,
    pub fields: Vec<Binding>,
    pub exclude_bom: String,
    pub exclude_board: String,
    pub exclude_sim: String,
}

#[derive(Serialize)]
pub struct Binding {
    pub column: String,
    pub field: String,
    pub display: Display,
}

#[derive(Serialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent library field display switches"
)]
pub struct Display {
    pub placed: bool,
    pub chooser: bool,
    pub show_name: bool,
    pub inherit: bool,
}

pub type Row = BTreeMap<String, String>;

pub struct Part {
    pub key: String,
    pub library: String,
    pub symbol: String,
    pub fields: Vec<Field>,
    pub exclude_bom: Option<bool>,
    pub exclude_board: Option<bool>,
    pub exclude_sim: Option<bool>,
}

impl Table {
    /// Read only the mapped columns, once each.
    #[must_use]
    pub fn columns(&self) -> BTreeSet<&str> {
        [
            &self.key,
            &self.symbol,
            &self.exclude_bom,
            &self.exclude_board,
            &self.exclude_sim,
        ]
        .into_iter()
        .chain(self.fields.iter().map(|f| &f.column))
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .collect()
    }

    /// # Errors
    /// Missing columns, invalid references, and ambiguous exclusion flags fail the import.
    pub fn bind(&self, row: &Row, global_keys: bool) -> Result<Part, String> {
        let get = |key: &str| {
            row.get(key)
                .map(String::as_str)
                .ok_or_else(|| format!("Missing database column {key}."))
        };
        let flag = |col: &str| -> Result<Option<bool>, String> {
            if col.is_empty() {
                return Ok(None);
            }
            match get(col)?.trim() {
                "0" => Ok(Some(false)),
                "1" => Ok(Some(true)),
                _ => Err(format!("Expected 0 or 1 in {col}.")),
            }
        };
        let key = get(&self.key)?;
        if key.trim().is_empty() || key.contains(':') || key.chars().any(char::is_control) {
            return Err("Invalid database part key.".into());
        }
        let (library, symbol) =
            reference(get(&self.symbol)?).ok_or("Expected a Library:Symbol reference.")?;
        let mut fields = Vec::new();
        for f in &self.fields {
            let value = get(&f.column)?;
            if f.field == "Footprint" && !matches!(value, "" | "~") && reference(value).is_none() {
                return Err("Expected a Library:Footprint reference.".into());
            }
            fields.push(Field {
                name: f.field.clone(),
                value: value.into(),
            });
        }
        Ok(Part {
            key: if global_keys || self.prefix.is_empty() {
                key.into()
            } else {
                format!("{}/{key}", self.prefix)
            },
            symbol: symbol.into(),
            library: library.into(),
            fields,
            exclude_bom: flag(&self.exclude_bom)?,
            exclude_board: flag(&self.exclude_board)?,
            exclude_sim: flag(&self.exclude_sim)?,
        })
    }
}

fn reference(value: &str) -> Option<(&str, &str)> {
    value
        .split_once(':')
        .filter(|(l, n)| !l.trim().is_empty() && !n.trim().is_empty() && !n.contains(':'))
}

impl Part {
    /// Keep the base artwork and terminals. The format adapter refreshes any
    /// field-derived simulation assignment after applying the overrides.
    #[must_use]
    pub fn apply(self, source: &Component) -> Component {
        let mut part = source.clone();
        part.name = self.key;
        for f in self.fields {
            if let Some(old) = part.fields.iter_mut().find(|old| old.name == f.name) {
                old.value = f.value;
            } else {
                part.fields.push(f);
            }
        }
        if let Some(v) = self.exclude_bom {
            part.include_in_bom = !v;
        }
        if let Some(v) = self.exclude_board {
            part.on_board = !v;
        }
        if let Some(v) = self.exclude_sim {
            part.exclude_from_sim = v;
        }
        part
    }
}
