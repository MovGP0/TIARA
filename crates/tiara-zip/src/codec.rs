//! Reads ZIP bytes into an [`ArchiveRecord`] with the `zip` crate, in memory.
//!
//! Every entry is checked from its central-directory metadata before any
//! member is decompressed. Contents are then read through a bound one byte
//! past the member limit, so a declared size never sizes an allocation.

use crate::ArchiveError as Error;
use crate::record::{ArchiveRecord, DosTimestamp, MemberKind, MemberRecord, StorageMethod};
use std::io::{Cursor, Read};
use zip::read::ZipFileEntry;
use zip::result::ZipError;
use zip::{CompressionMethod, ZipArchive};

const EOCD_SIGNATURE: &[u8] = b"PK\x05\x06";
const EOCD_LEN: usize = 22;
const ZIP64_LOCATOR_SIGNATURE: &[u8] = b"PK\x06\x07";
const ZIP64_LOCATOR_LEN: usize = 20;
const FILE_TYPE_MASK: u32 = 0o170_000;
const REGULAR_FILE: u32 = 0o100_000;
const DIRECTORY: u32 = 0o040_000;

/// Bounds applied while reading. Tests narrow them; imports use [`Limits::DEFAULT`].
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub entries: usize,
    pub entry_bytes: usize,
    pub total_bytes: usize,
}

impl Limits {
    pub const DEFAULT: Self = Self {
        entries: crate::MAX_ENTRIES,
        entry_bytes: crate::MAX_ENTRY_BYTES,
        total_bytes: crate::MAX_TOTAL_BYTES,
    };
}

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// # Errors
/// Rejects invalid headers, unsupported entries, inconsistent checksums and limit violations.
pub fn read(bytes: &[u8], limits: Limits) -> Result<ArchiveRecord, Error> {
    if bytes.len() > crate::MAX_BYTES {
        return Err(Error::TooLarge { len: bytes.len() });
    }
    // Refuse a forged entry count before the zip crate sizes its tables.
    let declared = declared_entries(bytes)?;
    if declared > limits.entries {
        return Err(Error::TooManyEntries { count: declared });
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|why| zip_error(&why))?;
    if archive.len() > limits.entries {
        return Err(Error::TooManyEntries {
            count: archive.len(),
        });
    }
    // The crate keys members by name, so a repeated name would vanish silently.
    if archive.has_duplicate_names() {
        return Err(Error::Malformed(
            "the central directory names a member twice".to_owned(),
        ));
    }
    let mut checked = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let entry = archive
            .by_index_data(index)
            .map_err(|why| zip_error(&why))?;
        checked.push(check_entry(&entry, limits)?);
    }
    // Local headers must agree with the central directory and must not overlap.
    archive
        .validate_header_consistency()
        .map_err(|why| zip_error(&why))?;
    let mut members = Vec::with_capacity(checked.len());
    let mut total = 0_usize;
    for (index, (kind, method)) in checked.into_iter().enumerate() {
        members.push(read_member(
            &mut archive,
            index,
            kind,
            method,
            limits,
            &mut total,
        )?);
    }
    Ok(ArchiveRecord {
        comment: archive.comment().to_vec(),
        members,
    })
}

/// Entry count from the last end-of-central-directory record. ZIP64 is refused:
/// a fabrication archive within [`crate::MAX_BYTES`] never needs it.
fn declared_entries(bytes: &[u8]) -> Result<usize, Error> {
    let not_zip = || Error::Malformed("no end of central directory record".to_owned());
    let last = bytes.len().checked_sub(EOCD_LEN).ok_or_else(not_zip)?;
    let first = last.saturating_sub(usize::from(u16::MAX));
    let start = (first..=last)
        .rev()
        .find(|&at| bytes[at..].starts_with(EOCD_SIGNATURE))
        .ok_or_else(not_zip)?;
    let zip64_locator = start
        .checked_sub(ZIP64_LOCATOR_LEN)
        .is_some_and(|at| bytes[at..].starts_with(ZIP64_LOCATOR_SIGNATURE));
    let count = u16::from_le_bytes([bytes[start + 10], bytes[start + 11]]);
    if zip64_locator || count == u16::MAX {
        return Err(Error::Unsupported("ZIP64 archives".to_owned()));
    }
    Ok(usize::from(count))
}

fn check_entry(
    entry: &ZipFileEntry<'_>,
    limits: Limits,
) -> Result<(MemberKind, StorageMethod), Error> {
    let name = entry.name().map_err(|why| zip_error(&why))?.into_owned();
    if entry.is_symlink() {
        return Err(Error::Symlink { name });
    }
    if let Some(mode) = entry.unix_mode()
        && !matches!(mode & FILE_TYPE_MASK, 0 | REGULAR_FILE | DIRECTORY)
    {
        return Err(Error::Unsupported(format!("special file {name:?}")));
    }
    if entry.encrypted() {
        return Err(Error::Encrypted { name });
    }
    let method = match entry.compression() {
        CompressionMethod::Stored => StorageMethod::Stored,
        CompressionMethod::Deflated => StorageMethod::Deflated,
        other => {
            return Err(Error::Unsupported(format!(
                "compression {other:?} in {name:?}"
            )));
        }
    };
    if entry.size() > len64(limits.entry_bytes) {
        return Err(Error::EntryTooLarge { name });
    }
    let kind = if entry.is_dir() {
        MemberKind::Directory
    } else {
        MemberKind::File
    };
    Ok((kind, method))
}

fn read_member(
    archive: &mut Archive<'_>,
    index: usize,
    kind: MemberKind,
    method: StorageMethod,
    limits: Limits,
    total: &mut usize,
) -> Result<MemberRecord, Error> {
    let mut file = archive.by_index(index).map_err(|why| zip_error(&why))?;
    let name = file.name().map_err(|why| zip_error(&why))?.into_owned();
    let mut contents = Vec::new();
    if kind == MemberKind::File {
        (&mut file)
            .take(len64(limits.entry_bytes).saturating_add(1))
            .read_to_end(&mut contents)
            .map_err(|why| Error::Malformed(format!("{name:?}: {why}")))?;
        if contents.len() > limits.entry_bytes {
            return Err(Error::EntryTooLarge { name });
        }
        *total = total.saturating_add(contents.len());
        if *total > limits.total_bytes {
            return Err(Error::TotalTooLarge);
        }
    }
    if len64(contents.len()) != file.size() {
        return Err(Error::Malformed(format!(
            "{name:?} holds {} bytes but declares {}",
            contents.len(),
            file.size()
        )));
    }
    Ok(MemberRecord {
        kind,
        method,
        compressed_size: file.compressed_size(),
        size: file.size(),
        crc32: file.crc32(),
        modified: file.last_modified().map(|stamp| DosTimestamp {
            date: stamp.datepart(),
            time: stamp.timepart(),
        }),
        external_attributes: file.external_attributes(),
        unix_mode: file.unix_mode(),
        comment: file.comment().to_owned(),
        extra: file.extra_data().unwrap_or_default(),
        contents,
        name,
    })
}

fn zip_error(why: &ZipError) -> Error {
    match why {
        ZipError::UnsupportedArchive(what) => Error::Unsupported((*what).to_owned()),
        ZipError::CompressionMethodNotSupported(method) => {
            Error::Unsupported(format!("compression method {method}"))
        }
        other => Error::Malformed(other.to_string()),
    }
}

fn len64(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}
