//! `FUN_00eb9e20` reads a footprint name and Delphi string-list text.
//! The child records remain in their exact position. Neither an unverified
//! pad map nor coordinates are inferred from the number of records.
use crate::{Library, Record, invalid, wire};
use std::io;
use tiara_format_ports::{ExportMapper, ImportMapper};
use tiara_parts::Footprint;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    pub name: String,
    /// Exact category text, including line terminators.
    pub categories: String,
}

impl Entry {
    pub(crate) fn parse(record: &Record, wide: bool) -> io::Result<(Self, &[u8])> {
        let mut data = record.data.as_slice();
        let name = wire::text(&mut data, wide)?;
        let categories = wire::text(&mut data, wide)?;
        let entry = Self { name, categories };
        entry.validate()?;
        Ok((entry, data))
    }
    fn validate(&self) -> io::Result<()> {
        if self.name.is_empty()
            || self.name.chars().any(char::is_control)
            || self.categories.contains('\0')
        {
            return Err(invalid("Invalid FPL entry text"));
        }
        Ok(())
    }
}

impl Library {
    /// Installed V1.0 libraries use `TFootPrint` with additional fields
    /// after the two catalogue strings. Only infer a tag from complete
    /// two-string records when the named record is absent.
    ///
    /// # Errors
    /// Malformed named record, no candidate, or ambiguous inferred tags.
    pub fn candidate_tag(&self) -> io::Result<&[u8]> {
        const FOOTPRINT: &[u8] = b"TFootPrint";
        let mut named = false;
        for record in self.records.iter().filter(|r| r.tag == FOOTPRINT) {
            Entry::parse(record, self.library.subtype != 1)?;
            named = true;
        }
        if named {
            return Ok(FOOTPRINT);
        }
        let mut candidate = None;
        for record in &self.records {
            if matches!(record.tag.as_slice(), b"TPad" | b"TSmdPad") {
                continue;
            }
            if Entry::parse(record, self.library.subtype != 1)
                .is_ok_and(|(_, tail)| tail.is_empty())
            {
                let tag = record.tag.as_slice();
                if candidate
                    .replace(tag)
                    .is_some_and(|previous| previous != tag)
                {
                    return Err(invalid("Ambiguous FPL entry tag"));
                }
            }
        }
        candidate.ok_or_else(|| invalid("No identifiable FPL entry tag"))
    }

    /// The caller identifies the footprint tag. Indices refer to the full
    /// record stream, so repeated names remain independently addressable.
    ///
    /// # Errors
    /// Malformed entries with the selected tag.
    pub fn entries(&self, tag: &[u8]) -> io::Result<Vec<(usize, Entry)>> {
        self.records
            .iter()
            .enumerate()
            .filter(|(_, r)| r.tag == tag)
            .map(|(i, r)| Entry::parse(r, self.library.subtype != 1).map(|(entry, _)| (i, entry)))
            .collect()
    }

    /// Update just the selected catalogue fields in an existing library.
    ///
    /// # Errors
    /// Invalid index, tag mismatch or unrepresentable fields.
    pub fn replace_entry(&mut self, tag: &[u8], index: usize, entry: &Entry) -> io::Result<()> {
        let wide = self.library.subtype != 1;
        let record = self
            .records
            .get_mut(index)
            .filter(|r| r.tag == tag)
            .ok_or_else(|| invalid("Expected FPL entry at this index"))?;
        let (_, tail) = Entry::parse(record, wide)?;
        let mut data = vec![];
        wire::put_text(&mut data, &entry.name, wide)?;
        wire::put_text(&mut data, &entry.categories, wide)?;
        data.extend(tail);
        entry.validate()?;
        record.data = data;
        Ok(())
    }
}

/// Map a catalogue entry for metadata only, or a full footprint record for pads.
pub struct Mapper;

impl ImportMapper<Entry, Footprint> for Mapper {
    type Error = io::Error;

    fn to_model(&self, entry: &Entry) -> io::Result<Footprint> {
        entry.validate()?;
        Ok(Footprint {
            name: entry.name.clone(),
            tags: entry.categories.clone(),
            description: String::new(),
            layer: String::new(),
            fields: vec![],
            pads: vec![],
            models: vec![],
        })
    }
}

impl ExportMapper<Footprint, Entry> for Mapper {
    type Error = io::Error;

    fn to_record(&self, footprint: &Footprint) -> io::Result<Entry> {
        if !footprint.description.is_empty()
            || !footprint.layer.is_empty()
            || !footprint.fields.is_empty()
            || !footprint.pads.is_empty()
            || !footprint.models.is_empty()
        {
            return Err(invalid(
                "FPL catalogue entries only store names and categories",
            ));
        }
        let entry = Entry {
            name: footprint.name.clone(),
            categories: footprint.tags.clone(),
        };
        entry.validate()?;
        Ok(entry)
    }
}
