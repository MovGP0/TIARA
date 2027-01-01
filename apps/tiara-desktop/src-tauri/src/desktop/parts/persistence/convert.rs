//! Run the same streaming conversion for the preview and the final file.
use super::super::native::{kicad, write_ddb};
use super::{Collection, ConversionPreview, Result, SymbolStore, error};
use crate::desktop::parts::LibraryFormat;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Write;
use tiara_circuit::obss::{END_TAG, MAGIC};
use tiara_format_altium_schematic::{library, library_export};
use tiara_parts::Component;

impl SymbolStore {
    pub(in super::super) fn preview(
        &self,
        library: &str,
        revision: usize,
        format: LibraryFormat,
    ) -> Result<ConversionPreview> {
        let _guard = self.writer.lock().map_err(error)?;
        let group = self.current(library, revision)?;
        if format == LibraryFormat::SchLib {
            self.schlib(&group, &mut tempfile::tempfile().map_err(error)?)
        } else {
            self.stream_conversion(&group, format, std::io::sink())
        }
    }

    pub(super) fn convert(
        &self,
        group: &Collection,
        format: LibraryFormat,
        out: &mut File,
    ) -> Result<ConversionPreview> {
        if format == LibraryFormat::SchLib {
            self.schlib(group, out)
        } else {
            self.stream_conversion(group, format, out)
        }
    }

    fn schlib(&self, group: &Collection, out: &mut File) -> Result<ConversionPreview> {
        if group.format()? != LibraryFormat::KiCad {
            return Err("Only KiCad sources can be converted to SchLib.".into());
        }
        let mut warnings=BTreeSet::from(["KiCad inheritance is flattened. Linked model files and PCB libraries are not embedded.".into()]);
        let mut writer = library_export::Writer::new(out)?;
        let mut pending = BTreeMap::new();
        for slot in group.first_slot..group.end() {
            let part = converting(self.stored(slot)?, &mut warnings)?;
            writer.add(&part, &mut warnings)?;
            pending.insert(part.name, slot);
        }
        let file = writer.finish()?;
        library::visit_reader(file, &mut |restored| {
            let slot = pending
                .remove(&restored.name)
                .ok_or("Unexpected additional Altium symbol.")?;
            let original = self.stored(slot)?.component;
            if original.name != restored.name
                || contacts(&original) != contacts(&restored)
                || original.bonds != restored.bonds
                || original.package_bonds != restored.package_bonds
                || original.power != restored.power
            {
                return Err(format!(
                    "SchLib changed the terminals of {}.",
                    original.name
                ));
            }
            report_altium(&restored, &mut warnings);
            Ok(())
        })?;
        if !pending.is_empty() {
            return Err("The SchLib copy is missing symbols.".into());
        }
        Ok(ConversionPreview {
            count: group.entries,
            warnings,
        })
    }

    fn stream_conversion(
        &self,
        group: &Collection,
        format: LibraryFormat,
        mut out: impl Write,
    ) -> Result<ConversionPreview> {
        let mut warnings = BTreeSet::new();
        let mut buf = Vec::new();
        match (group.format()?, format) {
            (LibraryFormat::KiCad, LibraryFormat::Ddb) => {
                warnings.insert("KiCad inheritance is flattened. DDB cannot carry the complete KiCad source and library metadata.".into());
                buf.extend(MAGIC);
                buf.extend(0_u32.to_le_bytes());
            }
            (
                LibraryFormat::Ddb
                | LibraryFormat::Tld
                | LibraryFormat::SchLib
                | LibraryFormat::IntLib,
                LibraryFormat::KiCad,
            ) => {
                warnings.insert("Only resolved symbols are converted. Native record data and library settings are omitted.".into());
                buf.extend(b"(kicad_symbol_lib (version 20241209) (generator \"TIARA\")\n");
            }
            _ => return Err("Unsupported library conversion.".into()),
        }
        let mut remaining = 64_usize * 1024 * 1024;
        for slot in group.first_slot..group.end() {
            let part = converting(self.stored(slot)?, &mut warnings)?;
            if format == LibraryFormat::Ddb {
                write_ddb::encode(&part, &mut warnings)?
                    .append_to(&mut buf)
                    .map_err(error)?;
            } else {
                let text = if matches!(
                    group.format()?,
                    LibraryFormat::SchLib | LibraryFormat::IntLib
                ) {
                    report_altium(&part, &mut warnings);
                    kicad::from_altium(part, &mut warnings)?
                } else {
                    kicad::encode(&part, &mut warnings)?
                };
                buf.extend_from_slice(text.as_bytes());
                buf.push(b'\n');
            }
            if slot + 1 == group.end() {
                if format == LibraryFormat::Ddb {
                    buf.extend(END_TAG.to_le_bytes());
                    buf.extend([0; 6]);
                } else {
                    buf.extend(b")\n");
                }
            }
            remaining = remaining
                .checked_sub(buf.len())
                .ok_or("Converted library exceeds 64 MiB.")?;
            out.write_all(&buf).map_err(error)?;
            buf.clear();
        }
        Ok(ConversionPreview {
            count: group.entries,
            warnings,
        })
    }
}

fn converting(
    row: tiara_parts::LibrarySymbol,
    warnings: &mut BTreeSet<String>,
) -> Result<Component> {
    if let tiara_parts::SymbolSource::KiCad { definition, .. } = row.source
        && definition.contains("embedded_files")
        && tiara_kicad_sexpr::parse(definition.as_bytes(), "symbol")
            .map_err(error)?
            .children("embedded_files")
            .any(|node| node.child("file").is_some())
    {
        warnings.insert("Embedded KiCad files will be omitted. Save attachments separately or keep a .kicad_sym copy.".into());
    }
    Ok(row.component)
}

fn report_altium(part: &Component, warnings: &mut BTreeSet<String>) {
    let message = part.field("Altium.Warning");
    if !message.is_empty() {
        warnings.insert(message.to_owned());
    }
    warnings
        .insert("Altium model links, footprints and embedded model data are not converted.".into());
}

type Contact<'a> = (&'a str, &'a str, [i32; 2], u16, bool);

fn contacts(part: &Component) -> Vec<Contact<'_>> {
    let mut keys = part
        .pins
        .iter()
        .map(|p| {
            (
                p.number.as_str(),
                p.name.as_str(),
                p.position_nm,
                p.unit.max(1),
                p.hidden,
            )
        })
        .collect::<Vec<_>>();
    keys.sort_unstable();
    keys
}
