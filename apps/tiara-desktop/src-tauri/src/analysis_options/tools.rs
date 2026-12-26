//! Resolve the four AVR executables without starting software from a selected folder.

use super::{AdvancedOptions, AdvancedWindow, AnalysisOptionsState, AtmelStudioPathAdapter};
use std::path::{Path, PathBuf};
use tiara_core::advanced_analysis_options::ArduinoToolchainValidator;
use tiara_core::avr_toolchain::{TOOLCHAIN_PATH, TOOLS};

pub(super) struct Discovery;

fn verify(bin: PathBuf) -> Result<PathBuf, String> {
    if let Some(tool) = TOOLS.iter().find(|tool| !bin.join(tool).is_file()) {
        return Err(format!("Missing {tool} in {}.", bin.display()));
    }
    Ok(bin)
}

fn studio(root: &Path) -> Result<PathBuf, String> {
    if root.as_os_str().is_empty() {
        return Err("Atmel Studio is not configured.".into());
    }
    verify(root.join(TOOLCHAIN_PATH.split('\\').collect::<PathBuf>()))
}

fn arduino(root: &Path) -> Result<PathBuf, String> {
    if root.as_os_str().is_empty() {
        return Err("Arduino is not configured.".into());
    }
    let legacy = root.join("hardware/tools/avr/bin");
    verify(if legacy.is_dir() {
        legacy
    } else {
        root.join("bin")
    })
}

fn candidates(variable: &str, paths: &[&str]) -> impl Iterator<Item = PathBuf> {
    let mut roots = Vec::new();
    if let Some(path) = std::env::var_os(variable) {
        roots.push(PathBuf::from(path));
    }
    for location in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(base) = std::env::var_os(location) {
            roots.extend(paths.iter().map(|path| Path::new(&base).join(path)));
        }
    }
    roots.into_iter().filter(|root| root.is_absolute())
}

impl AtmelStudioPathAdapter for Discovery {
    fn detect_atmel_studio_path(&mut self) -> Option<PathBuf> {
        candidates(
            "ATMEL_STUDIO_HOME",
            &["Atmel/Studio/7.0", "Atmel/Atmel Studio 6.2"],
        )
        .find(|root| studio(root).is_ok())
    }

    fn remember_atmel_studio_path(&mut self, _: &Path) {
        // Only acceptance of the parent window persists a detected path.
    }
}

impl ArduinoToolchainValidator for Discovery {
    fn is_valid_arduino_root(&mut self, path: &Path) -> bool {
        arduino(path).is_ok()
    }
}

pub(super) fn detect(window: &mut AdvancedWindow) {
    window.form_show(&mut Discovery);
    if window.working().arduino_path.as_os_str().is_empty()
        && let Some(path) =
            candidates("ARDUINO_HOME", &["Arduino"]).find(|root| arduino(root).is_ok())
    {
        let _ = window.select_arduino_path(Some(path), &mut Discovery);
    }
}

pub(super) fn status(options: &AdvancedOptions) -> [String; 2] {
    [
        arduino(&options.arduino_path),
        studio(&options.atmel_studio_path),
    ]
    .map(|result| result.map_or_else(|error| error, |_| "All four AVR tools found.".into()))
}

impl AnalysisOptionsState {
    /// Resolves the accepted Arduino AVR tools. Open dialogs cannot redirect this lookup.
    ///
    /// # Errors
    /// Returns the first missing executable or an unconfigured folder.
    pub fn arduino_bin(&self) -> Result<PathBuf, String> {
        arduino(&self.stored.advanced.arduino_path)
    }

    /// Resolves the accepted Atmel Studio tools, including after a preferences reload.
    ///
    /// # Errors
    /// Returns the first missing executable or an unconfigured folder.
    pub fn atmel_bin(&self) -> Result<PathBuf, String> {
        studio(&self.stored.advanced.atmel_studio_path)
    }
}
