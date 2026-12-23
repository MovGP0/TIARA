//! `KiCad` symbol and footprint library tables (TIARA-s10v.10).
//!
//! [`SymbolTable::parse`] and [`FootprintTable::parse`] read `sym-lib-table`
//! and `fp-lib-table` text into [`LibraryTable`] records that keep every row
//! as written: disabled and hidden rows, options, descriptions and plugin
//! names the application does not know. [`SourceMapper`] turns the records
//! into [`LibrarySource`] values. URIs keep their `${VARIABLE}` references;
//! nothing here substitutes variables, opens files or resolves paths.
#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::io;

use tiara_format_ports::{Format, Import, ImportMapper};
use tiara_kicad_sexpr::{Node, invalid, parse};
use tiara_parts::LibrarySource;

/// Largest library table accepted, in bytes (4 `MiB`).
pub const MAX_BYTES: usize = 4 * 1024 * 1024;

pub const SYMBOL_FORMAT: Format = Format {
    id: "kicad-sym-lib-table",
    name: "KiCad symbol library table",
    extensions: &[],
};

pub const FOOTPRINT_FORMAT: Format = Format {
    id: "kicad-fp-lib-table",
    name: "KiCad footprint library table",
    extensions: &[],
};

/// Which of the two table files a record came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableKind {
    Symbol,
    Footprint,
}

impl TableKind {
    /// The root token of the table expression.
    #[must_use]
    pub const fn root(self) -> &'static str {
        match self {
            Self::Symbol => "sym_lib_table",
            Self::Footprint => "fp_lib_table",
        }
    }

    /// The conventional file name; the files have no extension.
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Symbol => "sym-lib-table",
            Self::Footprint => "fp-lib-table",
        }
    }

    #[must_use]
    pub const fn format(self) -> Format {
        match self {
            Self::Symbol => SYMBOL_FORMAT,
            Self::Footprint => FOOTPRINT_FORMAT,
        }
    }
}

/// One `(lib ...)` row exactly as the table states it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryRow {
    /// The nickname (`name`) that symbol and footprint identifiers refer to.
    pub name: String,
    /// The plugin (`type`), such as `KiCad`, `Legacy` or any other name.
    pub plugin: String,
    /// The location (`uri`), with variable references left unexpanded.
    pub uri: String,
    pub options: String,
    /// The description (`descr`).
    pub description: String,
    pub disabled: bool,
    pub hidden: bool,
}

/// A whole library table in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryTable {
    pub kind: TableKind,
    pub version: Option<u32>,
    pub rows: Vec<LibraryRow>,
}

/// Import port for `sym-lib-table`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SymbolTable;

/// Import port for `fp-lib-table`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FootprintTable;

/// Maps table records to library sources, one per row, disabled rows included.
#[derive(Debug, Clone, Copy, Default)]
pub struct SourceMapper;

impl SymbolTable {
    /// Decodes a symbol library table into records without mapping them.
    ///
    /// # Errors
    /// Reports input over [`MAX_BYTES`], malformed expressions, another root,
    /// invalid rows and repeated nicknames.
    pub fn parse(bytes: &[u8]) -> io::Result<LibraryTable> {
        parse_table(bytes, TableKind::Symbol)
    }
}

impl FootprintTable {
    /// Decodes a footprint library table into records without mapping them.
    ///
    /// # Errors
    /// Reports input over [`MAX_BYTES`], malformed expressions, another root,
    /// invalid rows and repeated nicknames.
    pub fn parse(bytes: &[u8]) -> io::Result<LibraryTable> {
        parse_table(bytes, TableKind::Footprint)
    }
}

impl Import<Vec<LibrarySource>> for SymbolTable {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Vec<LibrarySource>> {
        SourceMapper.to_model(&Self::parse(bytes)?)
    }
}

impl Import<Vec<LibrarySource>> for FootprintTable {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Vec<LibrarySource>> {
        SourceMapper.to_model(&Self::parse(bytes)?)
    }
}

impl ImportMapper<LibraryTable, Vec<LibrarySource>> for SourceMapper {
    type Error = io::Error;

    fn to_model(&self, table: &LibraryTable) -> io::Result<Vec<LibrarySource>> {
        for (index, row) in table.rows.iter().enumerate() {
            validate_row(row, index)?;
        }
        check_unique(&table.rows)?;
        Ok(table
            .rows
            .iter()
            .map(|row| LibrarySource {
                nickname: row.name.clone(),
                uri: row.uri.clone(),
                plugin: row.plugin.clone(),
                description: row.description.clone(),
                options: row.options.clone(),
                enabled: !row.disabled,
                hidden: row.hidden,
            })
            .collect())
    }
}

fn parse_table(bytes: &[u8], kind: TableKind) -> io::Result<LibraryTable> {
    if bytes.len() > MAX_BYTES {
        return Err(invalid(format!(
            "{} is {} bytes; the limit is {MAX_BYTES} bytes",
            kind.file_name(),
            bytes.len()
        )));
    }
    let root = parse(bytes, kind.root())?;
    let mut version = None;
    let mut rows = Vec::new();
    for item in root.items().iter().skip(1) {
        match item {
            Node::Atom(atom) => {
                return Err(invalid(format!(
                    "Unexpected token {atom:?} in {}",
                    kind.root()
                )));
            }
            Node::List(_) => match item.at(0) {
                Some("version") => {
                    if version.is_some() {
                        return Err(invalid("Library table repeats its version"));
                    }
                    version = Some(read_version(item)?);
                }
                Some("lib") => rows.push(read_row(item, rows.len())?),
                _ => {}
            },
        }
    }
    check_unique(&rows)?;
    Ok(LibraryTable {
        kind,
        version,
        rows,
    })
}

fn read_version(node: &Node) -> io::Result<u32> {
    match node.items() {
        [_, Node::Atom(text)] => text
            .parse()
            .map_err(|_| invalid(format!("Invalid library table version {text:?}"))),
        _ => Err(invalid("Invalid library table version")),
    }
}

fn field<'a>(lib: &'a Node, key: &'a str, index: usize) -> io::Result<Option<&'a str>> {
    let mut found = lib.children(key);
    let Some(first) = found.next() else {
        return Ok(None);
    };
    if found.next().is_some() {
        return Err(invalid(format!("Library row {index} repeats {key}")));
    }
    match first.items() {
        [_, Node::Atom(value)] => Ok(Some(value.as_str())),
        _ => Err(invalid(format!(
            "Library row {index} has an invalid {key} field"
        ))),
    }
}

fn required<'a>(lib: &'a Node, key: &'static str, index: usize) -> io::Result<&'a str> {
    field(lib, key, index)?.ok_or_else(|| invalid(format!("Library row {index} has no {key}")))
}

fn optional<'a>(lib: &'a Node, key: &'static str, index: usize) -> io::Result<&'a str> {
    Ok(field(lib, key, index)?.unwrap_or(""))
}

fn flag(lib: &Node, key: &str, index: usize) -> io::Result<bool> {
    lib.flag(key, false)
        .map_err(|error| invalid(format!("Library row {index}: {error}")))
}

fn read_row(lib: &Node, index: usize) -> io::Result<LibraryRow> {
    let row = LibraryRow {
        name: required(lib, "name", index)?.to_owned(),
        plugin: required(lib, "type", index)?.to_owned(),
        uri: required(lib, "uri", index)?.to_owned(),
        options: optional(lib, "options", index)?.to_owned(),
        description: optional(lib, "descr", index)?.to_owned(),
        disabled: flag(lib, "disabled", index)?,
        hidden: flag(lib, "hidden", index)?,
    };
    validate_row(&row, index)?;
    Ok(row)
}

fn validate_row(row: &LibraryRow, index: usize) -> io::Result<()> {
    let problem = if row.name.trim().is_empty() {
        Some("an empty name")
    } else if row.name.contains(':') {
        Some("a name containing ':'")
    } else if row.plugin.trim().is_empty() {
        Some("an empty type")
    } else if row.uri.trim().is_empty() {
        Some("an empty uri")
    } else {
        None
    };
    problem.map_or(Ok(()), |problem| {
        Err(invalid(format!(
            "Library row {index} {:?} has {problem}",
            row.name
        )))
    })
}

fn check_unique(rows: &[LibraryRow]) -> io::Result<()> {
    let mut seen: HashMap<&str, usize> = HashMap::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        if let Some(first) = seen.insert(row.name.as_str(), index) {
            return Err(invalid(format!(
                "Library row {index} repeats nickname {:?} from row {first}",
                row.name
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYMBOLS: &str = r#"; global symbol libraries
(sym_lib_table
  (version 7)
  (lib (name "Device")(type "KiCad")(uri "${KICAD8_SYMBOL_DIR}/Device.kicad_sym")(options "")(descr "Generic symbols"))
  (lib (name "Old")(type "Legacy")(uri "${KIPRJMOD}/old.lib")(options "")(descr "Kept \"as is\"")(disabled))
  (lib (name "Quiet")(type "MyVendorPlugin")(uri "C:/libs/quiet")(options "cache=1")(descr "")(hidden))
)"#;

    fn symbols(rows: &str) -> String {
        format!("(sym_lib_table (version 7) {rows})")
    }

    fn rejected(text: &str) -> io::Result<String> {
        match SymbolTable.import(text.as_bytes()) {
            Ok(_) => Err(io::Error::other(format!("accepted {text}"))),
            Err(error) => {
                assert_eq!(error.kind(), io::ErrorKind::InvalidData);
                Ok(error.to_string())
            }
        }
    }

    #[test]
    fn symbol_rows_keep_variables_flags_and_plugins() -> io::Result<()> {
        let table = SymbolTable::parse(SYMBOLS.as_bytes())?;
        assert_eq!(table.kind, TableKind::Symbol);
        assert_eq!(table.version, Some(7));
        assert_eq!(table.rows.len(), 3);

        let sources = SymbolTable.import(SYMBOLS.as_bytes())?;
        let [device, old, quiet] = sources.as_slice() else {
            return Err(io::Error::other("expected three sources"));
        };
        assert_eq!(device.nickname, "Device");
        assert_eq!(device.plugin, "KiCad");
        assert_eq!(device.uri, "${KICAD8_SYMBOL_DIR}/Device.kicad_sym");
        assert_eq!(device.description, "Generic symbols");
        assert_eq!(device.options, "");
        assert!(device.enabled);
        assert!(!device.hidden);

        assert_eq!(old.nickname, "Old");
        assert_eq!(old.plugin, "Legacy");
        assert_eq!(old.uri, "${KIPRJMOD}/old.lib");
        assert_eq!(old.description, "Kept \"as is\"");
        assert!(!old.enabled);
        assert!(!old.hidden);

        assert_eq!(quiet.plugin, "MyVendorPlugin");
        assert_eq!(quiet.options, "cache=1");
        assert!(quiet.enabled);
        assert!(quiet.hidden);
        Ok(())
    }

    #[test]
    fn footprint_table_defaults_optional_fields_and_checks_root() -> io::Result<()> {
        let text = r#"(fp_lib_table
  (lib (name "Resistor_SMD")(type "KiCad")(uri "${KICAD8_FOOTPRINT_DIR}/Resistor_SMD.pretty"))
)"#;
        let table = FootprintTable::parse(text.as_bytes())?;
        assert_eq!(table.kind, TableKind::Footprint);
        assert_eq!(table.version, None);
        let sources = FootprintTable.import(text.as_bytes())?;
        let [resistor] = sources.as_slice() else {
            return Err(io::Error::other("expected one source"));
        };
        assert_eq!(resistor.nickname, "Resistor_SMD");
        assert_eq!(resistor.uri, "${KICAD8_FOOTPRINT_DIR}/Resistor_SMD.pretty");
        assert_eq!(resistor.options, "");
        assert_eq!(resistor.description, "");
        assert!(resistor.enabled);

        assert!(FootprintTable.import(SYMBOLS.as_bytes()).is_err());
        assert!(SymbolTable.import(text.as_bytes()).is_err());
        assert_eq!(TableKind::Footprint.file_name(), "fp-lib-table");
        assert_eq!(TableKind::Symbol.format().id, SYMBOL_FORMAT.id);
        Ok(())
    }

    #[test]
    fn flag_spellings() -> io::Result<()> {
        let text = symbols(
            r#"(lib (name "a")(type "KiCad")(uri "a") disabled)
               (lib (name "b")(type "KiCad")(uri "b")(disabled yes)(hidden yes))
               (lib (name "c")(type "KiCad")(uri "c")(disabled no)(hidden no))
               (lib (name "d")(type "KiCad")(uri "d") hidden)"#,
        );
        let flags: Vec<(bool, bool)> = SymbolTable
            .import(text.as_bytes())?
            .iter()
            .map(|s| (s.enabled, s.hidden))
            .collect();
        assert_eq!(
            flags,
            [(false, false), (false, true), (true, false), (true, true)]
        );
        for bad in ["(disabled maybe)", "(hidden 1)", "(disabled yes no)"] {
            let message = rejected(&symbols(&format!(
                r#"(lib (name "a")(type "KiCad")(uri "a"){bad})"#
            )))?;
            assert!(message.contains("Library row 0"), "{message}");
        }
        Ok(())
    }

    #[test]
    fn duplicate_nicknames_are_rejected_even_when_disabled() -> io::Result<()> {
        let message = rejected(&symbols(
            r#"(lib (name "Device")(type "KiCad")(uri "a"))
               (lib (name "Other")(type "KiCad")(uri "b"))
               (lib (name "Device")(type "Legacy")(uri "c")(disabled))"#,
        ))?;
        assert!(message.contains("row 2 repeats nickname"), "{message}");
        assert!(message.contains("from row 0"), "{message}");

        let distinct = symbols(
            r#"(lib (name "device")(type "KiCad")(uri "a"))
               (lib (name "Device")(type "KiCad")(uri "b"))"#,
        );
        assert_eq!(SymbolTable.import(distinct.as_bytes())?.len(), 2);
        Ok(())
    }

    #[test]
    fn malformed_rows_and_tables_are_rejected() -> io::Result<()> {
        let rows = [
            r#"(lib (type "KiCad")(uri "a"))"#,
            r#"(lib (name "a")(uri "a"))"#,
            r#"(lib (name "a")(type "KiCad"))"#,
            r#"(lib (name "")(type "KiCad")(uri "a"))"#,
            r#"(lib (name "  ")(type "KiCad")(uri "a"))"#,
            r#"(lib (name "a:b")(type "KiCad")(uri "a"))"#,
            r#"(lib (name "a")(type "")(uri "a"))"#,
            r#"(lib (name "a")(type "KiCad")(uri ""))"#,
            r#"(lib (name "a")(name "b")(type "KiCad")(uri "a"))"#,
            r#"(lib (name (a))(type "KiCad")(uri "a"))"#,
            r#"(lib (name "a" "b")(type "KiCad")(uri "a"))"#,
            r#"(lib (name)(type "KiCad")(uri "a"))"#,
            r#"(lib (name "a")(type "KiCad")(uri "a")(descr "x")(descr "y"))"#,
            r#"stray (lib (name "a")(type "KiCad")(uri "a"))"#,
        ];
        for row in rows {
            rejected(&symbols(row))?;
        }
        for table in [
            "(sym_lib_table (version seven))",
            "(sym_lib_table (version -1))",
            "(sym_lib_table (version (7)))",
            "(sym_lib_table (version))",
            "(sym_lib_table (version 7) (version 7))",
            "(sym_lib_table",
            "(sym_lib_table) (sym_lib_table)",
            "",
        ] {
            rejected(table)?;
        }
        let oversized = vec![b' '; MAX_BYTES + 1];
        assert!(SymbolTable.import(&oversized).is_err());
        Ok(())
    }

    #[test]
    fn empty_tables_and_unknown_members() -> io::Result<()> {
        assert!(SymbolTable.import(b"(sym_lib_table)")?.is_empty());
        assert!(
            FootprintTable
                .import(b"\xef\xbb\xbf(fp_lib_table (version 7))")?
                .is_empty()
        );
        let text = symbols(
            r#"(future_setting yes)
               (lib (name "a")(type "Table")(uri "${KIPRJMOD}/nested-table")(extra 1 2) marker)"#,
        );
        let sources = SymbolTable.import(text.as_bytes())?;
        let [nested] = sources.as_slice() else {
            return Err(io::Error::other("expected one source"));
        };
        assert_eq!(nested.plugin, "Table");
        assert_eq!(nested.uri, "${KIPRJMOD}/nested-table");
        assert!(nested.enabled);
        Ok(())
    }

    #[test]
    fn mapper_checks_records_built_elsewhere() -> io::Result<()> {
        let row = |name: &str, uri: &str| LibraryRow {
            name: name.into(),
            plugin: "KiCad".into(),
            uri: uri.into(),
            ..LibraryRow::default()
        };
        let table = |rows| LibraryTable {
            kind: TableKind::Footprint,
            version: Some(7),
            rows,
        };
        assert!(
            SourceMapper
                .to_model(&table(vec![row("a", "x"), row("a", "y")]))
                .is_err()
        );
        assert!(SourceMapper.to_model(&table(vec![row("a", "")])).is_err());
        assert!(SourceMapper.to_model(&table(vec![row("", "x")])).is_err());
        let sources = SourceMapper.to_model(&table(vec![row("a", "x"), row("b", "y")]))?;
        assert_eq!(sources.len(), 2);
        Ok(())
    }
}
