//! Exam authoring for TIARA drafts. Version zero is the working circuit.
//!
//! Other versions record replacement values against stable, sheet-local IDs.
//! Each version can also carry a switch pattern for an external fault generator.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};

use serde::{Deserialize, Serialize};
use tiara_formats::numeric_format::parse_engineering_number;

use super::{Document, Id, Part, Sheet};

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exam {
    original: Version,
    // Keep entries ordered and preserve duplicates on input for validation.
    variants: Vec<(u32, Version)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    pub faults: Vec<Fault>,
    /// Switches 1 through 8 occupy bits 0 through 7. A set bit means Off.
    #[serde(rename = "offMask", default, skip_serializing_if = "all_switches_on")]
    pub off_mask: u8,
    pub answers: Vec<Answer>,
    pub hints: Vec<Hint>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "Serde passes a reference to skip_serializing_if"
)]
const fn all_switches_on(mask: &u8) -> bool {
    *mask == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fault {
    pub id: u32,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub text: String,
    pub correct: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hint {
    pub text: String,
    pub penalty: u8,
}

/// Indices are zero-based. An absent index appends to the list.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    NewVersion,
    DeleteVersion,
    /// Only the dedicated hardware command may create this action.
    #[serde(skip_deserializing)]
    MapHardware {
        mask: u8,
    },
    SetFault {
        id: u32,
        value: String,
    },
    Revert {
        id: u32,
    },
    RevertAll,
    SaveAnswer {
        index: Option<usize>,
        text: String,
        correct: bool,
    },
    DeleteAnswer {
        index: usize,
    },
    SaveHint {
        index: Option<usize>,
        insert: bool,
        text: String,
        penalty: u8,
    },
    DeleteHint {
        index: usize,
    },
}

/// Whether the author can assign a scalar fault to this part.
#[must_use]
pub fn eligible(part: &Part) -> bool {
    !part.locked && !part.hidden && nominal(part).is_some()
}

fn nominal(part: &Part) -> Option<f64> {
    if part.id == Id::none()
        || part.pins.len() != 2
        || part.catalogue.is_some()
        || part.registry.is_some()
        || part.native_linear_model.is_some()
        || part.native_digital.is_some()
        || !matches!(part.kind.as_str(), "R" | "L" | "C" | "V" | "I")
    {
        return None;
    }
    scalar(part, part.value.trim()).ok()
}

fn scalar(part: &Part, text: &str) -> Result<f64, String> {
    if text.len() > 256 || text.chars().any(char::is_whitespace) {
        return Err("Enter a single number of at most 256 bytes without spaces.".into());
    }
    let number = parse_engineering_number(text)
        .ok()
        .filter(|value| value.is_finite())
        .ok_or("Enter a finite number, optionally with a suffix such as k, m or u.")?;
    if number <= 0.0 && matches!(part.kind.as_str(), "R" | "L" | "C") {
        return Err("Resistance, inductance and capacitance must be positive.".into());
    }
    Ok(number)
}

fn check_text(text: &str, kind: &str) -> Result<(), String> {
    if text.trim().is_empty()
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
    {
        Err(format!(
            "Enter nonblank {kind} text without control characters."
        ))
    } else {
        Ok(())
    }
}

impl Exam {
    #[must_use]
    pub fn has_switch_settings(&self) -> bool {
        self.original.off_mask != 0
            || self
                .variants
                .iter()
                .any(|(_, version)| version.off_mask != 0)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.variants.is_empty() && self.original == Version::default()
    }

    /// Ordered version numbers, excluding the permanent Original.
    #[must_use]
    pub fn versions(&self) -> Vec<u32> {
        self.variants.iter().map(|(number, _)| *number).collect()
    }

    #[must_use]
    pub fn version(&self, number: u32) -> Option<&Version> {
        if number == 0 {
            return Some(&self.original);
        }
        let index = self.index(number).ok()?;
        Some(&self.variants[index].1)
    }

    fn index(&self, number: u32) -> Result<usize, String> {
        self.variants
            .binary_search_by_key(&number, |(n, _)| *n)
            .map_err(|_| format!("Exam version {number} does not exist. Select another version."))
    }

    fn create_version(&mut self) -> Result<u32, String> {
        let mut next = 1u32;
        for (number, _) in &self.variants {
            if *number != next {
                break;
            }
            next = next
                .checked_add(1)
                .ok_or("No unused exam version numbers remain.")?;
        }
        self.variants.insert(
            self.variants.partition_point(|(n, _)| *n < next),
            (next, Version::default()),
        );
        Ok(next)
    }

    fn edit(&mut self, number: u32, action: Action, document: &Document) -> Result<u32, String> {
        let index = if number == 0 {
            None
        } else {
            Some(self.index(number)?)
        };
        let version = match index {
            Some(i) => &mut self.variants[i].1,
            None => &mut self.original,
        };
        match action {
            Action::NewVersion => return self.create_version(),
            Action::DeleteVersion => {
                self.variants
                    .remove(index.ok_or("Original cannot be deleted.")?);
                return Ok(0);
            }
            Action::SetFault { .. } | Action::Revert { .. } | Action::RevertAll if number == 0 => {
                return Err("Select or create a numbered version to edit faults.".into());
            }
            Action::MapHardware { mask } => version.off_mask = mask,
            Action::SetFault { id, value } => version.set_fault(document, id, value.trim())?,
            Action::Revert { id } => {
                let i = version
                    .faults
                    .iter()
                    .position(|f| f.id == id)
                    .ok_or("The selected component has no fault in this version.")?;
                version.faults.remove(i);
            }
            Action::RevertAll => version.faults.clear(),
            Action::SaveAnswer {
                index,
                text,
                correct,
            } => {
                if correct {
                    for answer in &mut version.answers {
                        answer.correct = false;
                    }
                }
                let answer = Answer {
                    text: text.trim().to_owned(),
                    correct,
                };
                if let Some(i) = index {
                    *version
                        .answers
                        .get_mut(i)
                        .ok_or("Select an existing answer.")? = answer;
                } else {
                    version.answers.push(answer);
                }
            }
            Action::DeleteAnswer { index } => {
                if index >= version.answers.len() {
                    return Err("Select an existing answer.".into());
                }
                version.answers.remove(index);
            }
            Action::SaveHint {
                index,
                insert,
                text,
                penalty,
            } => {
                let hint = Hint {
                    text: text.trim().to_owned(),
                    penalty,
                };
                match index {
                    Some(i) if i >= version.hints.len() => {
                        return Err("Select an existing hint.".into());
                    }
                    Some(i) if insert => version.hints.insert(i, hint),
                    Some(i) => version.hints[i] = hint,
                    None => version.hints.push(hint),
                }
            }
            Action::DeleteHint { index } => {
                if index >= version.hints.len() {
                    return Err("Select an existing hint.".into());
                }
                version.hints.remove(index);
            }
        }
        Ok(number)
    }

    fn validate(&self, document: &Document) -> Result<(), String> {
        if document.native_source.is_some() && !self.is_empty() {
            return Err("Exam data requires a TIARA draft.".into());
        }
        if !self.original.faults.is_empty() {
            return Err("Original cannot contain faults.".into());
        }
        self.original.validate(document)?;
        let mut previous = 0;
        for (number, version) in &self.variants {
            if *number <= previous {
                return Err("Exam version numbers must be positive, unique and increasing.".into());
            }
            previous = *number;
            version
                .validate(document)
                .map_err(|e| format!("Exam version {number}: {e}"))?;
        }
        Ok(())
    }
}

impl Version {
    fn set_fault(&mut self, document: &Document, id: u32, text: &str) -> Result<(), String> {
        let part = document.exam_target(id)?;
        if part.locked || part.hidden {
            return Err("Unlock and reconnect the component before changing its fault.".into());
        }
        let value = scalar(part, text)?;
        if nominal(part).is_some_and(|base| (base - value).abs() == 0.0) {
            return Err("Enter a value different from the original, or revert this fault.".into());
        }
        if let Some(existing) = self.faults.iter_mut().find(|f| f.id == id) {
            text.clone_into(&mut existing.value);
        } else {
            self.faults.push(Fault {
                id,
                value: text.to_owned(),
            });
        }
        Ok(())
    }

    fn validate(&self, document: &Document) -> Result<(), String> {
        let mut targets = BTreeSet::new();
        for fault in &self.faults {
            if !targets.insert(fault.id) {
                return Err(format!("Duplicate fault for component {}.", fault.id));
            }
            scalar(document.exam_target(fault.id)?, &fault.value)?;
        }
        let mut answers = BTreeSet::new();
        let mut correct = false;
        for answer in &self.answers {
            check_text(&answer.text, "answer")?;
            if !answers.insert(answer.text.trim()) {
                return Err("Answer choices must be distinct.".into());
            }
            if answer.correct && correct {
                return Err("Only one answer can be correct.".into());
            }
            correct |= answer.correct;
        }
        let mut remaining = 100u8;
        for hint in &self.hints {
            check_text(&hint.text, "hint")?;
            remaining = remaining
                .checked_sub(hint.penalty)
                .ok_or("Total hint penalties cannot exceed 100%.")?;
        }
        Ok(())
    }
}

impl Document {
    #[must_use]
    pub fn exam(&self) -> &Exam {
        static EMPTY: LazyLock<Exam> = LazyLock::new(Exam::default);
        self.exam.as_deref().unwrap_or(&EMPTY)
    }

    // A lock or hide after fault assignment must not invalidate a saved exam.
    fn exam_target(&self, id: u32) -> Result<&Part, String> {
        let mut matches = self.parts.iter().filter(|part| part.id.number() == id);
        let part = matches
            .next()
            .ok_or_else(|| format!("Component {id} no longer exists."))?;
        if matches.next().is_some() {
            return Err(format!("Component ID {id} is ambiguous."));
        }
        if nominal(part).is_none()
            || self.native_classes.contains_key(&part.id)
            || self.macro_bodies.contains_key(&part.id)
        {
            return Err(format!(
                "Component {id} must be a two-pin draft R, L, C, V or I with a numeric value."
            ));
        }
        Ok(part)
    }

    /// Check every version against its own sheet's parts, including saved blocks.
    /// # Errors
    /// Returns the invalid authoring data or unresolved component.
    pub fn validate_exam(&self) -> Result<(), String> {
        if let Some(exam) = &self.exam {
            exam.validate(self)?;
        }
        for body in self.macro_bodies.values() {
            body.validate_exam()?;
        }
        Ok(())
    }

    /// Create an isolated test sheet. Nested blocks retain their nominal values.
    /// # Errors
    /// Fails for a missing version, invalid draft or native circuit.
    pub fn exam_preview(&self, number: u32) -> Result<Self, String> {
        if self.native_source.is_some() {
            return Err("Exam preview requires a TIARA draft.".into());
        }
        self.validate_exam()?;
        let version = self
            .exam()
            .version(number)
            .ok_or_else(|| format!("Exam version {number} does not exist."))?;
        let values: BTreeMap<_, _> = version.faults.iter().map(|f| (f.id, &f.value)).collect();
        let mut copy = self.clone();
        copy.strip_exam();
        for part in &mut copy.parts {
            if let Some(value) = values.get(&part.id.number()) {
                part.value.clone_from(value);
            }
        }
        Ok(copy)
    }

    fn strip_exam(&mut self) {
        self.exam = None;
        self.selection.clear();
        for body in self.macro_bodies.values_mut() {
            body.strip_exam();
        }
    }

    pub(super) fn prune_exam_faults(&mut self) {
        if let Some(exam) = &mut self.exam {
            let remaining: BTreeSet<_> = self.parts.iter().map(|p| p.id.number()).collect();
            for (_, version) in &mut Arc::make_mut(exam).variants {
                version.faults.retain(|f| remaining.contains(&f.id));
            }
        }
    }
}

impl Sheet {
    /// Commit one validated action to the root draft and return the selected version.
    /// # Errors
    /// Invalid actions leave the draft, undo stack and redo stack intact.
    pub fn edit_exam(&mut self, number: u32, action: Action) -> Result<u32, String> {
        if self.inside_macro() || self.document.native_source.is_some() {
            return Err("Open the top level of a TIARA draft to edit an exam.".into());
        }
        let mut next = self.document.exam().clone();
        let selected = next.edit(number, action, &self.document)?;
        next.validate(&self.document)?;
        if &next != self.document.exam() {
            self.remember();
            self.document.exam = (!next.is_empty()).then(|| Arc::new(next));
        }
        Ok(selected)
    }
}

#[cfg(test)]
mod tests;
