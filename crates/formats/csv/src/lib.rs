//! `Comma-separated table` import and export boundary (TIARA-8a4.36.12).
//! Headers are ordinary records. The consumer decides how to interpret them.
#![forbid(unsafe_code)]

use std::io::{self, Write};
use tiara_format_ports::{Export, ExportMapper, Format, Import, ImportMapper};
pub mod codec;
use codec::Document;

pub const FORMAT: Format = Format {
    id: "csv",
    name: "Comma-separated table",
    extensions: &["csv"],
};

/// Test-bench tables use ordered UTF-8 fields and permit ragged rows.
pub struct Csv;

impl ImportMapper<Document, Vec<Vec<String>>> for Csv {
    type Error = io::Error;

    fn to_model(&self, document: &Document) -> io::Result<Vec<Vec<String>>> {
        document
            .records
            .iter()
            .enumerate()
            .map(|(row, record)| {
                record
                    .iter()
                    .enumerate()
                    .map(|(col, field)| {
                        std::str::from_utf8(field)
                            .map(str::to_owned)
                            .map_err(|why| {
                                io::Error::new(
                                    io::ErrorKind::InvalidData,
                                    format!(
                                        "CSV record {}, field {} is not UTF-8 ({why})",
                                        row + 1,
                                        col + 1
                                    ),
                                )
                            })
                    })
                    .collect()
            })
            .collect()
    }
}

impl ExportMapper<[Vec<String>], Document> for Csv {
    type Error = io::Error;

    fn to_record(&self, rows: &[Vec<String>]) -> io::Result<Document> {
        if rows.iter().any(Vec::is_empty) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "CSV cannot represent a row with no fields",
            ));
        }
        Ok(Document {
            records: rows
                .iter()
                .map(|row| row.iter().map(String::as_bytes).collect())
                .collect(),
        })
    }
}

impl Import<Vec<Vec<String>>> for Csv {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Vec<Vec<String>>> {
        self.to_model(&Document::read(bytes)?)
    }
}

impl Export<[Vec<String>]> for Csv {
    type Error = io::Error;

    fn export(&self, rows: &[Vec<String>], output: &mut dyn Write) -> io::Result<()> {
        self.to_record(rows)?.write(output)
    }
}

#[cfg(test)]
mod tests;
