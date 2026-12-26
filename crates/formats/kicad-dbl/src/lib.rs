//! Local `KiCad` database profiles. Reading a file never connects to a server.
#![forbid(unsafe_code)]
pub mod codec;
use codec::{Document, Library, Source};
use std::{
    collections::BTreeSet,
    io::{Error, ErrorKind, Result},
};
use tiara_format_ports::{Format, Import, ImportMapper};
use tiara_parts::database::{Binding, Connection, Display, Profile, Table};

pub const FORMAT: Format = Format {
    id: "kicad-dbl",
    name: "KiCad database library",
    extensions: &["kicad_dbl"],
};
pub const MAX_BYTES: usize = 4 * 1024 * 1024;

pub struct Database;
pub struct Mapper;

fn invalid(message: &'static str) -> Error {
    Error::new(ErrorKind::InvalidData, message)
}

impl Import<Profile> for Database {
    type Error = Error;

    fn import(&self, bytes: &[u8]) -> Result<Profile> {
        if bytes.len() > MAX_BYTES {
            return Err(invalid("Database library exceeds 4 MiB."));
        }
        let doc: Document = serde_json::from_slice(
            bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes),
        )
        .map_err(|e| {
            Error::new(
                ErrorKind::InvalidData,
                format!(
                    "Invalid database library at line {}, column {}.",
                    e.line(),
                    e.column()
                ),
            )
        })?;
        Mapper.to_model(&doc)
    }
}

impl ImportMapper<Document, Profile> for Mapper {
    type Error = Error;
    fn to_model(&self, doc: &Document) -> Result<Profile> {
        if doc.meta.version > 1 {
            return Err(invalid("Unsupported database library version."));
        }
        if !(1..=256).contains(&doc.libraries.len()) {
            return Err(invalid("Expected 1 to 256 sub-libraries."));
        }
        let timeout_seconds = doc.source.timeout_seconds.unwrap_or(2);
        if timeout_seconds > 300 {
            return Err(invalid("ODBC timeout exceeds 300 seconds."));
        }
        let mut prefixes = BTreeSet::new();
        let mut tables = Vec::new();
        for lib in &doc.libraries {
            if lib.name.contains(['/', ':']) || !prefixes.insert(&lib.name) {
                return Err(invalid("Duplicate or invalid sub-library name."));
            }
            tables.push(map_library(lib, doc.meta.version)?);
        }
        Ok(Profile {
            name: doc.name.clone(),
            description: doc.description.clone(),
            global_keys: doc.globally_unique_keys,
            timeout_seconds,
            tables,
            connection: connection(&doc.source)?,
        })
    }
}

fn connection(source: &Source) -> Result<Connection> {
    if !source.kind.eq_ignore_ascii_case("odbc") {
        return Err(invalid("Expected an ODBC source."));
    }
    let raw = source.connection_string.trim();
    if raw.is_empty() {
        if source.dsn.trim().is_empty()
            || source.dsn.contains(['=', ';'])
            || [&source.dsn, &source.username, &source.password]
                .iter()
                .any(|s| s.contains('\0') || s.len() > 4096)
        {
            return Err(invalid("Invalid ODBC data source or credentials."));
        }
        return Ok(Connection::Dsn {
            name: source.dsn.clone(),
            username: source.username.clone(),
            password: source.password.clone(),
        });
    }
    let fail =
        || invalid("Expected a connection string starting with an installed ODBC driver name.");
    if raw.len() > 16384 || raw.contains('\0') {
        return Err(fail());
    }
    // Never let a profile select another driver or write connection details
    // to a file through a secondary ODBC directive.
    for attribute in raw.split(';').skip(1) {
        if let Some((key, _)) = attribute.split_once('=')
            && ["driver", "dsn", "filedsn", "savefile"]
                .iter()
                .any(|k| key.trim().eq_ignore_ascii_case(k))
        {
            return Err(fail());
        }
    }
    let (key, value) = raw
        .split(';')
        .next()
        .and_then(|v| v.split_once('='))
        .ok_or_else(fail)?;
    let value = value.trim();
    let name = value
        .strip_prefix('{')
        .and_then(|n| n.strip_suffix('}'))
        .unwrap_or(value);
    if !key.trim().eq_ignore_ascii_case("driver")
        || name.trim().is_empty()
        || name.contains(['{', '}', '/', '\\', ':', '='])
    {
        return Err(fail());
    }
    Ok(Connection::Driver {
        name: name.into(),
        connection_string: raw.into(),
    })
}

fn map_library(lib: &Library, version: u32) -> Result<Table> {
    let p = &lib.properties;
    let mut fields = Vec::new();
    let mut targets = BTreeSet::new();
    for f in &lib.fields {
        let name = match (version, f.name.as_str()) {
            (0, "ki_description") => "Description",
            (_, s) => s,
        };
        if name.trim().is_empty() || name.starts_with("TIARA_") || !targets.insert(name) {
            return Err(invalid("Duplicate, reserved or empty field name."));
        }
        fields.push(Binding {
            column: f.column.clone(),
            field: name.into(),
            display: Display {
                placed: f.visible_on_add,
                chooser: f.visible_in_chooser,
                show_name: f.show_name,
                inherit: f.inherit_properties,
            },
        });
    }
    for (name, column) in [
        ("Footprint", &lib.footprints),
        ("Description", &p.description),
        ("ki_keywords", &p.keywords),
        ("ki_fp_filters", &p.footprint_filters),
    ] {
        if column.is_empty() {
            continue;
        }
        if let Some(old) = fields.iter().find(|f| f.field == name) {
            if old.column != *column {
                return Err(invalid("Conflicting database field mappings."));
            }
            continue;
        }
        fields.push(Binding {
            column: column.clone(),
            field: name.into(),
            display: Display {
                placed: false,
                chooser: false,
                show_name: false,
                inherit: true,
            },
        });
    }
    let table = Table {
        prefix: lib.name.clone(),
        table: lib.table.clone(),
        key: lib.key.clone(),
        symbol: lib.symbols.clone(),
        fields,
        exclude_bom: p.exclude_from_bom.clone(),
        exclude_board: p.exclude_from_board.clone(),
        exclude_sim: p.exclude_from_sim.clone(),
    };
    let columns = table.columns();
    if table.key.is_empty()
        || table.symbol.is_empty()
        || table.fields.iter().any(|f| f.column.is_empty())
        || columns.len() > 256
        || table.fields.len() > 256
        || columns
            .into_iter()
            .chain([table.table.as_str()])
            .any(|s| s.trim().is_empty() || s.len() > 256 || s.chars().any(char::is_control))
    {
        return Err(invalid("Invalid database table or column mapping."));
    }
    Ok(table)
}
