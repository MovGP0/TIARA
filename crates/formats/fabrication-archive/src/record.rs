//! External records for a ZIP archive, in the units and order the archive uses.
//!
//! Members appear in central-directory order. Sizes are bytes. Nothing here
//! is interpreted: a fabrication layer is just bytes until a layer reader
//! decodes it elsewhere.

/// One archive as stored: its comment and every member that passed the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveRecord {
    /// Archive comment from the end-of-central-directory record, undecoded.
    pub comment: Vec<u8>,
    /// Members in central-directory order, directories included.
    pub members: Vec<MemberRecord>,
}

/// One central-directory entry and, for a file, its decompressed bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberRecord {
    /// Name as decoded by the archive (UTF-8 or CP437). Directories keep
    /// their trailing `/`. The reader has not judged the path; the mapper does.
    pub name: String,
    pub kind: MemberKind,
    pub method: StorageMethod,
    /// Stored size in bytes, as declared.
    pub compressed_size: u64,
    /// Decompressed size in bytes; equal to `contents.len()`.
    pub size: u64,
    /// CRC-32 checked against `contents` while reading.
    pub crc32: u32,
    /// MS-DOS date and time words, local time, two-second resolution.
    pub modified: Option<DosTimestamp>,
    /// Raw external file attributes.
    pub external_attributes: u32,
    /// Unix mode, when the creating system recorded one.
    pub unix_mode: Option<u32>,
    /// Member comment from the central directory.
    pub comment: String,
    /// Local extra fields, re-encoded as stored, unknown fields included.
    pub extra: Vec<u8>,
    /// Decompressed bytes; empty for a directory.
    pub contents: Vec<u8>,
}

/// What a member stands for. Symbolic links and special files are refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberKind {
    File,
    Directory,
}

/// Compression methods this reader decodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageMethod {
    Stored,
    Deflated,
}

/// The two 16-bit MS-DOS words stored in a ZIP header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DosTimestamp {
    pub date: u16,
    pub time: u16,
}
