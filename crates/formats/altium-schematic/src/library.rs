//! Altium `SchLib` v5. Keep the directory and only one symbol's streams live.
//!
//! Reject unrepresentable connectivity before emitting the symbol. Artwork
//! and metadata limitations travel with it as an `Altium.Warning` field.
use crate::{MAX_BYTES, MAX_RECORDS};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Seek, SeekFrom};
use tiara_parts::{Component, Field, drawing::Artwork};

mod graphics;
mod pins;
#[cfg(test)]
mod tests;

const HEADER: &str = "Protel for Windows - Schematic Library Editor Binary File Version 5.0";
const UNIT_NM: i32 = 254_000;
const MAX_COMPONENTS: usize = 50_000;
const MAX_SYMBOL_BYTES: usize = 8 * 1024 * 1024;
type Warnings = BTreeSet<&'static str>;

struct Library<F> {
    file: cfb::CompoundFile<F>,
    remaining: usize,
    records: usize,
}

impl<F: Read + Seek> Library<F> {
    fn read(&mut self, path: &str, limit: usize) -> Result<Vec<u8>, String> {
        let stream = self
            .file
            .open_stream(path)
            .map_err(|why| format!("{path}: {why}"))?;
        let limit = self.remaining.min(limit);
        if stream.len() > limit as u64 {
            return Err(format!("SchLib stream limit exceeded at {path}."));
        }
        let mut bytes = Vec::new();
        stream
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|why| why.to_string())?;
        if bytes.len() > limit {
            return Err(format!("Oversized SchLib stream {path}."));
        }
        self.remaining -= bytes.len();
        Ok(bytes)
    }

    fn header(&mut self, path: &str) -> Result<Properties, String> {
        let bytes = self.read(path, 0xff_ffff + 4)?;
        let mut input = bytes.as_slice();
        let properties = Properties::next(&mut input, MAX_COMPONENTS * 5)?;
        if !input.is_empty() {
            return Err(format!("Trailing SchLib data in {path}."));
        }
        Ok(properties)
    }

    fn sections(&mut self) -> Result<BTreeMap<String, String>, String> {
        let mut sections = BTreeMap::new();
        if self.file.exists("SectionKeys") {
            let keys = self.header("SectionKeys")?;
            for i in 0..keys.count("KEYCOUNT", MAX_COMPONENTS)? {
                let name = keys.required(&format!("LIBREF{i}"))?;
                let key = keys.required(&format!("SECTIONKEY{i}"))?;
                if sections.insert(name.into(), key.into()).is_some() {
                    return Err(format!("Duplicate SectionKeys entry for {name}."));
                }
            }
        }
        Ok(sections)
    }
}

/// Visit one schematic symbol at a time in the library's index order.
///
/// # Errors
/// Returns the first malformed record, unsupported connection or consumer
/// error. Only publish the staged entries after the entire visit succeeds.
pub fn visit(
    bytes: &[u8],
    emit: &mut dyn FnMut(Component) -> Result<(), String>,
) -> Result<(), String> {
    visit_reader(Cursor::new(bytes), emit)
}

/// Visit a seekable library directly, without copying its entire container.
///
/// # Errors
/// As for [`visit`], including seek and read errors from the source.
pub fn visit_reader<F: Read + Seek>(
    mut source: F,
    emit: &mut dyn FnMut(Component) -> Result<(), String>,
) -> Result<(), String> {
    if source
        .seek(SeekFrom::End(0))
        .map_err(|why| why.to_string())?
        > MAX_BYTES as u64
    {
        return Err("SchLib exceeds 64 MiB.".into());
    }
    source.rewind().map_err(|why| why.to_string())?;
    let mut library = Library {
        file: cfb::CompoundFile::open(source).map_err(|why| why.to_string())?,
        remaining: MAX_BYTES,
        records: MAX_RECORDS,
    };
    let header = library.header("FileHeader")?;
    if header.get("HEADER") != HEADER {
        return Err("Expected an Altium SchLib v5 FileHeader.".into());
    }
    let count = header.count("COMPCOUNT", MAX_COMPONENTS)?;
    if count == 0 {
        return Err("Empty SchLib component list.".into());
    }
    let sections = library.sections()?;
    let mut seen = BTreeSet::new();
    for index in 0..count {
        let name = header.required(&format!("LIBREF{index}"))?;
        if name.len() > 1024
            || name.chars().any(char::is_control)
            || !seen.insert(name.to_uppercase())
        {
            return Err(format!("Duplicate or invalid SchLib component {name}."));
        }
        let key = sections
            .get(name)
            .map_or(name, String::as_str)
            .replace(['/', '\\', ':', '!', '*'], "_");
        if matches!(key.as_str(), "." | "..")
            || key.encode_utf16().count() > 31
            || key.chars().any(char::is_control)
        {
            return Err(format!("Invalid or missing SchLib storage key for {name}."));
        }
        let part = library
            .symbol(&key, name, &header, index)
            .map_err(|why| format!("{name}: {why}"))?;
        emit(part)?;
    }
    Ok(())
}

fn frame<'a>(input: &mut &'a [u8]) -> Result<(u8, &'a [u8]), String> {
    let ([a, b, c, kind], data) = input
        .split_first_chunk::<4>()
        .ok_or("Missing SchLib record length.")?;
    let size = u32::from_le_bytes([*a, *b, *c, 0]) as usize;
    let (body, rest) = data
        .split_at_checked(size)
        .ok_or("Truncated SchLib record.")?;
    *input = rest;
    Ok((*kind, body))
}

struct Properties(BTreeMap<String, String>);
impl Properties {
    fn next(bytes: &mut &[u8], limit: usize) -> Result<Self, String> {
        let (kind, data) = frame(bytes)?;
        if kind != 0 {
            return Err("Expected a text SchLib record.".into());
        }
        let data = data
            .strip_suffix(&[0])
            .ok_or("Unterminated SchLib record.")?;
        if !data.starts_with(b"|") || data.contains(&0) {
            return Err("Invalid SchLib text record.".into());
        }
        let mut map = BTreeMap::new();
        for (index, pair) in data
            .split(|&c| c == b'|')
            .filter(|s| !s.is_empty())
            .enumerate()
        {
            let n = pair
                .iter()
                .position(|&b| b == b'=')
                .ok_or("Malformed SchLib property.")?;
            if index >= limit || n == 0 || n > 128 || !pair[..n].is_ascii() || pair.len() > 65_536 {
                return Err("Oversized or invalid SchLib property.".into());
            }
            let key = std::str::from_utf8(&pair[..n])
                .map_err(|why| why.to_string())?
                .to_ascii_uppercase();
            let raw = &pair[n + 1..];
            let value = if key.starts_with("%UTF8%") {
                std::str::from_utf8(raw)
                    .map_err(|why| why.to_string())?
                    .to_owned()
            } else {
                encoding_rs::WINDOWS_1252
                    .decode_without_bom_handling(raw)
                    .0
                    .into_owned()
            };
            if map.insert(key, value).is_some() {
                return Err("Duplicate SchLib property.".into());
            }
        }
        Ok(Self(map))
    }

    fn get(&self, key: &str) -> &str {
        self.0
            .get(&format!("%UTF8%{key}"))
            .or_else(|| self.0.get(key))
            .map_or("", String::as_str)
    }

    fn required(&self, key: &str) -> Result<&str, String> {
        let value = self.get(key);
        if value.trim().is_empty() {
            return Err(format!("Missing SchLib property {key}."));
        }
        Ok(value)
    }

    fn count(&self, key: &str, max: usize) -> Result<usize, String> {
        self.required(key)?
            .parse::<usize>()
            .ok()
            .filter(|v| *v <= max)
            .ok_or_else(|| format!("Invalid SchLib {key}."))
    }

    fn number(&self, key: &str) -> Result<i32, String> {
        match self.get(key) {
            "" => Ok(0),
            s => s
                .parse()
                .map_err(|_| format!("Invalid SchLib integer {key}.")),
        }
    }

    fn flag(&self, key: &str) -> bool {
        matches!(self.get(key), "T" | "1" | "True" | "TRUE")
    }
}

fn unit(owner: i32, units: u16) -> Result<u16, String> {
    match owner {
        -1 | 0 => Ok(0),
        id if (1..=i32::from(units)).contains(&id) => {
            u16::try_from(id).map_err(|why| why.to_string())
        }
        _ => Err(format!("Invalid SchLib owner part {owner}.")),
    }
}

// One DXP unit is 10 mils. Signed _Frac terms are 1/100000 of that.
fn distance(whole: i32, fraction: i32) -> Result<i32, String> {
    if fraction.unsigned_abs() >= 100_000 {
        return Err("Invalid SchLib fractional coordinate.".into());
    }
    let scaled = i64::from(fraction) * i64::from(UNIT_NM);
    let nm = i64::from(whole) * i64::from(UNIT_NM) + (scaled + scaled.signum() * 50_000) / 100_000;
    i32::try_from(nm).map_err(|_| "SchLib coordinate out of range.".into())
}

struct Symbol {
    part: Component,
    units: u16,
    warnings: Warnings,
    vertices_left: usize,
    fields: BTreeMap<String, String>,
}

impl Symbol {
    fn new(
        info: &Properties,
        name: &str,
        header: &Properties,
        index: usize,
    ) -> Result<Self, String> {
        if info.number("RECORD")? != 1 || info.required("LIBREFERENCE")? != name {
            return Err("SchLib component does not match the library index.".into());
        }
        if !(0..=1).contains(&info.number("DISPLAYMODECOUNT")?)
            || info.number("ORIENTATION")? != 0
            || info.number("LOCATION.X")? != 0
            || info.number("LOCATION.Y")? != 0
            || info.number("LOCATION.X_FRAC")? != 0
            || info.number("LOCATION.Y_FRAC")? != 0
            || info.flag("ISMIRRORED")
        {
            return Err("Unsupported SchLib alternate display mode or component transform.".into());
        }
        let declared = info.number("PARTCOUNT")?;
        let indexed = header.number(&format!("PARTCOUNT{index}"))?;
        if declared != 0 && indexed != 0 && declared != indexed {
            return Err("Conflicting SchLib unit counts.".into());
        }
        if !(0..=513).contains(&declared) || !(0..=513).contains(&indexed) {
            return Err("Invalid SchLib unit count.".into());
        }
        let count = declared.max(indexed);
        let units = u16::try_from(count.saturating_sub(1).max(1)).map_err(|why| why.to_string())?;
        let mut fields = BTreeMap::new();
        let description = match info.get("COMPONENTDESCRIPTION") {
            "" => header.get(&format!("COMPDESCR{index}")),
            s => s,
        };
        if !description.is_empty() {
            fields.insert("Description".into(), description.into());
        }
        Ok(Self {
            part: Component {
                name: name.into(),
                power: None,
                bonds: vec![],
                package_bonds: vec![],
                fields: vec![],
                pins: vec![],
                artwork: Artwork {
                    show_names: false,
                    show_numbers: false,
                    ..Artwork::default()
                },
                body_styles: vec!["Standard".into()],
                simulation: None,
                include_in_bom: true,
                on_board: true,
                exclude_from_sim: false,
            },
            units,
            warnings: Warnings::new(),
            vertices_left: 131_072,
            fields,
        })
    }

    fn text(&mut self, props: &Properties) -> Result<(), String> {
        let id = props.number("RECORD")?;
        match id {
            4..=8 | 10..=14 => self.graphic(id, props)?,
            3 | 9 | 28 | 30 => {
                self.warnings
                    .insert("Unsupported Altium artwork was omitted.");
            }
            34 | 41 => {
                let name = match (id, props.get("NAME")) {
                    (34, _) => "Reference",
                    (_, s) if s.eq_ignore_ascii_case("Comment") => "Value",
                    (_, "" | "Altium.Warning") => {
                        self.warnings
                            .insert("Unnamed or reserved Altium parameter was omitted.");
                        return Ok(());
                    }
                    (_, s) => s,
                };
                let value = props.get("TEXT");
                let value = if id == 34 {
                    value.trim_end_matches('?')
                } else {
                    value
                };
                if self.fields.len() >= 1024 {
                    return Err("Too many SchLib fields.".into());
                }
                if let Some(old) = self.fields.insert(name.into(), value.into())
                    && old != value
                {
                    self.warnings
                        .insert("Repeated Altium parameters were combined.");
                }
            }
            44 => (),
            45 | 46 | 48 => {
                self.warnings
                    .insert("Altium implementation and model links were omitted.");
            }
            47 => return Err("Custom Altium pin-to-pad mapping cannot be preserved.".into()),
            _ => {
                return Err(format!(
                    "Unsupported SchLib record {id}, cannot verify its connectivity."
                ));
            }
        }
        Ok(())
    }

    fn finish(mut self) -> Result<Component, String> {
        self.validate_pins()?;
        if !self.warnings.is_empty() {
            self.fields.insert(
                "Altium.Warning".into(),
                self.warnings.into_iter().collect::<Vec<_>>().join(" "),
            );
        }
        self.fields
            .entry("Value".into())
            .or_insert_with(|| self.part.name.clone());
        self.part.fields = self
            .fields
            .into_iter()
            .map(|(name, value)| Field { name, value })
            .collect();
        Ok(self.part)
    }
}

impl<F: Read + Seek> Library<F> {
    fn symbol(
        &mut self,
        key: &str,
        name: &str,
        header: &Properties,
        index: usize,
    ) -> Result<Component, String> {
        let data = self.read(&format!("{key}/Data"), MAX_SYMBOL_BYTES)?;
        let mut input = data.as_slice();
        self.records = self
            .records
            .checked_sub(1)
            .ok_or("Too many SchLib records.")?;
        let info = Properties::next(&mut input, 4096)?;
        let mut symbol = Symbol::new(&info, name, header, index)?;
        let mut extra = self.pin_extras(key, &mut symbol.warnings)?;
        while !input.is_empty() {
            self.records = self
                .records
                .checked_sub(1)
                .ok_or("Too many SchLib records.")?;
            if input.get(3) == Some(&1) {
                let (_, bytes) = frame(&mut input)?;
                let attrs = extra.remove(&symbol.part.pins.len()).unwrap_or_default();
                symbol.pin(bytes, attrs)?;
            } else {
                let record = Properties::next(&mut input, 32_768)?;
                symbol.text(&record)?;
            }
        }
        if !extra.is_empty() {
            return Err("Unmatched Altium pin data.".into());
        }
        // Altium can leave this cached count stale. Never use it to size a
        // collection or skip binary pins, and surface any discrepancy.
        if !info.get("ALLPINCOUNT").is_empty()
            && info.count("ALLPINCOUNT", usize::MAX)? != symbol.part.pins.len()
        {
            symbol
                .warnings
                .insert("Altium's cached pin count differs from the actual pin records.");
        }
        symbol.finish()
    }
}
