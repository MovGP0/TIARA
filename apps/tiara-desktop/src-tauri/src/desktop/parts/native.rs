//! Native libraries keep their original bytes for export. The same paged
//! index and on-demand component model serve both native and `KiCad` sources.
use super::{Asset, Component, persistence::SymbolStore};
use crate::desktop::library_files::read;
use crate::desktop::parts::LibraryFormat;
use std::path::Path;
use tiara_format_altium_schematic::{integrated, library};

mod ddb;
pub(super) mod kicad;
#[cfg(test)]
pub(super) mod tests;
mod tld;
pub(super) mod write_ddb;

pub(super) fn import(
    db: &SymbolStore,
    path: &Path,
    format: LibraryFormat,
    validate: &mut dyn FnMut(&str, &Component) -> Result<(), String>,
) -> Result<usize, String> {
    let source = read(
        path,
        (if format == LibraryFormat::Tld { 16 } else { 64 }) * 1024 * 1024,
    )?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Missing library filename.")?;
    let root = path.parent().ok_or("Missing library parent.")?;
    let symbols = db
        .libraries()?
        .into_iter()
        .filter(|g| g.format == LibraryFormat::Ddb)
        .collect::<Vec<_>>();
    let mut resolve = |library: &str, symbol: &str| {
        let mut candidates = symbols.iter().filter(|g| {
            g.name.eq_ignore_ascii_case(library)
                || Path::new(&g.name)
                    .file_stem()
                    .is_some_and(|s| s.eq_ignore_ascii_case(library))
        });
        let Some(group) = candidates.next() else {
            return Ok(None);
        };
        if candidates.next().is_some() {
            return Err(format!("More than one DDB library matches {library}."));
        }
        let Some(id) = db.lookup(&group.name, symbol)? else {
            return Ok(None);
        };
        let Asset::Symbol(component) = db.item(id)?.asset else {
            return Err("Missing device symbol.".into());
        };
        Ok(Some(component))
    };
    db.import_records(name, path, root, format, &source, |emit| {
        let mut send = |part: Component| {
            validate(name, &part)?;
            emit(part, "", 0)
        };
        match format {
            LibraryFormat::Ddb => ddb::visit(&source, &mut send),
            LibraryFormat::Tld => tld::visit(&source, &mut resolve, &mut send),
            LibraryFormat::SchLib => library::visit(&source, &mut send),
            LibraryFormat::IntLib => {
                integrated::visit(&source, |member| library::visit(member, &mut send))
            }
            LibraryFormat::KiCad => Err("Unknown native library format.".into()),
        }
    })
}
