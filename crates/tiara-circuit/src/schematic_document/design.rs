//! Explicit Design Tool runs. Procedures never execute on load or during analysis.
use super::{
    Document, Part, Sheet,
    values::{SignalInput, SignalInputs},
};
use crate::{
    expression,
    schematic_file::{self, NativeLinearModel},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tiara_formats::numeric_format::{
    NumericalFormat, format_display_value, parse_engineering_number,
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DesignProcedure {
    pub title: String,
    pub inputs: Vec<DesignInput>,
    pub code: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DesignInput {
    pub name: String,
    pub value: String,
    pub min: String,
    pub max: String,
}

#[derive(Debug, Serialize)]
pub struct DesignPreview {
    pub changes: Vec<DesignChange>,
    pub code: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignChange {
    pub label: String,
    pub previous: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_previous: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_value: Option<String>,
}

impl DesignChange {
    fn new(part: &Part, previous: String, format: Option<NumericalFormat>) -> Self {
        let display = |raw: &str| {
            format.and_then(|f| {
                parse_engineering_number(raw)
                    .ok()
                    .map(|value| f.real(value))
            })
        };
        Self {
            label: part.label.clone(),
            display_previous: display(&previous),
            display_value: display(&part.value),
            previous,
            value: part.value.clone(),
        }
    }
}

impl Document {
    /// Whether this draft requires a reader that retains Design Tool procedures.
    #[must_use]
    pub const fn has_draft_design(&self) -> bool {
        self.draft_design.is_some()
    }

    /// # Errors
    /// Names unsupported or ambiguous native records without modifying the circuit.
    pub fn design_procedure(&self) -> Result<Option<DesignProcedure>, String> {
        if self.native_source().is_some() {
            schematic_file::read_design(self)
        } else {
            Ok(self.draft_design.as_deref().cloned())
        }
    }
}

impl Sheet {
    /// Save a procedure and optionally run it. Use a candidate sheet to preview.
    /// No intermediate assignment or procedure change enters undo history.
    ///
    /// # Errors
    /// Rejects invalid inputs, unsafe targets and lossy native writes atomically.
    pub fn apply_design(
        &mut self,
        procedure: DesignProcedure,
        run: bool,
    ) -> Result<DesignPreview, String> {
        self.apply_design_formatted(procedure, run, None)
    }

    /// Run with optional number formatting for annotations and preview text only.
    ///
    /// # Errors
    /// Rejects invalid inputs, unsafe targets and lossy native writes atomically.
    pub fn apply_design_formatted(
        &mut self,
        mut procedure: DesignProcedure,
        run: bool,
        format: Option<NumericalFormat>,
    ) -> Result<DesignPreview, String> {
        let mut next = self.document.clone();
        let mut environment = Environment::new(&next, &procedure)?;
        let mut changes = Vec::new();
        if run {
            let code = environment.execute(&procedure.code, &mut next.parts, format)?;
            for (index, previous) in environment.original {
                changes.push(DesignChange::new(&next.parts[index], previous, format));
            }
            if changes.is_empty() {
                return Err(
                    "The procedure must assign a value to at least one component, e.g. R2:=2k."
                        .into(),
                );
            }
            procedure.code = code;
        }
        let code = procedure.code.clone();
        if next.native_source().is_some() {
            schematic_file::write_design(&mut next, &procedure)?;
        } else {
            next.draft_design = (procedure != DesignProcedure::default()).then(|| procedure.into());
        }
        if !self.document.same_contents(&next) {
            self.accept_edit(next);
        }
        Ok(DesignPreview { changes, code })
    }

    /// Apply successful top-level Interpreter assignments as a single undoable edit.
    /// Keys are lowercase names. Locals and circuit properties are not write targets.
    ///
    /// # Errors
    /// Refuses the entire edit for ambiguous, unavailable or unsafe component values.
    pub fn apply_interpreter_values(
        &mut self,
        assignments: &BTreeMap<String, (f64, f64)>,
    ) -> Result<Vec<DesignChange>, String> {
        let environment = Environment::new(&self.document, &DesignProcedure::default())?;
        let mut next = None;
        let mut changes = Vec::new();
        for (name, &(real, imaginary)) in assignments {
            let Some((index, previous)) = environment.target(name, &self.document.parts, real)?
            else {
                continue;
            };
            if imaginary != 0.0 {
                return Err(format!("{name}: component value must be real."));
            }
            // Preserve the saved spelling (e.g. 1k) when the raw value is identical.
            if previous.to_bits() == real.to_bits() {
                continue;
            }
            let document = next.get_or_insert_with(|| self.document.clone());
            let part = &mut document.parts[index];
            let old = std::mem::replace(&mut part.value, real.to_string());
            changes.push(DesignChange::new(part, old, None));
        }
        if let Some(document) = next {
            self.accept_edit(document);
        }
        Ok(changes)
    }
}

fn identifier(text: &str) -> Result<String, String> {
    let name = text.trim();
    if name.is_empty()
        || name.len() > 128
        || name.starts_with(|c: char| c.is_ascii_digit())
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(format!(
            "Invalid design name '{name}'. Use letters, digits and underscores."
        ));
    }
    Ok(name.to_ascii_lowercase())
}

#[derive(Default)]
struct Environment {
    values: BTreeMap<String, Result<f64, String>>,
    components: BTreeMap<String, Option<usize>>,
    original: BTreeMap<usize, String>,
    locals: std::collections::BTreeSet<String>,
}

impl Environment {
    fn new(sheet: &Document, procedure: &DesignProcedure) -> Result<Self, String> {
        if procedure.code.len() > 65536
            || procedure.title.len() > 1024
            || procedure.inputs.len() > 256
        {
            return Err("Design exceeds 64 KiB of code, 1024 title bytes or 256 inputs.".into());
        }
        let mut env = Self::default();
        for (index, part) in sheet.parts.iter().enumerate() {
            let name = part
                .label
                .split([',', '='])
                .next()
                .unwrap_or_default()
                .trim();
            env.components
                .entry(name.to_lowercase())
                .and_modify(|slot| *slot = None)
                .or_insert(Some(index));
        }
        for (name, input) in SignalInputs::from_document(sheet).entries() {
            let value = match input {
                SignalInput::Scalar { bits, .. } => Ok(f64::from_bits(*bits)),
                SignalInput::Unavailable(why) => Err(why.clone()),
                _ => Err("expected a scalar component value".into()),
            };
            env.values
                .entry(name.to_lowercase())
                .and_modify(|slot| *slot = Err("ambiguous circuit name".into()))
                .or_insert(value);
        }
        for input in &procedure.inputs {
            let key = identifier(&input.name)?;
            if env.values.contains_key(&key) || env.components.contains_key(&key) {
                return Err(format!("Duplicate input or circuit name '{}'.", input.name));
            }
            let value = env
                .evaluate(&input.value)
                .map_err(|why| format!("{} value: {why}", input.name))?;
            env.values.insert(key, Ok(value));
        }
        for input in &procedure.inputs {
            env.check_bounds(input)?;
        }
        Ok(env)
    }

    fn evaluate(&self, text: &str) -> Result<f64, String> {
        expression::design_value(text, &mut |key| {
            if self.components.get(key) == Some(&None) {
                return Err(expression::Error::Unknown(format!(
                    "{key} (ambiguous label)"
                )));
            }
            self.values
                .get(key)
                .cloned()
                .transpose()
                .map_err(|why| expression::Error::Unknown(format!("{key} ({why})")))
        })
        .map_err(|why| why.to_string())
    }

    fn check_bounds(&self, input: &DesignInput) -> Result<(), String> {
        let value = self.evaluate(&input.name)?;
        for (field, raw, minimum) in [
            ("minimum", &input.min, true),
            ("maximum", &input.max, false),
        ] {
            if raw.trim().is_empty() {
                continue;
            }
            let limit = self
                .evaluate(raw)
                .map_err(|why| format!("{} {field}: {why}", input.name))?;
            if (minimum && value < limit) || (!minimum && value > limit) {
                return Err(format!(
                    "{} = {value} violates its {field} of {limit}.",
                    input.name
                ));
            }
        }
        Ok(())
    }

    fn target(
        &self,
        key: &str,
        parts: &[Part],
        value: f64,
    ) -> Result<Option<(usize, f64)>, String> {
        let Some(slot) = self.components.get(key) else {
            return Ok(None);
        };
        let index = slot.ok_or_else(|| format!("Ambiguous component '{key}'."))?;
        let part = &parts[index];
        check_target(part, value).map_err(|why| format!("{}: {why}", part.label))?;
        let previous = self
            .values
            .get(key)
            .ok_or_else(|| format!("{}: no scalar component value.", part.label))?
            .as_ref()
            .map_err(|why| format!("{}: {why}", part.label))?;
        Ok(Some((index, *previous)))
    }

    fn execute(
        &mut self,
        code: &str,
        parts: &mut [Part],
        format: Option<NumericalFormat>,
    ) -> Result<String, String> {
        let mut result = Vec::new();
        for (index, line) in code.split('\n').enumerate() {
            let text = line.trim_end_matches('\r');
            let statement = text.trim().trim_end_matches(';').trim_end();
            if statement.is_empty() || statement.starts_with("//") {
                result.push(text.to_owned());
                continue;
            }
            let output = self
                .statement(statement, parts, format)
                .map_err(|why| format!("Line {}: {why}", index + 1))?;
            result.push(output.unwrap_or_else(|| text.to_owned()));
        }
        Ok(result.join("\n"))
    }

    fn statement(
        &mut self,
        text: &str,
        parts: &mut [Part],
        format: Option<NumericalFormat>,
    ) -> Result<Option<String>, String> {
        if let Some((name, expr)) = text.split_once(":=") {
            let key = identifier(name)?;
            let value = self.evaluate(expr)?;
            if let Some((index, _)) = self.target(&key, parts, value)? {
                let part = &mut parts[index];
                self.original
                    .entry(index)
                    .or_insert_with(|| part.value.clone());
                part.value = value.to_string();
            } else if self.values.contains_key(&key) && !self.locals.contains(&key) {
                return Err(format!(
                    "'{name}' is a read-only input or circuit property."
                ));
            } else {
                self.locals.insert(key.clone());
            }
            self.values.insert(key, Ok(value));
            return Ok(None);
        }
        // A saved display line is a request to print the current result.
        if let Some((name, rhs)) = text.split_once('=') {
            let rhs = rhs.trim();
            if rhs.is_empty() || (rhs.starts_with('[') && rhs.ends_with(']')) {
                identifier(name)?;
                let value = self.evaluate(name)?;
                let rendered =
                    format.map_or_else(|| format_display_value(value, 7), |f| f.real(value));
                return Ok(Some(format!("{}=[{rendered}]", name.trim())));
            }
        }
        Err("Unsupported Design Tool statement. Use one name:=expression or name= per line.".into())
    }
}

fn check_target(part: &Part, value: f64) -> Result<(), &'static str> {
    if !value.is_finite() {
        return Err("component value must be finite");
    }
    if part.locked || part.hidden {
        return Err("hidden or locked component");
    }
    let passive = match &part.native_linear_model {
        Some(Ok(NativeLinearModel::Passive(_))) => true,
        Some(Ok(NativeLinearModel::DcSource(_))) => false,
        Some(_) => return Err("only scalar passives and DC sources can be edited"),
        None => part.registry.is_some() || matches!(part.kind.as_str(), "R" | "L" | "C"),
    };
    if !parse_engineering_number(&part.value).is_ok_and(f64::is_finite) {
        return Err("cannot replace a waveform or expression-backed component");
    }
    if passive && value <= 0.0 {
        return Err("passive value must be positive");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
