use std::path::Path;

use super::Editor;

/// File identity includes directory aliases, symbolic links and hard links.
/// Open can fall back to its normal loader when identity cannot be read.
pub(super) fn same_file(source: &Path, destination: &Path) -> bool {
    same_destination(source, destination).unwrap_or(false)
}

/// Output must stop when an existing destination's identity cannot be read.
pub(super) fn same_destination(source: &Path, destination: &Path) -> Result<bool, String> {
    if source == destination {
        return Ok(true);
    }
    if !destination
        .try_exists()
        .map_err(|error| error.to_string())?
    {
        return Ok(false);
    }
    same_file::is_same_file(source, destination)
        .map_err(|error| format!("Cannot verify the output destination: {error}"))
}

impl Editor {
    pub(super) fn protect_output_path(&self, destination: &Path) -> Result<(), String> {
        if let Some(source) = &self.path
            && same_destination(source, destination)?
        {
            return Err("Choose a different file. This file belongs to an open circuit.".into());
        }
        Ok(())
    }
}
