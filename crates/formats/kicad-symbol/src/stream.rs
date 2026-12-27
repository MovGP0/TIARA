//! File-backed import. Keep only a name and a byte range per symbol.
//! Read each inheritance chain base-first, releasing each tree immediately.
use super::{EXPANSION_LIMIT, Symbols, apply_definition, base_first, codec, empty_symbol, finish};
use std::collections::BTreeMap;
use std::io::{Error, Read, Result};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use tiara_kicad_sexpr::{MAX_BYTES, invalid, parse, visit_body};
use tiara_parts::Component;

mod paths;
#[cfg(test)]
mod tests;

const MAX_SYMBOLS: usize = 250_000;
const READ_LIMIT: usize = 8 * MAX_BYTES;
type Emit<'a> = dyn FnMut(Component, &str, u32) -> std::result::Result<(), String> + 'a;

struct Record {
    name: Rc<str>,
    base: Option<String>,
    range: Range<usize>,
    file: usize,
    version: u32,
}

#[derive(Default)]
struct Index {
    records: Vec<Record>,
    by_name: BTreeMap<Rc<str>, usize>,
    members: Vec<MemberLayout>,
}

struct MemberLayout {
    body: Range<usize>,
    headers: Vec<Range<usize>>,
    version: u32,
}

impl Index {
    fn append(&mut self, input: impl Read, file: usize) -> Result<()> {
        let start = self.records.len();
        let mut version = None;
        let mut headers = Vec::new();
        let body = visit_body(input, "kicad_symbol_lib", |range, node| {
            match node.at(0) {
                Some("version") if version.is_none() => {
                    headers.push(range);
                    version = Some(
                        node.require(1)?
                            .parse::<u32>()
                            .map_err(|_| invalid("Invalid library version"))?,
                    );
                }
                Some("generator" | "generator_version") => headers.push(range),
                Some("symbol") => {
                    let name: Rc<str> = node.require(1)?.into();
                    if self.records.len() >= MAX_SYMBOLS {
                        return Err(invalid("Too many library symbols"));
                    }
                    if name.is_empty()
                        || self
                            .by_name
                            .insert(name.clone(), self.records.len())
                            .is_some()
                    {
                        return Err(invalid(format!("Missing or duplicate symbol name {name}")));
                    }
                    let base = node
                        .child("extends")
                        .map(|n| n.require(1).map(String::from))
                        .transpose()?;
                    self.records.push(Record {
                        name,
                        base,
                        range,
                        file,
                        version: 0,
                    });
                }
                _ => {}
            }
            Ok(())
        })?;
        // Versions can occur after symbols. A folder may mix file versions.
        let version = version.ok_or_else(|| invalid("Missing version"))?;
        self.members.push(MemberLayout {
            body,
            headers,
            version,
        });
        for record in &mut self.records[start..] {
            record.version = version;
        }
        Ok(())
    }
}

fn resolve(
    index: &Index,
    mut load: impl FnMut(&Record, &mut [u8]) -> Result<()>,
    emit: &mut Emit<'_>,
) -> Result<()> {
    let mut buffer = Vec::new();
    let mut budget = EXPANSION_LIMIT;
    // Aliases also cost I/O and parser work even if they inherit no drawing.
    let mut reads = READ_LIMIT;
    for entry in &index.records {
        let mut component = empty_symbol(&entry.name);
        let chain = base_first(
            entry,
            |r| (&r.name, r.base.as_deref()),
            |base| index.by_name.get(base).map(|&id| &index.records[id]),
        )?;
        for record in chain {
            let len = record.range.len();
            reads = reads
                .checked_sub(len)
                .ok_or_else(|| invalid("Expanded library read limit exceeded"))?;
            buffer.resize(len, 0);
            load(record, &mut buffer)?;
            let raw = parse(&buffer, "symbol")?;
            let def = codec::definition(&raw)?;
            if def.name != record.name.as_ref() || def.extends != record.base.as_deref() {
                return Err(invalid("Symbol library changed while importing"));
            }
            apply_definition(&mut component, &def, &mut budget)?;
        }
        // The last definition in a base-first chain is always the child itself.
        let text = std::str::from_utf8(&buffer).map_err(|_| invalid("Expected UTF-8"))?;
        emit(finish(component, &mut budget)?, text, entry.version).map_err(Error::other)?;
    }
    Ok(())
}

impl Symbols {
    /// Import one symbol library in file order without collecting the entire
    /// syntax tree or all resolved symbols in memory.
    ///
    /// Forward references work because the first pass indexes the top-level definitions.
    ///
    /// # Errors
    /// Returns file, parsing, resource-limit and callback errors. Callers must
    /// discard any already emitted records on failure.
    pub fn visit_file(
        path: &Path,
        emit: &mut dyn FnMut(Component) -> std::result::Result<(), String>,
    ) -> std::result::Result<(), String> {
        Self::visit_definitions(path, &mut |component, _, _| emit(component))
    }

    /// Visit resolved symbols with their verbatim source definition and file version.
    ///
    /// # Errors
    /// Discard partial work on any file, parsing, resource-limit or callback error.
    pub fn visit_definitions(path: &Path, emit: &mut Emit<'_>) -> std::result::Result<(), String> {
        paths::visit(&[path], emit).map_err(|e| e.to_string())
    }

    /// Stream one unpacked library in path order, resolving references across files.
    ///
    /// Only the current file is buffered. The callback receives the resolved
    /// component, its own original source definition and its file's version.
    ///
    /// # Errors
    /// Files must be regular, unchanged throughout import and total at most 64 MiB.
    /// Discard partial work on any file, parsing, resource-limit or callback error.
    pub fn visit_paths(paths: &[PathBuf], emit: &mut Emit<'_>) -> std::result::Result<(), String> {
        paths::visit(paths, emit).map_err(|e| e.to_string())
    }

    /// Stream resolved records with their original file context. A single
    /// file is byte-preserving. Unpacked libraries share a new root, keeping
    /// the member bodies in order, including comments and extension records.
    ///
    /// # Errors
    /// As for [`Self::visit_paths`], discard all partial output on error.
    pub fn visit_library(
        paths: &[impl AsRef<Path>],
        emit: &mut dyn FnMut(tiara_parts::LibrarySymbol) -> std::result::Result<(), String>,
    ) -> std::result::Result<(), String> {
        paths::preserved(paths, emit).map_err(|e| e.to_string())
    }

    /// Visit definitions in folder order, resolving references across files.
    ///
    /// # Errors
    /// Files must total at most 64 MiB. Names must be unique across the folder.
    /// Discard partial work on any parsing, resource-limit or callback error.
    pub fn visit_folder_definitions(
        files: &[Vec<u8>],
        emit: &mut Emit<'_>,
    ) -> std::result::Result<(), String> {
        let mut index = Index::default();
        let mut remaining = MAX_BYTES;
        for (file, bytes) in files.iter().enumerate() {
            remaining = remaining
                .checked_sub(bytes.len())
                .ok_or("Unpacked symbol library exceeds 64 MiB")?;
            index
                .append(bytes.as_slice(), file)
                .map_err(|e| e.to_string())?;
        }
        resolve(
            &index,
            |record, buffer| {
                buffer.copy_from_slice(&files[record.file][record.range.clone()]);
                Ok(())
            },
            emit,
        )
        .map_err(|e| e.to_string())
    }
}
