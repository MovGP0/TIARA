//! Comma-separated byte fields. Quoting and line endings are normalized on write.
use std::io::{self, Write};

pub use csv::ByteRecord as Record;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Document {
    pub records: Vec<Record>,
}

impl Document {
    /// Reads the flexible CSV dialect used by the test bench, including quoted
    /// newlines, doubled quotes and records with differing numbers of fields.
    ///
    /// # Errors
    /// Returns CSV reader failures without publishing a partial document.
    pub fn read(bytes: &[u8]) -> io::Result<Self> {
        let records = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .from_reader(bytes)
            .byte_records()
            .collect::<Result<_, _>>()?;
        Ok(Self { records })
    }

    /// # Errors
    /// Reports unrepresentable empty records and output failures.
    pub fn write(&self, output: &mut dyn Write) -> io::Result<()> {
        if self.records.iter().any(Record::is_empty) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "CSV cannot represent a row with no fields",
            ));
        }
        let mut writer = csv::WriterBuilder::new()
            .has_headers(false)
            .flexible(true)
            .terminator(csv::Terminator::CRLF)
            .from_writer(output);
        for record in &self.records {
            writer.write_byte_record(record)?;
        }
        writer.flush()
    }
}
