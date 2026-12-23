//! Translates archive records into a [`FabricationBundle`].
//!
//! The mapping is deliberately lossy: directories, comments, timestamps,
//! attributes, extra fields and storage details have no place in the bundle.
//! Only regular files survive, with their bytes and in archive order.

use crate::FabricationArchiveError;
use crate::record::{ArchiveRecord, MemberKind};
use std::collections::HashMap;
use tiara_artwork::{FabricationBundle, FabricationFile};
use tiara_format_ports::ImportMapper;

/// Maps an [`ArchiveRecord`] to the files of a [`FabricationBundle`].
#[derive(Debug, Clone, Copy, Default)]
pub struct BundleMapper;

impl BundleMapper {
    /// Moves the regular files of `record` into a bundle without copying
    /// their bytes. Directories are dropped once their paths are known safe.
    ///
    /// # Errors
    /// Reports a member path that is empty, absolute or not a plain relative
    /// path, and two members whose paths differ only by case.
    pub fn into_model(record: ArchiveRecord) -> Result<FabricationBundle, FabricationArchiveError> {
        // Keys are lower-cased: Windows and macOS file systems ignore case.
        let mut seen: HashMap<String, String> = HashMap::new();
        let mut files = Vec::new();
        for member in record.members {
            let path = match member.kind {
                MemberKind::Directory => member.name.strip_suffix('/').unwrap_or(&member.name),
                MemberKind::File => &member.name,
            };
            if !is_safe_path(path) {
                return Err(FabricationArchiveError::UnsafePath { name: member.name });
            }
            if let Some(first) = seen.insert(path.to_lowercase(), member.name.clone()) {
                return Err(FabricationArchiveError::DuplicatePath {
                    name: member.name,
                    first,
                });
            }
            if member.kind == MemberKind::File {
                files.push(FabricationFile {
                    path: path.to_owned(),
                    bytes: member.contents,
                });
            }
        }
        Ok(FabricationBundle { files })
    }
}

impl ImportMapper<ArchiveRecord, FabricationBundle> for BundleMapper {
    type Error = FabricationArchiveError;

    fn to_model(&self, record: &ArchiveRecord) -> Result<FabricationBundle, Self::Error> {
        Self::into_model(record.clone())
    }
}

/// A relative path of plain `/`-separated names. Backslashes, colons (drive
/// letters and alternate streams) and control characters are refused.
fn is_safe_path(path: &str) -> bool {
    !path
        .chars()
        .any(|c| c.is_control() || matches!(c, '\\' | ':'))
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}
