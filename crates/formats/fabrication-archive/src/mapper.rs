//! Translates archive records into a [`FabricationBundle`].
//!
//! The mapping is deliberately lossy: directories, comments, timestamps,
//! attributes, extra fields and storage details have no place in the bundle.
//! Only regular files survive, with their bytes and in archive order.

use crate::FabricationArchiveError;
use crate::record::{ArchiveRecord, MemberKind};
use tiara_artwork::{FabricationBundle, FabricationFile};
use tiara_format_ports::{ExportMapper, ImportMapper};

/// Maps an [`ArchiveRecord`] to the files of a [`FabricationBundle`].
#[derive(Debug, Clone, Copy, Default)]
pub struct BundleMapper;

impl ExportMapper<FabricationBundle, tiara_zip::Package> for BundleMapper {
    type Error = FabricationArchiveError;
    fn to_record(&self, model: &FabricationBundle) -> Result<tiara_zip::Package, Self::Error> {
        let files = model
            .files
            .iter()
            .map(|f| tiara_zip::File {
                path: f.path.clone(),
                contents: f.bytes.clone(),
            })
            .collect::<Vec<_>>();
        tiara_zip::Package::pack(&files, b"")
    }
}

impl BundleMapper {
    /// Moves the regular files of `record` into a bundle without copying
    /// their bytes. Directories are dropped once their paths are known safe.
    ///
    /// # Errors
    /// Reports a member path that is empty, absolute or not a plain relative
    /// path, and two members whose paths differ only by case.
    pub fn into_model(record: ArchiveRecord) -> Result<FabricationBundle, FabricationArchiveError> {
        tiara_zip::validate_names(&record)?;
        let mut files = Vec::new();
        for member in record.members {
            if member.kind == MemberKind::File {
                files.push(FabricationFile {
                    path: member.name,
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
