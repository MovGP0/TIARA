//! TIARA task sets link ordered questions to saved drafts. Answer choices,
//! hints and replacement values belong to the selected circuit version.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::{Document, exam};

use crate::macro_file;
use crate::numeric_format::parse_engineering_number;

pub mod interpreter;
pub mod session;

const FORMAT: &str = "TIARA task set";
const VERSION: u32 = 1;
const UNITS: &[&str] = &["V", "A", "Ohm", "W", "Hz", "F", "H"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TaskSet {
    pub title: String,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub name: String,
    pub prompt: String,
    /// Relative to the directory containing the task set.
    pub file: String,
    /// Zero selects the original circuit. Ignored for random faults.
    pub version: u32,
    pub points: u32,
    pub advisor: bool,
    pub kind: Kind,
}

/// Numerical tolerances are percentages of the expected magnitude. For AC,
/// the same number is also the allowed phase error in degrees.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Kind {
    Choice,
    Troubleshooting {
        #[serde(default)]
        random: bool,
        #[serde(rename = "faultsEnabled", default = "default_on")]
        faults_enabled: bool,
        #[serde(default = "default_on")]
        locked: bool,
        #[serde(default)]
        editing: bool,
    },
    Dc {
        value: f64,
        unit: String,
        tolerance: f64,
    },
    Ac {
        value: f64,
        phase: f64,
        unit: String,
        tolerance: f64,
    },
}

// Earlier descriptors always presented faulted readings and disabled editing.
const fn default_on() -> bool {
    true
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Descriptor<T> {
    format: String,
    version: u32,
    set: T,
}

impl TaskSet {
    /// Encode the portable descriptor. Linked circuits remain separate files.
    /// # Errors
    /// Invalid task definitions, unsafe file names or JSON encoding failures.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.check_definitions()?;
        serde_json::to_vec_pretty(&Descriptor {
            format: FORMAT.into(),
            version: VERSION,
            set: self,
        })
        .map_err(|why| why.to_string())
    }

    /// Parse a descriptor without reading any files named by it.
    /// # Errors
    /// Unknown formats, malformed definitions or unsupported descriptor versions.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let record: Descriptor<Self> = serde_json::from_slice(bytes)
            .map_err(|why| format!("Cannot read this TIARA task set. {why}"))?;
        if record.format != FORMAT || record.version != VERSION {
            return Err("Choose a supported TIARA task set (.tiara-exam).".into());
        }
        record.set.check_definitions()?;
        Ok(record.set)
    }

    fn check_definitions(&self) -> Result<(), String> {
        if self.title.trim().is_empty() || self.title.chars().any(char::is_control) {
            return Err("Enter a title for this task set on one line.".into());
        }
        if !(1..=15).contains(&self.tasks.len()) {
            return Err("A task set needs between 1 and 15 tasks.".into());
        }
        for (index, task) in self.tasks.iter().enumerate() {
            task.check_definition()
                .map_err(|why| format!("Task {}. {why}", index + 1))?;
        }
        Ok(())
    }

    /// Read each linked draft once and return the original documents in task
    /// order, including their authoring records. The student session selects
    /// the appropriate version when projecting the task.
    /// # Errors
    /// A task, path, linked draft or answer key failed validation.
    pub fn load(&self, base: &Path) -> Result<Vec<Document>, String> {
        self.check_definitions()?;
        let mut files = BTreeMap::<PathBuf, usize>::new();
        let mut documents = Vec::<Document>::with_capacity(self.tasks.len());
        for (index, task) in self.tasks.iter().enumerate() {
            let context = |why: String| format!("Task {} ({}). {why}", index + 1, task.file);
            let path = linked_path(base, &task.file).map_err(context)?;
            let document = if let Some(previous) = files.get(&path) {
                documents[*previous].clone()
            } else {
                let draft = macro_file::read(&path).map_err(|why| context(why.to_string()))?;
                files.insert(path, index);
                draft.circuit
            };
            task.eligible_versions(&document).map_err(context)?;
            documents.push(document);
        }
        Ok(documents)
    }

    /// Validate a captured set of circuits without opening any paths again.
    /// # Errors
    /// Missing circuits, invalid definitions, missing versions or unusable keys.
    pub fn validate(&self, documents: &[Document]) -> Result<(), String> {
        self.check_definitions()?;
        if self.tasks.len() != documents.len() {
            return Err("Provide one circuit for every task in order.".into());
        }
        for (index, (task, document)) in self.tasks.iter().zip(documents).enumerate() {
            task.eligible_versions(document)
                .map_err(|why| format!("Task {} ({}). {why}", index + 1, task.file))?;
        }
        Ok(())
    }
}

fn is_valid_unit(unit: &str) -> bool {
    UNITS.contains(&unit)
}

impl Task {
    fn check_definition(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.name.chars().count() > 30
            || self.name.chars().any(char::is_control)
        {
            return Err("Enter a name of 1 to 30 characters on one line.".into());
        }
        if self.prompt.trim().is_empty()
            || self
                .prompt
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
        {
            return Err("Enter the question for the student.".into());
        }
        if !(1..=1000).contains(&self.points) {
            return Err("Assign 1 to 1000 points.".into());
        }
        relative_draft(&self.file)?;
        match &self.kind {
            Kind::Troubleshooting { random: false, .. } if self.version == 0 => {
                return Err("Choose a numbered version with at least one fault.".into());
            }
            Kind::Ac { value, phase, .. } if !phase.is_finite() || *value < 0.0 => {
                return Err("Enter a nonnegative AC amplitude and a finite phase.".into());
            }
            Kind::Dc {
                value,
                unit,
                tolerance,
            }
            | Kind::Ac {
                value,
                unit,
                tolerance,
                ..
            } => {
                if !value.is_finite() || !(0.0..=100.0).contains(tolerance) {
                    return Err("Enter a finite answer and a tolerance from 0 to 100%.".into());
                }
                if !is_valid_unit(unit) {
                    return Err(format!("Choose one of these units. {}", UNITS.join(", ")));
                }
            }
            Kind::Choice | Kind::Troubleshooting { .. } => {}
        }
        Ok(())
    }

    /// Versions a student can receive. Random tasks skip empty, ambiguous
    /// or no longer usable faults. Fixed versions remain strict.
    /// # Errors
    /// The draft is invalid, the fixed key is unusable or the pool is empty.
    pub fn eligible_versions(&self, document: &Document) -> Result<Vec<u32>, String> {
        document.validate_exam()?;
        if matches!(self.kind, Kind::Troubleshooting { random: true, .. }) {
            let mut candidates = document.exam().versions();
            candidates.retain(|number| self.check_version(document, *number).is_ok());
            if candidates.is_empty() {
                return Err("Random selection needs at least one valid numbered version with visible, uniquely named faulty parts.".into());
            }
            Ok(candidates)
        } else {
            self.check_version(document, self.version)?;
            Ok(vec![self.version])
        }
    }

    fn check_version(&self, document: &Document, number: u32) -> Result<(), String> {
        let version = document
            .exam()
            .version(number)
            .ok_or_else(|| format!("Circuit version {number} does not exist."))?;
        match self.kind {
            Kind::Choice => {
                if version.answers.len() < 2 || !version.answers.iter().any(|a| a.correct) {
                    return Err(
                        "Add at least two answers and mark one correct in Exam Manager.".into(),
                    );
                }
            }
            Kind::Troubleshooting { .. } => {
                if version.faults.is_empty() {
                    return Err("Insert at least one fault in the chosen version.".into());
                }
                for fault in &version.faults {
                    let part = document
                        .parts()
                        .iter()
                        .find(|p| p.id.number() == fault.id)
                        .ok_or("Missing fault target.")?;
                    let label = part.label.trim();
                    if !exam::eligible(part)
                        || label.is_empty()
                        || document
                            .parts()
                            .iter()
                            .any(|p| p.id != part.id && p.label.trim().eq_ignore_ascii_case(label))
                    {
                        return Err("Give each faulty part a unique label and make it visible and editable.".into());
                    }
                    // The author can change the nominal value after assigning the fault.
                    if parse_engineering_number(part.value.trim()).ok()
                        == parse_engineering_number(&fault.value).ok()
                    {
                        return Err(format!(
                            "The fault on {label} must differ from its nominal value."
                        ));
                    }
                }
            }
            Kind::Dc { .. } | Kind::Ac { .. } => {}
        }
        Ok(())
    }
}

// Validate both path syntaxes on every platform so sharing a task set cannot
// turn a local file name on one system into an absolute path on another.
fn relative_draft(file: &str) -> Result<PathBuf, String> {
    let mut path = PathBuf::new();
    for segment in file.split(['/', '\\']) {
        if segment.is_empty()
            || segment.ends_with(['.', ' '])
            || segment.contains([':', '*', '?', '"', '<', '>', '|'])
            || segment.chars().any(char::is_control)
        {
            return Err("Use a relative circuit path inside the task set folder.".into());
        }
        path.push(segment);
    }
    if !is_draft(&path) {
        return Err("Link a TIARA draft (.tsm).".into());
    }
    Ok(path)
}

fn is_draft(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(macro_file::EXTENSION))
}

/// Locate a regular draft beneath the directory containing its descriptor.
/// # Errors
/// Invalid links, missing files and links escaping the chosen folder.
pub fn linked_path(base: &Path, file: &str) -> Result<PathBuf, String> {
    let relative = relative_draft(file)?;
    let directory = base.canonicalize().map_err(|why| why.to_string())?;
    let resolved = directory
        .join(relative)
        .canonicalize()
        .map_err(|why| why.to_string())?;
    if !resolved.starts_with(&directory) || !is_draft(&resolved) || !resolved.is_file() {
        return Err("Choose a .tsm file inside the task set folder.".into());
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests;
