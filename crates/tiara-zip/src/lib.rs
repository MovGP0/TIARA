//! In-memory ZIP support shared by TIARA file adapters.
#![forbid(unsafe_code)]
use record::{ArchiveRecord, MemberKind, MemberRecord};
use std::{
    collections::HashMap,
    error::Error,
    fmt,
    io::{Cursor, Write},
};
use zip::{ZipWriter, write::SimpleFileOptions};
pub mod codec;
pub mod record;

/// Largest archive accepted, in bytes (32 `MiB`).
pub const MAX_BYTES: usize = 32 * 1024 * 1024;
/// Most central-directory entries accepted, directories included.
pub const MAX_ENTRIES: usize = 256;
/// Largest decompressed member, in bytes (8 `MiB`).
pub const MAX_ENTRY_BYTES: usize = 8 * 1024 * 1024;
/// Largest sum of decompressed members, in bytes (64 `MiB`).
pub const MAX_TOTAL_BYTES: usize = 64 * 1024 * 1024;

/// Why an archive could not be imported. No partial bundle is returned.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ArchiveError {
    /// More than [`MAX_BYTES`] of input.
    TooLarge { len: usize },
    /// More than [`MAX_ENTRIES`] entries, declared or listed.
    TooManyEntries { count: usize },
    /// A member over [`MAX_ENTRY_BYTES`], declared or decompressed.
    EntryTooLarge { name: String },
    /// Decompressed members over [`MAX_TOTAL_BYTES`] together.
    TotalTooLarge,
    /// Not a ZIP archive, or headers, sizes or checksums that disagree.
    Malformed(String),
    /// Valid ZIP outside this reader: ZIP64, another compression method or a
    /// special file.
    Unsupported(String),
    /// A member that needs a password.
    Encrypted { name: String },
    /// A symbolic link, which could point anywhere.
    Symlink { name: String },
    /// A member path that is not a plain relative path.
    UnsafePath { name: String },
    /// A member path that repeats an earlier one, ignoring case.
    DuplicatePath { name: String, first: String },
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { len } => write!(
                f,
                "ZIP archive is {len} bytes; the limit is {MAX_BYTES} bytes."
            ),
            Self::TooManyEntries { count } => write!(
                f,
                "ZIP archive has {count} entries; the limit is {MAX_ENTRIES}."
            ),
            Self::EntryTooLarge { name } => write!(
                f,
                "Archive member {name:?} exceeds {MAX_ENTRY_BYTES} bytes."
            ),
            Self::TotalTooLarge => write!(
                f,
                "Archive members exceed {MAX_TOTAL_BYTES} bytes together."
            ),
            Self::Malformed(why) => write!(f, "Invalid ZIP archive. {why}"),
            Self::Unsupported(what) => write!(f, "Unsupported in ZIP archives: {what}."),
            Self::Encrypted { name } => write!(f, "Archive member {name:?} is encrypted."),
            Self::Symlink { name } => write!(f, "Archive member {name:?} is a symbolic link."),
            Self::UnsafePath { name } => {
                write!(f, "Archive member {name:?} is not a safe relative path.")
            }
            Self::DuplicatePath { name, first } => {
                write!(f, "Archive member {name:?} repeats {first:?}.")
            }
        }
    }
}

impl Error for ArchiveError {}

/// A relative path of plain `/`-separated names. Backslashes, colons (drive
/// letters and alternate streams) and control characters are refused.
fn is_safe_path(path: &str) -> bool {
    !path
        .chars()
        .any(|c| c.is_control() || matches!(c, '\\' | ':'))
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// # Errors
/// Checks plain relative paths and rejects case-insensitive collisions.
pub fn validate_names(archive: &ArchiveRecord) -> Result<(), ArchiveError> {
    let mut seen = HashMap::new();
    for member in &archive.members {
        let path = match member.kind {
            MemberKind::Directory => member.name.strip_suffix('/').unwrap_or(&member.name),
            MemberKind::File => &member.name,
        };
        if !is_safe_path(path) {
            return Err(ArchiveError::UnsafePath {
                name: member.name.clone(),
            });
        }
        if let Some(first) = seen.insert(path.to_lowercase(), member.name.clone()) {
            return Err(ArchiveError::DuplicatePath {
                name: member.name.clone(),
                first,
            });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub contents: Vec<u8>,
}

/// Retain the source archive unchanged, including compression, comments, unknown
/// extra fields and directory entries. New archives are built from ordered files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    source: Vec<u8>,
    record: ArchiveRecord,
}

fn malformed(e: impl fmt::Display) -> ArchiveError {
    ArchiveError::Malformed(e.to_string())
}

impl Package {
    /// # Errors
    /// The caller must name a member when the selection is ambiguous.
    pub fn select(
        &self,
        requested: Option<&str>,
        accept: impl Fn(&str) -> bool,
    ) -> Result<&MemberRecord, ArchiveError> {
        let mut candidates = self.files().filter(|f| {
            accept(&f.name) && requested.is_none_or(|name| name.eq_ignore_ascii_case(&f.name))
        });
        let selected = candidates
            .next()
            .ok_or_else(|| malformed("Missing project member"))?;
        if candidates.next().is_some() {
            return Err(malformed("Specify a project member by path"));
        }
        Ok(selected)
    }

    /// # Errors
    /// Requires a bounded archive with safe, distinct names.
    pub fn parse(bytes: &[u8]) -> Result<Self, ArchiveError> {
        let record = codec::read(bytes, codec::Limits::DEFAULT)?;
        validate_names(&record)?;
        Ok(Self {
            source: bytes.to_vec(),
            record,
        })
    }
    /// # Errors
    /// Rejects unrepresentable names, duplicate files and size limit violations.
    pub fn pack(files: &[File], comment: &[u8]) -> Result<Self, ArchiveError> {
        if files.len() > MAX_ENTRIES {
            return Err(ArchiveError::TooManyEntries { count: files.len() });
        }
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.set_raw_comment(comment.into()).map_err(malformed)?;
        let mut total = 0;
        for file in files {
            if !is_safe_path(&file.path) {
                return Err(ArchiveError::UnsafePath {
                    name: file.path.clone(),
                });
            }
            if file.contents.len() > MAX_ENTRY_BYTES {
                return Err(ArchiveError::EntryTooLarge {
                    name: file.path.clone(),
                });
            }
            total += file.contents.len();
            if total > MAX_TOTAL_BYTES {
                return Err(ArchiveError::TotalTooLarge);
            }
            writer
                .start_file(&file.path, SimpleFileOptions::default())
                .map_err(malformed)?;
            writer.write_all(&file.contents).map_err(malformed)?;
        }
        let bytes = writer.finish().map_err(malformed)?.into_inner();
        Self::parse(&bytes)
    }
    #[must_use]
    pub const fn record(&self) -> &ArchiveRecord {
        &self.record
    }
    pub fn files(&self) -> impl Iterator<Item = &MemberRecord> {
        self.record
            .members
            .iter()
            .filter(|m| m.kind == MemberKind::File)
    }
    #[must_use]
    pub fn member(&self, path: &str) -> Option<&MemberRecord> {
        self.files().find(|f| f.name.eq_ignore_ascii_case(path))
    }
    #[must_use]
    pub const fn encode(&self) -> &[u8] {
        self.source.as_slice()
    }
}

/// Resolve Windows-style project references entirely within a package.
/// # Errors
/// Absolute paths and attempts to leave the package are rejected.
pub fn relative_path(owner: &str, reference: &str) -> Result<String, ArchiveError> {
    let unsafe_path = || ArchiveError::UnsafePath {
        name: reference.to_owned(),
    };
    let normalized = reference.replace('\\', "/");
    if !is_safe_path(owner)
        || normalized.starts_with('/')
        || normalized.contains(':')
        || normalized.is_empty()
    {
        return Err(unsafe_path());
    }
    let mut parts: Vec<_> = owner.split('/').collect();
    parts.pop();
    for part in normalized.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop().ok_or_else(unsafe_path)?;
            }
            "" => return Err(unsafe_path()),
            _ => parts.push(part),
        }
    }
    let path = parts.join("/");
    if !is_safe_path(&path) {
        return Err(unsafe_path());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enforces_names_and_keeps_archive_bytes() -> Result<(), ArchiveError> {
        let f = |name: &str| File {
            path: name.to_owned(),
            contents: vec![0, 255],
        };
        let p = Package::pack(&[f("dir/a"), f("b")], b"comment")?;
        assert_eq!(p.record().comment, b"comment");
        assert_eq!(Package::parse(p.encode())?, p);
        assert!(Package::pack(&[f("dir/a"), f("DIR/A")], b"").is_err());
        assert!(Package::pack(&[f("../x")], b"").is_err());
        assert_eq!(relative_path("dir/file", "..\\more\\a")?, "more/a");
        assert!(relative_path("dir/file", "../../a").is_err());
        assert!(relative_path("a", "C:\\a").is_err());
        Ok(())
    }
}
