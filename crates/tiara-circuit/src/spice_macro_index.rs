//! Native `SPMACROS.IND` V1.30 records.
//!
//! `FUN_01711920` reads four length-prefixed byte strings and five table
//! offsets. `FUN_0170b2d0` writes the tables and fills in those offsets.
//! Each table starts with a signed 16-bit count. Entries contain a counted
//! name and two 32-bit values giving a byte range in the model source.

use std::io::{self, Read};
use std::path::Path;

mod compiler;
mod refresh;
pub use compiler::compile_readable_spice;
pub use refresh::{INDEX_FILE, RefreshMode, RefreshReport, refresh};

const SIGNATURE: &[u8] = b"Spice Library Index File";
const VERSION: &[u8] = b"V1.30";
const TABLE_COUNT: usize = 5;

/// A library entry in one of the native index tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The original code-page bytes. Model names are not necessarily UTF-8.
    pub name: Vec<u8>,
    pub offset: u32,
    pub length: u32,
}

/// The native aggregate index. Table order and repeated records are significant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    producer: Vec<u8>,
    description: Vec<u8>,
    tables: [Vec<Record>; TABLE_COUNT],
}

impl Index {
    /// Creates an index with TIARA as the producer. Callers supply rows in
    /// the order used by the index consumer.
    #[must_use]
    pub fn from_tables(tables: [Vec<Record>; TABLE_COUNT]) -> Self {
        Self {
            producer: b"TIARA".to_vec(),
            description: Vec::new(),
            tables,
        }
    }

    #[must_use]
    pub const fn tables(&self) -> &[Vec<Record>; TABLE_COUNT] {
        &self.tables
    }

    /// Loads a native aggregate index.
    ///
    /// # Errors
    /// Returns the filesystem error or the invalid index field.
    pub fn read(path: &Path) -> io::Result<Self> {
        Self::decode(&std::fs::read(path)?)
    }

    /// Reads all five tables without changing record order or producer bytes.
    ///
    /// # Errors
    /// Rejects unrecognized versions, bad offsets, and incomplete records.
    pub fn decode(bytes: &[u8]) -> io::Result<Self> {
        Self::decode_tables(bytes, true)
    }

    /// Reads a per-library `.IND`. The native merger (`FUN_0170b5e0`) skips
    /// its directory offsets and reads the five tables sequentially.
    ///
    /// # Errors
    /// Rejects unrecognized versions and incomplete records.
    pub fn decode_library(bytes: &[u8]) -> io::Result<Self> {
        Self::decode_tables(bytes, false)
    }

    fn decode_tables(bytes: &[u8], check_offsets: bool) -> io::Result<Self> {
        let mut input = bytes;
        if short_string(&mut input)? != SIGNATURE {
            return Err(invalid("Invalid SPICE macro index signature"));
        }
        if short_string(&mut input)? != VERSION {
            return Err(invalid("Unsupported SPICE macro index version"));
        }

        let producer = short_string(&mut input)?;
        let description = short_string(&mut input)?;
        let mut offsets = [0; TABLE_COUNT];
        for offset in &mut offsets {
            *offset = u32::from_le_bytes(read_array(&mut input)?);
        }

        let mut tables = std::array::from_fn(|_| Vec::new());
        for (offset, records) in offsets.into_iter().zip(&mut tables) {
            if check_offsets && offset as usize != bytes.len() - input.len() {
                return Err(invalid("Invalid SPICE macro index table offset"));
            }
            let count = i16::from_le_bytes(read_array(&mut input)?);
            let count = usize::try_from(count)
                .map_err(|_| invalid("Negative SPICE macro index table count"))?;
            // Even the shortest record takes a length byte and two u32 fields.
            if count > input.len() / 9 {
                return Err(invalid("Truncated SPICE macro index table"));
            }
            records.reserve(count);
            for _ in 0..count {
                records.push(Record {
                    name: short_string(&mut input)?,
                    offset: u32::from_le_bytes(read_array(&mut input)?),
                    length: u32::from_le_bytes(read_array(&mut input)?),
                });
            }
        }
        if !input.is_empty() {
            return Err(invalid(
                "Unexpected bytes after the SPICE macro index tables",
            ));
        }

        Ok(Self {
            producer,
            description,
            tables,
        })
    }

    /// Writes a complete V1.30 image with native table offsets.
    ///
    /// # Errors
    /// Returns an error when a value exceeds the native field width.
    pub fn encode(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        for field in [SIGNATURE, VERSION, &self.producer, &self.description] {
            push_string(&mut bytes, field)?;
        }
        let directory = bytes.len();
        bytes.extend_from_slice(&[0; 4 * TABLE_COUNT]);

        for (number, table) in self.tables.iter().enumerate() {
            let offset = u32::try_from(bytes.len())
                .map_err(|_| invalid("SPICE macro index exceeds the native offset range"))?;
            let slot = directory + number * 4;
            bytes[slot..slot + 4].copy_from_slice(&offset.to_le_bytes());
            let count = i16::try_from(table.len())
                .map_err(|_| invalid("SPICE macro index table exceeds 32767 entries"))?;
            bytes.extend_from_slice(&count.to_le_bytes());
            for record in table {
                push_string(&mut bytes, &record.name)?;
                bytes.extend_from_slice(&record.offset.to_le_bytes());
                bytes.extend_from_slice(&record.length.to_le_bytes());
            }
        }
        Ok(bytes)
    }

    /// Publishes an index to a caller-owned destination atomically.
    ///
    /// # Errors
    /// A format or filesystem error leaves any previous index in place.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        tiara_formats::atomic_file::write(path, &self.encode()?)
    }
}

fn read_array<const N: usize>(input: &mut &[u8]) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn short_string(input: &mut &[u8]) -> io::Result<Vec<u8>> {
    let [length] = read_array(input)?;
    let mut bytes = vec![0; usize::from(length)];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn push_string(bytes: &mut Vec<u8>, field: &[u8]) -> io::Result<()> {
    let length = u8::try_from(field.len())
        .map_err(|_| invalid("SPICE macro index string exceeds 255 bytes"))?;
    bytes.push(length);
    bytes.extend_from_slice(field);
    Ok(())
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
#[path = "spice_macro_index_tests.rs"]
mod tests;
