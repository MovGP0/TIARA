//! Job paths that stay inside the folder of the job file.

use std::error::Error;
use std::fmt;

/// Why a job path cannot be opened safely relative to the job file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    /// Nothing but whitespace, or only `.` segments.
    Empty,
    /// A control character, including NUL.
    Control,
    /// A colon: a drive letter, an alternate data stream or a URI scheme.
    Colon,
    /// A leading `/` or `\`, including UNC and device paths.
    Absolute,
    /// A first segment starting with `~`.
    HomeRelative,
    /// A `..` segment.
    Traversal,
    /// One of `<>"|?*`, which Windows cannot store in a name.
    ReservedCharacter(char),
    /// A segment ending in `.` or a space, which Windows strips.
    TrailingDotOrSpace,
    /// A Windows device name such as `CON` or `LPT1`, with any extension.
    ReservedName,
    /// A trailing separator or `.`: a folder rather than a file.
    Directory,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("is empty"),
            Self::Control => f.write_str("contains a control character"),
            Self::Colon => f.write_str("contains a colon (drive, stream or URI)"),
            Self::Absolute => f.write_str("is absolute"),
            Self::HomeRelative => f.write_str("is relative to a home folder"),
            Self::Traversal => f.write_str("leaves the job folder"),
            Self::ReservedCharacter(c) => write!(f, "contains reserved character {c:?}"),
            Self::TrailingDotOrSpace => f.write_str("has a segment ending in a dot or space"),
            Self::ReservedName => f.write_str("names a Windows device"),
            Self::Directory => f.write_str("names a folder, not a file"),
        }
    }
}

impl Error for PathError {}

/// Normalizes a job path to `/`-separated segments below the job folder.
///
/// `\` becomes `/`; empty and `.` segments are dropped. Nothing is resolved
/// against a file system.
///
/// # Errors
/// Refuses any path that is empty, absolute, contains a colon or control
/// character, uses `..` or `~`, names a folder or a device, or has a segment
/// Windows would store under a different name.
pub fn normalize_path(path: &str) -> Result<String, PathError> {
    if path.trim().is_empty() {
        return Err(PathError::Empty);
    }
    if path.chars().any(char::is_control) {
        return Err(PathError::Control);
    }
    if path.contains(':') {
        return Err(PathError::Colon);
    }
    let unified = path.replace('\\', "/");
    if unified.starts_with('/') {
        return Err(PathError::Absolute);
    }
    let mut segments = Vec::new();
    for segment in unified.split('/') {
        match segment {
            "" | "." => {}
            ".." => return Err(PathError::Traversal),
            _ => {
                check_segment(segment, segments.is_empty())?;
                segments.push(segment);
            }
        }
    }
    if unified.ends_with('/') || unified == "." || unified.ends_with("/.") {
        return Err(PathError::Directory);
    }
    if segments.is_empty() {
        return Err(PathError::Empty);
    }
    Ok(segments.join("/"))
}

fn check_segment(segment: &str, first: bool) -> Result<(), PathError> {
    if first && segment.starts_with('~') {
        return Err(PathError::HomeRelative);
    }
    if let Some(c) = segment.chars().find(|c| "<>\"|?*".contains(*c)) {
        return Err(PathError::ReservedCharacter(c));
    }
    if segment.ends_with('.') || segment.ends_with(' ') {
        return Err(PathError::TrailingDotOrSpace);
    }
    let stem = segment.split_once('.').map_or(segment, |(stem, _)| stem);
    if is_device_name(stem) {
        return Err(PathError::ReservedName);
    }
    Ok(())
}

/// Port numbers Windows reserves after `COM` and `LPT`, superscripts included.
const DEVICE_DIGITS: [&str; 12] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "\u{b9}", "\u{b2}", "\u{b3}",
];

fn is_device_name(stem: &str) -> bool {
    let upper = stem.trim_end().to_ascii_uppercase();
    let numbered = upper
        .strip_prefix("COM")
        .or_else(|| upper.strip_prefix("LPT"))
        .is_some_and(|n| DEVICE_DIGITS.contains(&n));
    numbered
        || matches!(
            upper.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
}
