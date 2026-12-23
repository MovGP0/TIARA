//! Translates job records into the layer list TIARA opens.

use crate::GerberJobError;
use crate::record::{JobDocument, JobFile};
use crate::relative::normalize_path;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use tiara_artwork::{LayerKind, LayerManifest, LayerPolarity, LayerSource};
use tiara_format_ports::ImportMapper;

/// Maps every `FilesAttributes` entry, in job order, or fails as a whole.
///
/// Paths are normalized; a `FileFormat` or `FilePolarity` TIARA does not know
/// is refused rather than dropped. Members other than `Path`, `FileFunction`,
/// `FileFormat` and `FilePolarity` have no place in the manifest and stay in
/// the record only.
#[derive(Debug, Clone, Copy, Default)]
pub struct ManifestMapper;

impl ImportMapper<JobDocument, LayerManifest> for ManifestMapper {
    type Error = GerberJobError;

    fn to_model(&self, record: &JobDocument) -> Result<LayerManifest, GerberJobError> {
        if record.files_attributes.is_empty() {
            return Err(GerberJobError::NoFiles);
        }
        // Keys are lower-cased: Windows and macOS file systems ignore case.
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut layers = Vec::with_capacity(record.files_attributes.len());
        for (index, file) in record.files_attributes.iter().enumerate() {
            let layer = map_file(index, file)?;
            match seen.entry(layer.path.to_lowercase()) {
                Entry::Occupied(first) => {
                    return Err(GerberJobError::DuplicatePath {
                        first: *first.get(),
                        index,
                        path: layer.path,
                    });
                }
                Entry::Vacant(slot) => {
                    slot.insert(index);
                }
            }
            layers.push(layer);
        }
        Ok(LayerManifest { layers })
    }
}

fn map_file(index: usize, file: &JobFile) -> Result<LayerSource, GerberJobError> {
    let path = normalize_path(&file.path).map_err(|reason| GerberJobError::InvalidPath {
        index,
        path: file.path.clone(),
        reason,
    })?;
    let function = file
        .file_function
        .as_deref()
        .map(|value| function(index, value))
        .transpose()?;
    let kind = file
        .file_format
        .as_deref()
        .map(|value| kind(index, value))
        .transpose()?;
    let polarity = file
        .file_polarity
        .as_deref()
        .map(|value| polarity(index, value))
        .transpose()?;
    Ok(LayerSource {
        path,
        function,
        polarity,
        kind,
    })
}

fn function(index: usize, value: &str) -> Result<String, GerberJobError> {
    if value.trim().is_empty() {
        Err(GerberJobError::EmptyFunction { index })
    } else {
        Ok(value.to_owned())
    }
}

fn kind(index: usize, value: &str) -> Result<LayerKind, GerberJobError> {
    if value.eq_ignore_ascii_case("Gerber") {
        Ok(LayerKind::Artwork)
    } else if value.eq_ignore_ascii_case("XNC") || value.eq_ignore_ascii_case("Excellon") {
        Ok(LayerKind::Drill)
    } else {
        Err(GerberJobError::UnsupportedFormat {
            index,
            value: value.to_owned(),
        })
    }
}

fn polarity(index: usize, value: &str) -> Result<LayerPolarity, GerberJobError> {
    if value.eq_ignore_ascii_case("Positive") {
        Ok(LayerPolarity::Positive)
    } else if value.eq_ignore_ascii_case("Negative") {
        Ok(LayerPolarity::Negative)
    } else {
        Err(GerberJobError::UnsupportedPolarity {
            index,
            value: value.to_owned(),
        })
    }
}
