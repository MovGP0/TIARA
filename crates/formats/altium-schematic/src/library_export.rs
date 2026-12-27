//! Streaming Altium binary schematic library export. Only the directory and
//! the current symbol live in memory. Publish the temporary file after finish.
use cfb::{CompoundFile, Version};
use std::{
    collections::BTreeSet,
    fmt::Write as _,
    io::{self, Read, Seek, SeekFrom, Write},
};
use tiara_parts::Component;

use super::{MAX_BYTES, MAX_RECORDS, frame, invalid};
mod drawing;
mod pins;
#[cfg(test)]
mod tests;

type Warnings = BTreeSet<String>;
const HEADER: &str =
    "|HEADER=Protel for Windows - Schematic Library Editor Binary File Version 5.0";

/// A new, single-use binary schematic library. Discard its output on any error.
pub struct Writer<W> {
    file: CompoundFile<W>,
    sections: Vec<(String, String)>,
    names: BTreeSet<String>,
    weight: usize,
    bytes: usize,
}

impl<W: Read + Write + Seek> Writer<W> {
    /// Start a library in an empty temporary file or buffer.
    ///
    /// # Errors
    /// Returns an error on occupied output or compound-file initialization failure.
    pub fn new(mut output: W) -> Result<Self, String> {
        if output
            .seek(SeekFrom::End(0))
            .map_err(|why| why.to_string())?
            != 0
        {
            return Err("Choose an empty file for the new SchLib.".into());
        }
        let file = CompoundFile::create_with_version(Version::V3, output)
            .map_err(|why| why.to_string())?;
        Ok(Self {
            file,
            sections: Vec::new(),
            names: BTreeSet::new(),
            weight: 1,
            bytes: 0,
        })
    }

    /// Append one component and collect distinct conversion notices.
    ///
    /// # Errors
    /// Rejects unsupported symbols, ambiguous connections and write failures.
    pub fn add(&mut self, part: &Component, warnings: &mut Warnings) -> Result<(), String> {
        self.append(part, warnings)
            .map_err(|why| format!("Cannot export “{}” to SchLib. {why}", part.name))
    }

    fn append(&mut self, part: &Component, warnings: &mut Warnings) -> io::Result<()> {
        validate(part)?;
        if self.sections.len() >= 50_000 {
            return Err(invalid("SchLib exceeds 50,000 components."));
        }
        let upper = part.name.to_uppercase();
        if !self.names.insert(upper.clone()) {
            return Err(invalid("Duplicate library name ignoring case."));
        }
        let mut data = Vec::new();
        let mut first = String::from(
            "|RECORD=1|IndexInSheet=-1|OwnerPartId=-1|PartCount=2|DisplayModeCount=1|CurrentPartId=1|Location.X=0|Location.Y=0",
        );
        text(&mut first, "LibReference", &part.name)?;
        if !part.field("Description").is_empty() {
            text(
                &mut first,
                "ComponentDescription",
                part.field("Description"),
            )?;
        }
        write!(first, "|AllPinCount={}", part.pins.len()).map_err(io::Error::other)?;
        frame(&mut data, &first)?;
        let aux = pins::encode(part, &mut data, warnings)?;
        let mut index = part.pins.len();
        for graphic in &part.artwork.graphics {
            frame(&mut data, &drawing::encode(graphic, index, warnings)?)?;
            index += 1;
            if data.len() > 8 * 1024 * 1024 {
                return Err(invalid("SchLib symbol is too large."));
            }
        }
        index += properties(part, index, &mut data, warnings)?;
        self.weight += index + 1;
        self.bytes += data.len();
        if self.weight > MAX_RECORDS || self.bytes > MAX_BYTES || data.len() > 8 * 1024 * 1024 {
            return Err(invalid("SchLib exceeds the record or file size limit."));
        }
        // Readers that ignore SectionKeys (including KiCad 10) use the
        // storage name as the symbol name. Reserve our generated prefix.
        let key = if part.name.encode_utf16().count() > 31
            || part.name.contains(['/', '\\', ':', '!', '*'])
            || matches!(
                upper.as_str(),
                "." | ".." | "FILEHEADER" | "SECTIONKEYS" | "STORAGE"
            )
            || upper.starts_with("TIARA_KEY_")
        {
            warnings.insert("Readers without SectionKeys support may display generated IDs for long or reserved symbol names.".into());
            format!("TIARA_KEY_{:08}", self.sections.len())
        } else {
            part.name.clone()
        };
        self.file.create_storage(&key)?;
        self.file
            .create_new_stream(format!("{key}/Data"))?
            .write_all(&data)?;
        aux.write(&mut self.file, &key)?;
        self.sections.push((part.name.clone(), key));
        Ok(())
    }

    /// Finalize the component catalogue and return the underlying file.
    ///
    /// # Errors
    /// Rejects an empty library, an oversized file or a failed write.
    pub fn finish(self) -> Result<W, String> {
        self.complete().map_err(|why| why.to_string())
    }

    fn complete(mut self) -> io::Result<W> {
        let count = self.sections.len();
        if count == 0 {
            return Err(invalid("The library contains no symbols."));
        }
        let mut header = format!(
            "{HEADER}|Weight={}|MinorVersion=9|FontIdCount=1|Size1=10|FontName1=Arial|UseMBCS=T|IsBOC=T|CompCount={count}",
            self.weight
        );
        let mut keys = format!("|KeyCount={count}");
        for (i, (name, _)) in self.sections.iter().enumerate() {
            text(&mut header, &format!("LibRef{i}"), name)?;
            write!(header, "|PartCount{i}=2").map_err(io::Error::other)?;
        }
        self.sections.sort_unstable();
        for (i, (name, key)) in self.sections.into_iter().enumerate() {
            text(&mut keys, &format!("LibRef{i}"), &name)?;
            text(&mut keys, &format!("SectionKey{i}"), &key)?;
        }
        frame(&mut self.file.create_new_stream("FileHeader")?, &header)?;
        frame(&mut self.file.create_new_stream("SectionKeys")?, &keys)?;
        frame(
            &mut self.file.create_new_stream("Storage")?,
            "|HEADER=Icon storage",
        )?;
        self.file.flush()?;
        let mut output = self.file.into_inner();
        if output.seek(SeekFrom::End(0))? > MAX_BYTES as u64 {
            return Err(invalid("SchLib export exceeds the file size limit."));
        }
        Ok(output)
    }
}

fn validate(part: &Component) -> io::Result<()> {
    if part.pins.len() > 512 || part.artwork.graphics.len() > 16_384 || part.fields.len() > 1023 {
        return Err(invalid(
            "Too many terminals, drawings or parameters for SchLib.",
        ));
    }
    if !part.field("TINA.Unavailable").is_empty() {
        return Err(invalid(part.field("TINA.Unavailable")));
    }
    if part.name.trim().is_empty() || part.name.trim() != part.name || part.name.len() > 1024 {
        return Err(invalid("Invalid library reference."));
    }
    if part.body_styles.len() != 1
        || part.pins.iter().any(|p| p.unit > 1 || p.style > 1)
        || part
            .artwork
            .graphics
            .iter()
            .any(|g| g.unit > 1 || g.style > 1)
    {
        return Err(invalid(
            "Only a single unit with a single body style is supported.",
        ));
    }
    if part.power.is_some() || !part.bonds.is_empty() || !part.package_bonds.is_empty() {
        return Err(invalid(
            "Power nets and bonded pads cannot be converted safely.",
        ));
    }
    if part.pins.is_empty() && part.artwork.graphics.is_empty() {
        return Err(invalid("No drawing or terminals are available."));
    }
    Ok(())
}

fn text(record: &mut String, key: &str, value: &str) -> io::Result<()> {
    if value.len() > 65_000 {
        return Err(invalid("SchLib property exceeds the string length limit."));
    }
    if value.contains('|') || value.chars().any(char::is_control) {
        return Err(invalid(&format!(
            "Unsupported separator or control character in {key}."
        )));
    }
    if value.is_ascii() {
        write!(record, "|{key}={value}").map_err(io::Error::other)?;
    } else {
        write!(record, "|%UTF8%{key}={value}|||{key}=").map_err(io::Error::other)?;
        record.extend(value.chars().map(|c| if c.is_ascii() { c } else { '?' }));
    }
    Ok(())
}

fn properties(
    part: &Component,
    start: usize,
    out: &mut Vec<u8>,
    warnings: &mut Warnings,
) -> io::Result<usize> {
    warnings.insert("SchLib uses default pin and parameter fonts and parameter positions.".into());
    let mut keys = BTreeSet::new();
    let mut count = 0;
    for field in &part.fields {
        let (id, key) = match field.name.as_str() {
            "Reference" => (34, "Designator"),
            "Value" => (41, "Comment"),
            name => (41, name),
        };
        if key.trim().is_empty() || !keys.insert(key.to_lowercase()) {
            return Err(invalid("Property names would collide or be empty."));
        }
        let y = if id == 34 { 15 } else { -15 };
        let mut record = format!(
            "|RECORD={id}|OwnerIndex=0|OwnerPartId=-1|IndexInSheet={}|Location.X=0|Location.Y={y}|FontID=1|Color=8388608",
            start + count
        );
        if !matches!(field.name.as_str(), "Reference" | "Value") {
            record.push_str("|IsHidden=T");
        }
        text(&mut record, "Name", key)?;
        let mut value = field.value.clone();
        if id == 34 && !value.ends_with('?') {
            value.push('?');
        }
        if value.contains(['|', '\n', '\r', '\t']) && id != 34 {
            warnings.insert("Vertical bars and line breaks in parameter values are replaced with a broken bar or space.".into());
            value = value.replace('|', "¦").replace(['\n', '\r', '\t'], " ");
        }
        text(&mut record, "Text", &value)?;
        frame(out, &record)?;
        count += 1;
    }
    if !part.include_in_bom || !part.on_board || part.exclude_from_sim {
        warnings.insert("Review BOM, board and simulation exclusions in Altium. These flags are not transferred.".into());
    }
    if part.simulation.is_some()
        || !part.field("Footprint").is_empty()
        || !part.field("TINA.Kind").is_empty()
    {
        warnings.insert("Footprint and simulation references become parameters. Reconnect their libraries in Altium.".into());
    }
    if !part.field("TINA Preview").is_empty() {
        warnings.insert(
            "Native artwork missing from the TINA preview will also be missing from the library."
                .into(),
        );
    }
    Ok(count)
}
