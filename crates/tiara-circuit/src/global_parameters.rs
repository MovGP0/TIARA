use std::collections::{BTreeSet, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::expression;

pub const CONFIGURATION_BEGIN: &str = "@ Configuration begin";
pub const CONFIGURATION_END: &str = ".@ Configuration end";

const KNOWN_RESERVED_NAMES: [&str; 5] = ["TEMP", "TIME", "GMIN", "RNDR", "RNDC"];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlobalParameterRow {
    pub name: String,
    pub value: String,
    visible: bool,
}

impl GlobalParameterRow {
    #[must_use]
    pub fn new(name: impl Into<String>, value: impl Into<String>, visible: bool) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            visible,
        }
    }

    /// Reads the recovered third-column row flag.
    ///
    /// This is an original Rust implementation traced to Ghidra function
    /// `0x0143D610`, symbol `FUN_0143d610`.
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Writes the recovered third-column row flag.
    ///
    /// This is an original Rust implementation traced to Ghidra function
    /// `0x0143D630`, symbol `FUN_0143d630`.
    pub const fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlobalParameterValidationError {
    EmptyName { row: usize },
    EmptyValue { row: usize },
    ReservedName(String),
    DuplicateName(String),
    InvalidNameStart(String),
    InvalidNameCharacter(String),
}

impl fmt::Display for GlobalParameterValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName { row } => write!(formatter, "Parameter row {row} has no name."),
            Self::EmptyValue { row } => write!(formatter, "Parameter row {row} has no value."),
            Self::ReservedName(name) => write!(formatter, "{name} is a reserved name."),
            Self::DuplicateName(name) => write!(formatter, "{name} is used more than once."),
            Self::InvalidNameStart(name) => {
                write!(formatter, "{name} must start with an ASCII letter.")
            }
            Self::InvalidNameCharacter(name) => write!(
                formatter,
                "{name} can contain only ASCII letters, digits, and underscores."
            ),
        }
    }
}

impl std::error::Error for GlobalParameterValidationError {}

/// Validates every global-parameter name and value in row order.
///
/// This is an original Rust implementation traced to Ghidra function
/// `0x0143CA80`, symbol `FUN_0143ca80`. The caller supplies the four reserved
/// names whose original text was not recovered. The first error stops the
/// scan.
///
/// # Errors
///
/// Returns the first empty, reserved, duplicate, or malformed row error.
pub fn validate_global_parameter_rows(
    rows: &[GlobalParameterRow],
    additional_reserved_names: &[String],
) -> Result<(), GlobalParameterValidationError> {
    let mut names = HashSet::new();
    for (row_index, row) in rows.iter().enumerate() {
        let name = trim_parameter_text(&row.name);
        if name.is_empty() {
            return Err(GlobalParameterValidationError::EmptyName { row: row_index });
        }
        if trim_parameter_text(&row.value).is_empty() {
            return Err(GlobalParameterValidationError::EmptyValue { row: row_index });
        }
        let normalized_name = name.to_ascii_uppercase();
        if KNOWN_RESERVED_NAMES.contains(&normalized_name.as_str())
            || additional_reserved_names
                .iter()
                .any(|reserved| reserved.eq_ignore_ascii_case(name))
        {
            return Err(GlobalParameterValidationError::ReservedName(
                name.to_owned(),
            ));
        }
        if !names.insert(normalized_name) {
            return Err(GlobalParameterValidationError::DuplicateName(
                name.to_owned(),
            ));
        }

        let Some(first) = name.chars().next() else {
            return Err(GlobalParameterValidationError::EmptyName { row: row_index });
        };
        if !first.is_ascii_alphabetic() {
            return Err(GlobalParameterValidationError::InvalidNameStart(
                name.to_owned(),
            ));
        }
        if !name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            return Err(GlobalParameterValidationError::InvalidNameCharacter(
                name.to_owned(),
            ));
        }
    }

    Ok(())
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormattedParameterText {
    pub visible_assignments: Vec<String>,
    pub configuration_names: Vec<String>,
    all_assignments: Vec<String>,
}

impl FormattedParameterText {
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut lines = self.visible_assignments.clone();
        if !self.configuration_names.is_empty() {
            lines.push(CONFIGURATION_BEGIN.to_owned());
            lines.extend(self.configuration_names.iter().cloned());
            lines.push(CONFIGURATION_END.to_owned());
        }
        lines
    }

    #[must_use]
    pub fn all_assignments(&self) -> Vec<String> {
        self.all_assignments.clone()
    }
}

#[must_use]
pub fn format_global_parameter_text(rows: &[GlobalParameterRow]) -> FormattedParameterText {
    let mut formatted = FormattedParameterText::default();
    for row in rows {
        let assignment = format!(
            "{}={}",
            trim_parameter_text(&row.name),
            trim_parameter_text(&row.value)
        );
        formatted.all_assignments.push(assignment.clone());
        if row.is_visible() {
            formatted.visible_assignments.push(assignment);
        } else {
            formatted
                .configuration_names
                .push(trim_parameter_text(&row.name).to_owned());
        }
    }
    formatted
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionRecord {
    pub name: String,
    pub expression: String,
    pub result: Option<f64>,
}

pub trait ExpressionEvaluator {
    /// Evaluates one expression against the complete temporary symbol context.
    ///
    /// # Errors
    ///
    /// Returns the parser or evaluator error without local recovery.
    fn evaluate(&self, expression: &str, context: &[ExpressionRecord]) -> Result<f64, String>;
}

/// Builds and evaluates a temporary parameter context without committing it.
///
/// This supplies the evaluation core for Ghidra
/// function `0x0143C210`, symbol `FUN_0143c210`.
///
/// # Errors
///
/// Returns the first expression evaluator error.
pub fn evaluate_parameter_expressions(
    rows: &[GlobalParameterRow],
    auxiliary: &[ExpressionRecord],
    schematic_symbols: &[ExpressionRecord],
    evaluator: &dyn ExpressionEvaluator,
) -> Result<Vec<ExpressionRecord>, String> {
    let mut records = rows
        .iter()
        .map(|row| ExpressionRecord {
            name: trim_parameter_text(&row.name).to_owned(),
            expression: trim_parameter_text(&row.value).to_owned(),
            result: None,
        })
        .chain(auxiliary.iter().cloned())
        .chain(schematic_symbols.iter().cloned())
        .collect::<Vec<_>>();

    for index in 0..rows.len() {
        if records[index].expression.is_empty() {
            continue;
        }
        let result = evaluator.evaluate(&records[index].expression, &records)?;
        records[index].result = Some(result);
    }

    Ok(records)
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Bounds {
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        let left = self.x.min(other.x);
        let top = self.y.min(other.y);
        let right = (self.x + self.width).max(other.x + other.width);
        let bottom = (self.y + self.height).max(other.y + other.height);
        Self {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterTextObject {
    pub id: u64,
    pub object_type: u8,
    pub state: u8,
    pub lines: Vec<String>,
    pub bounds: Bounds,
}

/// Refreshes compatible parameter text objects and returns invalidation bounds.
///
/// This is an original Rust implementation traced to Ghidra function
/// `0x0143D700`, symbol `FUN_0143d700`. It selects type 8, state 2 objects,
/// skips the supplied object, preserves each configuration block, adds global
/// assignments that are not overridden there, and invalidates the union of the
/// old and new bounds.
pub fn refresh_parameter_text_objects(
    objects: &mut [ParameterTextObject],
    skipped_object: Option<u64>,
    global_assignments: &[String],
) -> Vec<Bounds> {
    let mut invalidations = Vec::new();
    for object in objects.iter_mut().filter(|object| {
        object.object_type == 8 && object.state == 2 && Some(object.id) != skipped_object
    }) {
        let old_bounds = object.bounds;
        object.lines = refresh_parameter_text_lines(&object.lines, global_assignments);
        let line_count = u16::try_from(object.lines.len()).unwrap_or(u16::MAX);
        object.bounds.height = f32::from(line_count);
        invalidations.push(old_bounds.union(object.bounds));
    }
    invalidations
}

/// Refreshes the line content shared by document annotations and the recovered
/// rectangle-based host adapter, without requiring a UI's measured bounds.
#[must_use]
pub fn refresh_parameter_text_lines(
    lines: &[String],
    global_assignments: &[String],
) -> Vec<String> {
    let configuration = configuration_lines(lines);
    let configured_names = configuration
        .iter()
        .map(|line| line.split_once('=').map_or(line.as_str(), |(name, _)| name))
        .collect::<HashSet<_>>();
    let mut refreshed = global_assignments
        .iter()
        .filter(|assignment| {
            assignment
                .split_once('=')
                .is_none_or(|(name, _)| !configured_names.contains(name))
        })
        .cloned()
        .collect::<Vec<_>>();
    if !configuration.is_empty() {
        refreshed.push(CONFIGURATION_BEGIN.to_owned());
        refreshed.extend(configuration);
        refreshed.push(CONFIGURATION_END.to_owned());
    }
    refreshed
}

/// Returns visible lines outside a complete parameter configuration block.
/// Ordinary notes do not use this interpretation.
#[must_use]
pub fn parameter_display_lines(text: &str) -> Vec<&str> {
    let lines = text.lines().collect::<Vec<_>>();
    if let Some((last, displayed)) = lines.split_last()
        && compact_configuration(last).is_some()
    {
        return displayed.to_vec();
    }
    let Some(begin) = lines.iter().position(|line| *line == CONFIGURATION_BEGIN) else {
        return lines;
    };
    let Some(end) = lines[begin + 1..]
        .iter()
        .position(|line| *line == CONFIGURATION_END)
    else {
        return lines;
    };
    lines[..begin]
        .iter()
        .chain(&lines[begin + end + 2..])
        .copied()
        .collect()
}

// Native TText stores the whole configuration in one final paragraph.
// Drafts use one line per entry between the same two sentinels.
fn compact_configuration(line: &str) -> Option<&str> {
    line.strip_prefix(CONFIGURATION_BEGIN)?
        .strip_suffix(CONFIGURATION_END)
}

pub(crate) fn is_native_parameter_text(text: &str) -> bool {
    // Mode 2 is also used for .PARAM source blocks. Only project a list
    // of named assignments, optionally followed by a configuration.
    let mut lines = text.lines().peekable();
    if lines.peek().is_none() {
        return false;
    }
    while let Some(line) = lines.next() {
        if let Some(config) = compact_configuration(line) {
            return lines.peek().is_none() && config.ends_with(',');
        }
        let Some((name, _)) = line.split_once('=') else {
            return false;
        };
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return false;
        }
    }
    true
}

/// Names suppressed on this annotation. Values in local overrides remain
/// part of the note, separate from the circuit's parameter definitions.
#[must_use]
pub fn hidden_parameter_names(text: &str) -> BTreeSet<String> {
    configuration_lines(&text.lines().map(str::to_owned).collect::<Vec<_>>())
        .iter()
        .map(|line| configuration_name(line).to_ascii_uppercase())
        .collect()
}

pub(crate) fn configuration_name(line: &str) -> &str {
    line.split_once('=').map_or(line, |(name, _)| name)
}

pub(crate) fn configuration_lines(lines: &[String]) -> Vec<String> {
    if let Some(last) = lines.last()
        && let Some(entries) = compact_configuration(last)
    {
        return entries.split_terminator(',').map(str::to_owned).collect();
    }
    let Some(begin) = lines.iter().position(|line| line == CONFIGURATION_BEGIN) else {
        return Vec::new();
    };
    let Some(relative_end) = lines[begin + 1..]
        .iter()
        .position(|line| line == CONFIGURATION_END)
    else {
        return Vec::new();
    };
    lines[begin + 1..begin + 1 + relative_end].to_vec()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeParameterObject {
    pub name: String,
    pub factor: i16,
}

/// The definitions owned by one circuit. Evaluated values and runtime context
/// remain derived state; storing these definitions does not run a solver.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GlobalParameters {
    pub rows: Vec<GlobalParameterRow>,
    pub objects: Vec<RuntimeParameterObject>,
}

impl GlobalParameters {
    /// Returns whether the document defines this case-insensitive name.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.rows
            .iter()
            .any(|row| trim_parameter_text(&row.name).eq_ignore_ascii_case(name))
    }

    #[must_use]
    #[allow(
        clippy::missing_const_for_fn,
        reason = "Vec::is_empty is not const at the workspace MSRV"
    )]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.objects.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RuntimeParameterState {
    pub objects: Vec<RuntimeParameterObject>,
    pub derived_aggregate: f64,
    pub current: Option<RuntimeParameterObject>,
}

pub fn transfer_runtime_parameter_objects(
    runtime: &mut RuntimeParameterState,
    working: &mut Vec<RuntimeParameterObject>,
    minimum_mode: bool,
) {
    runtime.objects = std::mem::take(working);
    runtime.derived_aggregate = if minimum_mode {
        runtime
            .objects
            .iter()
            .map(|object| f64::from(object.factor))
            .reduce(f64::min)
            .unwrap_or(1.0)
    } else {
        runtime
            .objects
            .iter()
            .map(|object| f64::from(object.factor))
            .product()
    };
    runtime.current = runtime.objects.first().cloned();
}

fn trim_parameter_text(value: &str) -> &str {
    value.trim_matches(|character| character < '!')
}

/// Works out the global parameters' expressions.
///
/// A parameter may be written in terms of another - `Vbias` as `Vcc/2` - so a
/// name that has no value yet is worked out from its own expression first,
/// and one that turns out to be written in terms of itself is refused rather
/// than followed round for ever.
#[derive(Debug, Clone, Copy, Default)]
pub struct Evaluator;

struct ParameterResolver<'a> {
    context: &'a [ExpressionRecord],
    scope_ends: &'a [usize],
    known: expression::Names,
    evaluating: BTreeSet<String>,
}

impl ParameterResolver<'_> {
    fn resolve(&mut self, name: &str) -> Result<Option<f64>, expression::Error> {
        let visible = self.context;
        let Some((index, record)) = visible
            .iter()
            .enumerate()
            .find(|(_, record)| record.name.eq_ignore_ascii_case(name))
        else {
            return Ok(None);
        };
        if let Some(value) = self.known.get(name) {
            return Ok(Some(*value));
        }
        if let Some(value) = record.result {
            return Ok(Some(value));
        }
        if !self.evaluating.insert(name.to_owned()) {
            return Err(expression::Error::Circular(record.name.clone()));
        }
        // An inherited expression sees only names defined in its own
        // sheet and ancestors, even if a child value is already cached.
        if let Some(&end) = self.scope_ends.iter().find(|&&end| index < end) {
            self.context = &visible[..end];
        }
        let result = expression::evaluate_resolving(&record.expression, true, &mut |name| {
            self.resolve(name)
        });
        self.context = visible;
        self.evaluating.remove(name);
        let value = result?;
        self.known.insert(name.to_owned(), value);
        Ok(Some(value))
    }
}

impl ExpressionEvaluator for Evaluator {
    fn evaluate(&self, expression: &str, context: &[ExpressionRecord]) -> Result<f64, String> {
        evaluate_scoped(expression, context, &[])
    }
}

fn evaluate_scoped(
    expression: &str,
    context: &[ExpressionRecord],
    scope_ends: &[usize],
) -> Result<f64, String> {
    let mut resolver = ParameterResolver {
        context,
        scope_ends,
        known: expression::Names::new(),
        evaluating: BTreeSet::new(),
    };
    expression::evaluate_resolving(expression, true, &mut |name| resolver.resolve(name))
        .map_err(|error| error.to_string())
}

/// A circuit's own definitions, evaluated only when a property refers to them.
#[derive(Default)]
pub(crate) struct Bindings {
    records: Vec<ExpressionRecord>,
    scope_ends: Vec<usize>,
}

impl Bindings {
    /// Resolve a declared sheet name without interpreting library text in
    /// the schematic expression language.
    pub(crate) fn resolve(&self, name: &str) -> Result<Option<f64>, expression::Error> {
        ParameterResolver {
            context: &self.records,
            scope_ends: &self.scope_ends,
            known: expression::Names::new(),
            evaluating: BTreeSet::new(),
        }
        .resolve(&name.to_ascii_lowercase())
    }

    pub(crate) fn new(rows: &[GlobalParameterRow]) -> Result<Self, GlobalParameterValidationError> {
        validate_global_parameter_rows(rows, &[])?;
        Ok(Self {
            scope_ends: vec![rows.len()],
            records: rows
                .iter()
                .map(|row| ExpressionRecord {
                    name: trim_parameter_text(&row.name).to_owned(),
                    expression: trim_parameter_text(&row.value).to_owned(),
                    result: None,
                })
                .collect(),
        })
    }

    /// Keep a child's definitions private. An ambiguous name must not
    /// change how an expression inherited from the parent is evaluated.
    pub(crate) fn with_locals(&self, rows: &[GlobalParameterRow]) -> Result<Self, String> {
        let local = Self::new(rows).map_err(|why| why.to_string())?;
        for entry in &self.records {
            if local
                .records
                .iter()
                .any(|row| row.name.eq_ignore_ascii_case(&entry.name))
            {
                return Err(format!(
                    "Block parameter {} conflicts with a parent parameter.",
                    entry.name
                ));
            }
        }
        let mut records = self.records.clone();
        records.extend(local.records);
        let mut scope_ends = self.scope_ends.clone();
        scope_ends.push(records.len());
        Ok(Self {
            records,
            scope_ends,
        })
    }

    pub(crate) fn apply_overrides(&mut self, values: &std::collections::BTreeMap<String, f64>) {
        for record in &mut self.records {
            if let Some(value) = values.get(&record.name.to_ascii_lowercase()) {
                record.result = Some(*value);
            }
        }
    }

    pub(crate) fn evaluate(&self, expression: &str) -> Result<f64, String> {
        let value = evaluate_scoped(expression, &self.records, &self.scope_ends)?;
        if value.is_finite() {
            Ok(value)
        } else {
            Err(format!("{expression:?} does not give a finite value"))
        }
    }
}

#[cfg(test)]
#[path = "global_parameters_tests.rs"]
mod global_parameters_tests;
