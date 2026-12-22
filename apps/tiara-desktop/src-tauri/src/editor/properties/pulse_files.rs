//! PSG files belong to a component Properties session, separate from the circuit.
use std::path::{Path, PathBuf};

use serde::Serialize;
use tiara_core::pulse_generator::{PulsePoint, PulseSequence, read_psg_file, write_psg};

use super::{Editor, PulseRow, display_pulse, parse_pulse, selected_unlocked_component};

#[derive(Debug, Serialize)]
pub struct PsgSourceFile {
    pub name: String,
    pub rows: Vec<PulseRow>,
}

impl Editor {
    // PsgForm initializes the name in FUN_013f78b0 and Save As
    // (FUN_013f8870) uses the current session's basename.
    pub(crate) fn psg_save_name(source: Option<&Path>) -> &str {
        source
            .and_then(Path::file_name)
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or("noname.psg")
    }

    // PsgForm.SaveAs (013f8870) validates before showing the file dialog.
    pub(crate) fn prepare_psg_file(
        &self,
        session: &str,
        rows: &[PulseRow],
    ) -> Result<Vec<u8>, String> {
        self.psg_file_paths(session)?;
        let mut sequence = PulseSequence::empty();
        for (moment, level) in parse_pulse(rows)? {
            sequence.push(PulsePoint { moment, level });
        }
        let mut bytes = Vec::new();
        write_psg(&mut bytes, &sequence).map_err(|why| why.to_string())?;
        Ok(bytes)
    }

    pub(crate) fn psg_file_paths(
        &self,
        session: &str,
    ) -> Result<(Option<PathBuf>, Option<PathBuf>), String> {
        let part = self.current_properties_part(session)?;
        selected_unlocked_component(self.sheet.document(), part.id.number())?;
        if !self.native_file || part.native_pulse().is_none() {
            return Err("Select an editable native digital pulse generator.".into());
        }
        Ok(self.waveform_paths())
    }

    // PsgForm.Load (013f8da0) calls the PSG parser (013f8580).
    // Only publish a complete, usable draft. Retain the current file on failure.
    pub(crate) fn load_psg_file(
        &mut self,
        session: &str,
        path: &Path,
    ) -> Result<PsgSourceFile, String> {
        self.psg_file_paths(session)?;
        let mut sequence = PulseSequence::empty();
        read_psg_file(path, &mut sequence)
            .map_err(|why| format!("Cannot open PSG file {}: {why}", path.display()))?;
        let points: Vec<_> = sequence
            .points()
            .iter()
            .map(|point| (point.moment, point.level))
            .collect();
        let rows = display_pulse(&points);
        parse_pulse(&rows)?;
        let name = self.remember_waveform_file(path.to_path_buf());
        Ok(PsgSourceFile { name, rows })
    }
}

impl crate::editor::Workspace {
    pub(crate) fn save_psg_file(
        &mut self,
        session: &str,
        path: &Path,
        bytes: &[u8],
    ) -> Result<String, String> {
        self.active().psg_file_paths(session)?;
        let path = if path.extension().is_none() {
            path.with_extension("psg")
        } else if crate::editor::has_extension(path, "psg") {
            path.to_path_buf()
        } else {
            return Err("Choose a .psg pulse generator filename.".into());
        };
        self.protect_output_path(&path)?;
        tiara_formats::atomic_file::write(&path, bytes)
            .map_err(|why| format!("Cannot save PSG file {}: {why}", path.display()))?;
        Ok(self.active_mut().remember_waveform_file(path))
    }
}
