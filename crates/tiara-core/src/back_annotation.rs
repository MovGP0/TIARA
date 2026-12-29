//! Reading back what a board layout changed.
//!
//! `Tools > PCB Tools > Backannotate...` reads a file the PCB program wrote
//! and brings its changes back to the circuit: a part renamed, a footprint
//! chosen, pins or gates swapped to make the board easier to route.
//!
//! The file is an ordinary INI, which the recovered reader gives away by
//! how it reads it - `FUN_01bb4cc0` makes a `TIniFile` over it and then:
//!
//! ```text
//! [Circuit]
//! Name=Divider            ReadString("Circuit", "Name") - which circuit
//!                         this belongs to; a different one is opened first
//! [Components]
//! R1=                     ReadSection("Components") - the parts that changed
//! C1=
//!
//! [R1]                    ReadSection(<part>) - and each key applied in turn
//! Reference=R7
//! Package=R0805
//! Pinswap=1,2
//! Gateswap=A,B
//! ```
//!
//! The four keys are the four `FUN_01bb4930` names. Of them the port can
//! act on `Reference`, because a part on the sheet has a label; the other
//! three want a footprint and a pin map that the document does not carry
//! yet, so they are read and carried rather than quietly dropped.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Read as _;
use std::path::Path;

const FILE_LIMIT: usize = 4 * 1024 * 1024;
const MODE: &str = "TIARAReferences";
const SOURCE: &str = "TIARASource";
const END: &str = "; End of TIARA references";

/// The section naming the circuit the changes belong to.
pub const CIRCUIT_SECTION: &str = "Circuit";

/// The key in it that names the circuit.
pub const NAME_KEY: &str = "Name";

/// The section listing the parts that changed.
pub const COMPONENTS_SECTION: &str = "Components";

/// What one part was changed to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    /// The part as the circuit calls it now.
    pub part: String,
    /// What it should be called instead, where the board renamed it.
    pub reference: Option<String>,
    /// The footprint the board chose for it.
    pub package: Option<String>,
    /// Pins swapped to make the board easier to route.
    pub pinswap: Option<String>,
    /// Gates swapped for the same reason.
    pub gateswap: Option<String>,
}

impl Change {
    /// Whether anything here can be brought back to the sheet.
    ///
    /// Only a rename can, until a part carries a footprint and a pin map.
    #[must_use]
    pub const fn can_be_applied(&self) -> bool {
        self.reference.is_some()
    }

    /// Whether anything here has to wait for the document to carry more.
    #[must_use]
    pub const fn waits_for_more(&self) -> bool {
        self.package.is_some() || self.pinswap.is_some() || self.gateswap.is_some()
    }
}

/// Everything one back-annotation file says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BackAnnotation {
    /// The circuit the changes belong to.
    pub circuit: String,
    /// One entry per part that changed, in the order the file lists them.
    pub changes: Vec<Change>,
    /// External files retain their original sequential interpretation.
    pub mode: ReferenceMode,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ReferenceMode {
    #[default]
    External,
    /// The desktop writer includes an identity of the source sheet.
    Board { snapshot: Option<String> },
}

/// What can go wrong reading one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The file could not be read. The text is the system's own.
    Io(String),
    /// It has no `[Circuit] Name`, so it is not one of these.
    NotABackAnnotation,
    /// A TIARA batch was incomplete or contained ambiguous instructions.
    Invalid(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(what) => write!(f, "{what}"),
            Self::Invalid(why) => write!(f, "{why}"),
            Self::NotABackAnnotation => {
                write!(f, "this is not a back-annotation file")
            }
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

/// Reads a back-annotation file.
///
/// # Errors
///
/// Fails on I/O errors, oversized files or an invalid annotation.
pub fn read(path: &Path) -> Result<BackAnnotation, Error> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(FILE_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > FILE_LIMIT {
        return Err(Error::Invalid("Back-annotation exceeds 4 MiB.".into()));
    }
    // These are written by a board program on Windows and are single-byte
    // text; Latin-1 cannot fail.
    let text: String = bytes.iter().map(|byte| char::from(*byte)).collect();
    from_text(&text)
}

/// Reads one from the text of one.
///
/// # Errors
///
/// Fails on a missing circuit, duplicate sources or an invalid TIARA batch.
pub fn from_text(text: &str) -> Result<BackAnnotation, Error> {
    let sections = sections(text);
    let circuit = sections
        .get(CIRCUIT_SECTION)
        .and_then(|keys| keys.iter().find(|(key, _)| key == NAME_KEY))
        .map(|(_, value)| value.clone())
        .ok_or(Error::NotABackAnnotation)?;

    let named: Vec<String> = sections
        .get(COMPONENTS_SECTION)
        .map_or_default(|keys| keys.iter().map(|(key, _)| key.clone()).collect());
    // A repeated source must not amplify a single large section into many
    // copies of its values or run silently after an earlier rename.
    if named.len() > 4096
        || named
            .iter()
            .map(|key| key.to_ascii_lowercase())
            .collect::<BTreeSet<_>>()
            .len()
            != named.len()
    {
        return Err(Error::Invalid(
            "Use up to 4096 unique source references.".into(),
        ));
    }

    let changes: Vec<Change> = named
        .into_iter()
        .map(|part| {
            let keys = sections.get(&part);
            let value = |wanted: &str| -> Option<String> {
                keys?
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(wanted))
                    .map(|(_, value)| value.clone())
                    .filter(|value| !value.is_empty())
            };
            Change {
                reference: value("Reference"),
                package: value("Package"),
                pinswap: value("Pinswap"),
                gateswap: value("Gateswap"),
                part,
            }
        })
        .collect();

    let circuit_keys = &sections[CIRCUIT_SECTION];
    let mode = if text.lines().any(|line| line.trim() == END)
        || circuit_keys
            .iter()
            .any(|(key, _)| key.eq_ignore_ascii_case(MODE) || key.eq_ignore_ascii_case(SOURCE))
    {
        let snapshot = circuit_keys
            .iter()
            .find(|(key, _)| key == SOURCE)
            .map(|(_, v)| v.clone());
        let batch = changes
            .iter()
            .map(|change| {
                (
                    change.part.clone(),
                    change.reference.clone().unwrap_or_default(),
                )
            })
            .collect();
        // A board export is a complete transaction. Rebuild its canonical INI
        // to catch duplicate sections, missing entries, extra keys and truncation.
        let canonical =
            references(&circuit, &batch, snapshot.as_deref()).map_err(Error::Invalid)?;
        if !canonical.lines().eq(text.lines()) {
            return Err(Error::Invalid(
                "The TIARA reference list is incomplete or invalid. Export it again.".into(),
            ));
        }
        ReferenceMode::Board { snapshot }
    } else {
        ReferenceMode::External
    };
    Ok(BackAnnotation {
        circuit,
        changes,
        mode,
    })
}

/// Encode a complete batch of reference changes in the single-byte BAN format.
///
/// # Errors
/// Rejects invalid INI fields, duplicate targets, chains and swaps.
pub fn encode_references(
    stem: &str,
    changes: &BTreeMap<String, String>,
) -> Result<Vec<u8>, String> {
    latin1(&references(stem, changes, None)?)
}

/// Bind a batch to a snapshot of the original schematic.
///
/// # Errors
/// Rejects an invalid document digest or any invalid reference batch.
pub fn encode_linked_references(
    stem: &str,
    changes: &BTreeMap<String, String>,
    snapshot: &str,
) -> Result<Vec<u8>, String> {
    latin1(&references(stem, changes, Some(snapshot))?)
}

fn latin1(text: &str) -> Result<Vec<u8>, String> {
    text.chars()
        .map(|c| {
            u8::try_from(c).map_err(|_| "Use a Latin-1 circuit name for BAN export.".to_owned())
        })
        .collect()
}

fn references(
    stem: &str,
    changes: &BTreeMap<String, String>,
    snapshot: Option<&str>,
) -> Result<String, String> {
    if stem.is_empty()
        || stem.len() > 1024
        || stem != stem.trim()
        || matches!(stem, "." | "..")
        || stem.contains(['=', '[', ']', ';', '#', '/', '\\', '"'])
        || stem.chars().any(|c| c.is_control() || u32::from(c) > 255)
    {
        return Err("Use a single Latin-1 circuit name without INI delimiters.".into());
    }
    if changes.is_empty() || changes.len() > 4096 {
        return Err("Choose between 1 and 4096 reference changes.".into());
    }
    let mut names = BTreeSet::new();
    for name in changes.keys().chain(changes.values()) {
        if name.len() > 128
            || !name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            || name.eq_ignore_ascii_case(CIRCUIT_SECTION)
            || name.eq_ignore_ascii_case(COMPONENTS_SECTION)
        {
            return Err("Use 1–128 ASCII letters, digits, underscores or hyphens, starting with a letter. Circuit and Components are reserved.".into());
        }
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(format!(
                "Reference {name} is repeated. Choose unused references without swaps or chains."
            ));
        }
    }
    let version = if snapshot.is_some() { 2 } else { 1 };
    let mut text = format!(
        "[Circuit]\r\nName={stem}\r\n{MODE}={version}\r\nCount={}\r\n",
        changes.len()
    );
    if let Some(id) = snapshot {
        if id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Invalid schematic snapshot.".into());
        }
        let _ = write!(text, "{SOURCE}={id}\r\n");
    }
    text.push_str("\r\n[Components]\r\n");
    for part in changes.keys() {
        let _ = write!(text, "{part}=\r\n");
    }
    for (part, to) in changes {
        let _ = write!(text, "\r\n[{part}]\r\nReference={to}\r\n");
    }
    let _ = write!(text, "{END}\r\n");
    Ok(text)
}

/// The sections of an INI file, each a list of key and value in order.
///
/// A list rather than a map, because `[Components]` uses its keys as a list
/// and the order it lists them in is the order the changes are applied.
fn sections(text: &str) -> BTreeMap<String, Vec<(String, String)>> {
    let mut found: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut section = String::new();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(inside) = line.strip_prefix('[').and_then(|it| it.strip_suffix(']')) {
            inside.trim().clone_into(&mut section);
            found.entry(section.clone()).or_default();
            continue;
        }
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        found
            .entry(section.clone())
            .or_default()
            .push((key.trim().to_owned(), value.trim().to_owned()));
    }
    found
}

#[cfg(test)]
#[path = "back_annotation_tests.rs"]
mod back_annotation_tests;
