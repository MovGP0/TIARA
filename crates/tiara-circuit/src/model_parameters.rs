use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::ops::Range;
use std::path::Path;

use super::{
    Declaration, Declarations, DeviceModel, declarations, declarations_from, is_encrypted,
};
use crate::spice_netlist::Netlist;

/// Top-level model definitions referenced by a compiled circuit.
pub struct ModelParameters(Declarations);

/// A model parameter resolved against the circuit's captured SPICE definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundParameter {
    model: DeviceModel,
    name: String,
    value: Option<Range<usize>>,
}

impl ModelParameters {
    /// Reads the declarations in the deck and its model libraries.
    ///
    /// # Errors
    /// Refuses unreadable or encrypted model files.
    pub fn from_netlist(netlist: &Netlist) -> Result<Self, String> {
        let mut definitions = declarations_from(&netlist.lines.join("\n"));
        let mut included = BTreeSet::new();
        for line in &netlist.lines {
            let Some((directive, path)) = line.trim_start().split_once(char::is_whitespace) else {
                continue;
            };
            if !directive.eq_ignore_ascii_case(".include") {
                continue;
            }
            let path = Path::new(path.trim().trim_matches('"'));
            if !included.insert(path) {
                continue;
            }
            if is_encrypted(path) {
                return Err(format!("SPICE library {} is encrypted.", path.display()));
            }
            let library = declarations(path)
                .map_err(|why| format!("Could not read SPICE library {}: {why}", path.display()))?;
            for (name, cards) in library {
                definitions.entry(name).or_default().extend(cards);
            }
        }
        Ok(Self(definitions))
    }

    /// Resolves the model type, name, and field written in a DC command.
    ///
    /// # Errors
    /// Refuses missing, ambiguous or mismatched definitions and unknown fields.
    pub fn bind(&self, kind: &str, name: &str, parameter: &str) -> Result<BoundParameter, String> {
        let model = match self.0.get(&name.to_ascii_lowercase()).map(Vec::as_slice) {
            Some([Declaration::Device(model)]) if same_kind(kind, &model.kind) => model,
            Some([Declaration::Device(model)]) => {
                return Err(format!(
                    "Model {name} has type {}, expected {kind}.",
                    model.kind
                ));
            }
            Some([Declaration::Subcircuit(_)]) => {
                return Err(format!(
                    "{name} names a .SUBCKT instead of a .MODEL definition."
                ));
            }
            Some(_) => return Err(format!("Model {name} has ambiguous SPICE declarations.")),
            None => {
                return Err(format!(
                    "Model {name} has no SPICE declaration in this circuit."
                ));
            }
        };
        let mut captured = model.clone();
        if let Some(parameters) = model.parameters.strip_prefix('(') {
            parameters
                .strip_suffix(')')
                .ok_or_else(|| format!("Model {name} has an unclosed parameter list."))?
                .trim()
                .clone_into(&mut captured.parameters);
        }
        let field = parameter.to_ascii_uppercase();
        let field = canonical_field(&captured.kind, &field).to_owned();
        let values = assignments(&captured.parameters, &captured.kind, &field)
            .map_err(|why| format!("Model {name}: {why}"))?;
        let value = match values.as_slice() {
            [value] => Some(value.clone()),
            [] if has_default(&captured.kind, &field) => None,
            [] => {
                return Err(format!(
                    "Model {name} has no recognized parameter {parameter}."
                ));
            }
            _ => {
                return Err(format!(
                    "Model {name} declares parameter {parameter} more than once."
                ));
            }
        };
        Ok(BoundParameter {
            model: captured,
            name: field,
            value,
        })
    }
}

/// Adds complete temporary definitions ahead of the installed library includes.
/// `RSpice` selects the first definition for each name.
///
/// # Errors
/// Refuses non-finite values, conflicting definitions and repeated fields.
pub fn apply_parameter_values<'a>(
    deck: &mut Netlist,
    values: impl IntoIterator<Item = (&'a BoundParameter, f64)>,
) -> Result<(), String> {
    let mut models = BTreeMap::<String, Vec<(&BoundParameter, f64)>>::new();
    for (field, value) in values {
        let model = &field.model.name;
        if !value.is_finite() {
            return Err(format!(
                "Model {model} parameter {} must be finite.",
                field.name
            ));
        }
        let edits = models.entry(model.to_ascii_lowercase()).or_default();
        if edits
            .first()
            .is_some_and(|(other, _)| other.model != field.model)
        {
            return Err(format!(
                "Model {model} has conflicting captured definitions."
            ));
        }
        if edits.iter().any(|(other, _)| other.name == field.name) {
            return Err(format!(
                "Model {model} parameter {} was supplied twice.",
                field.name
            ));
        }
        edits.push((field, value));
    }
    let overrides = models.into_values().map(|mut edits| {
        let model = &edits[0].0.model;
        let mut parameters = model.parameters.clone();
        // Work backwards through the original text so earlier offsets stay valid.
        edits.sort_by_key(|(field, _)| {
            std::cmp::Reverse(field.value.as_ref().map(|range| range.start))
        });
        for (field, value) in edits {
            if let Some(range) = &field.value {
                parameters.replace_range(range.clone(), &value.to_string());
            } else {
                let _ = write!(parameters, " {}={value}", field.name);
            }
        }
        format!(".MODEL {} {} ({parameters})", model.name, model.kind)
    });
    deck.lines.splice(0..0, overrides);
    Ok(())
}

fn same_kind(requested: &str, actual: &str) -> bool {
    let normalized = |kind: &str| match kind.to_ascii_uppercase().as_str() {
        "RES" => "R".to_owned(),
        "CAP" => "C".to_owned(),
        "IND" => "L".to_owned(),
        name => name.to_owned(),
    };
    normalized(requested) == normalized(actual)
}

fn canonical_field<'a>(kind: &str, field: &'a str) -> &'a str {
    const DIODE_ALIASES: &[&[&str]] = &[
        &["IS", "JS"],
        &["BV", "VB", "VRB", "VAR"],
        &["IBV", "IB"],
        &["CJO", "CJ0", "CJ"],
        &["VJ", "PB"],
        &["M", "MJ"],
        &["IKF", "IK"],
        &["JSW", "ISW"],
        &["CJSW", "CJP"],
        &["PHP", "VJSW"],
        &["NBV", "NZ"],
        &["TNOM", "TREF", "T_MEASURED"],
    ];
    if kind != "D" {
        return field;
    }
    DIODE_ALIASES
        .iter()
        .find(|group| group.iter().any(|name| field.eq_ignore_ascii_case(name)))
        .map_or(field, |group| group[0])
}

fn has_default(kind: &str, field: &str) -> bool {
    let fields: &[&str] = match kind {
        "D" => &[
            "IS", "N", "RS", "BV", "IBV", "TT", "CJO", "VJ", "M", "EG", "XTI", "FC", "KF", "AF",
            "IKF", "IKR", "ISR", "NR", "JSW", "IKP", "NS", "CJSW", "PHP", "MJSW", "FCS", "NBV",
            "TNOM",
        ],
        "NPN" | "PNP" => &[
            "IS", "BF", "NF", "BR", "NR", "VAF", "VAR", "RB", "RC", "RE", "CJE", "CJC", "TF", "TR",
        ],
        "NJF" | "PJF" => &[
            "VTO", "BETA", "LAMBDA", "RD", "RS", "CGS", "CGD", "IS", "PB", "FC", "KF", "AF",
        ],
        "NMOS" | "PMOS" => &[
            "VTO", "KP", "GAMMA", "PHI", "LAMBDA", "RD", "RS", "IS", "CGSO", "CGDO", "CGBO",
        ],
        _ => &[],
    };
    fields.contains(&canonical_field(kind, field))
}

fn assignments(
    parameters: &str,
    kind: &str,
    target: &str,
) -> Result<Vec<Range<usize>>, &'static str> {
    let mut rest = parameters;
    let mut values = Vec::new();
    loop {
        rest = rest.trim_start_matches(|character: char| {
            character.is_ascii_whitespace() || character == ','
        });
        if rest.is_empty() {
            return Ok(values);
        }
        let end = rest
            .find(|character: char| {
                character.is_ascii_whitespace() || character == '=' || character == ','
            })
            .unwrap_or(rest.len());
        let (key, tail) = rest.split_at(end);
        if key.is_empty() {
            return Err("its model card contains an empty parameter name.");
        }
        let tail = tail.trim_start();
        let present =
            canonical_field(kind, key).eq_ignore_ascii_case(canonical_field(kind, target));
        let Some(value) = tail.strip_prefix('=').map(str::trim_start) else {
            if present {
                return Err("its selected model parameter has no assignment.");
            }
            rest = tail;
            continue;
        };
        let len = value_end(value)?;
        if len == 0 {
            return Err("its model card contains an empty assignment.");
        }
        let offset = parameters.len() - value.len();
        if present {
            values.push(offset..offset + len);
        }
        rest = &value[len..];
    }
}

fn value_end(value: &str) -> Result<usize, &'static str> {
    let mut closing = Vec::new();
    let mut quote = None;
    for (index, character) in value.char_indices() {
        if let Some(quoted) = quote {
            if character == quoted {
                quote = None;
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            '{' => closing.push('}'),
            '(' => closing.push(')'),
            '}' | ')' => {
                if closing.pop() != Some(character) {
                    return Err("its model parameter expression has mismatched delimiters.");
                }
            }
            ',' if closing.is_empty() => return Ok(index),
            whitespace if whitespace.is_ascii_whitespace() && closing.is_empty() => {
                return Ok(index);
            }
            _ => {}
        }
    }
    if closing.is_empty() && quote.is_none() {
        Ok(value.len())
    } else {
        Err("its model parameter expression is unclosed.")
    }
}

#[cfg(test)]
#[path = "model_parameters_tests.rs"]
mod tests;
