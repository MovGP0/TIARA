use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Serialize;
use tiara_text::symbol_font::{self, MAX_FONT_BYTES, SymbolFont};

#[derive(Debug, Clone, Serialize)]
pub struct SymbolFontResource {
    pub font: SymbolFont,
    pub bytes: Vec<u8>,
}

static RESOURCE: OnceLock<Result<SymbolFontResource, String>> = OnceLock::new();

/// Use the same immutable font bytes and mapping for validation and rendering.
/// # Errors
/// Returns the cached source error when the installed font could not be read.
pub fn cached() -> Result<&'static SymbolFontResource, String> {
    RESOURCE
        .get_or_init(load_symbol_font)
        .as_ref()
        .map_err(Clone::clone)
}

/// Check every Symbol source fragment against the shared installed font.
/// # Errors
/// Refuses unavailable fonts and reports unsupported glyphs with their source line.
pub fn validate(content: &tiara_text::equation_text::EquationText) -> Result<(), String> {
    validate_with(content, || cached().map(|resource| &resource.font))
}

fn validate_with<'a>(
    content: &tiara_text::equation_text::EquationText,
    load: impl FnOnce() -> Result<&'a SymbolFont, String>,
) -> Result<(), String> {
    if let Some(sources) = content.symbol_sources() {
        let font = load()?;
        for (line, source) in sources {
            font.encode(source).map_err(|message| {
                tiara_text::equation_text::TextError { line, message }.to_string()
            })?;
        }
    }
    Ok(())
}

/// Read the installed resource without invoking a native font API.
/// No font data is compiled into the application or written to its repository.
/// # Errors
/// Refuses missing, unreadable, malformed and unsupported font sources.
pub fn load_symbol_font() -> Result<SymbolFontResource, String> {
    let configured = std::env::var_os("TIARA_SYMBOL_FONT");
    let windows = if cfg!(windows) {
        std::env::var_os("WINDIR")
    } else {
        None
    };
    let path = choose_path(configured.as_deref(), windows.as_deref())?;
    load_at(&path)
}

fn choose_path(configured: Option<&OsStr>, windows: Option<&OsStr>) -> Result<PathBuf, String> {
    if let Some(path) = configured {
        if path.is_empty() {
            return Err("TIARA_SYMBOL_FONT must point to a font file.".into());
        }
        return Ok(PathBuf::from(path));
    }
    windows
        .filter(|path| !path.is_empty())
        .map(|path| Path::new(path).join("Fonts/symbol.ttf"))
        .ok_or_else(|| {
            "No installed Symbol font was found. Set TIARA_SYMBOL_FONT to a Microsoft-symbol TrueType or OpenType font file.".into()
        })
}

fn load_at(path: &Path) -> Result<SymbolFontResource, String> {
    let bytes = read_bytes(path)?;
    let font = symbol_font::parse(&bytes)?;
    Ok(SymbolFontResource { font, bytes })
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let file = File::open(path)
        .map_err(|error| format!("The Symbol font file could not be opened: {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("The Symbol font file metadata could not be read: {error}"))?;
    if !metadata.is_file() {
        return Err("The Symbol font source must be a file.".into());
    }
    let limit = u64::try_from(MAX_FONT_BYTES)
        .map_err(|_| "The Symbol font adapter limit exceeds this platform.")?;
    if metadata.len() > limit {
        return Err("The Symbol font exceeds the 16 MiB adapter limit.".into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("The Symbol font file could not be read: {error}"))?;
    if bytes.len() > MAX_FONT_BYTES {
        return Err("The Symbol font exceeds the 16 MiB adapter limit.".into());
    }
    if bytes.is_empty() {
        return Err("The Symbol font file is empty.".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
