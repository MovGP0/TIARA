//! Instance fields after a diode's model name, with physical source spans.
use super::source::{Problem, Token, parts};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options<'a> {
    pub temp: Option<Token<'a>>,
    pub dtemp: Option<Token<'a>>,
}

/// Read unit-area diode temperature assignments.
///
/// # Errors
/// Returns the source location of an unsupported, duplicate or incomplete option.
pub fn options<'a>(tokens: &[Token<'a>]) -> Result<Options<'a>, Problem> {
    let mut fields = tokens.iter().flat_map(parts);
    let mut result = Options::default();
    while let Some(key) = fields.next() {
        let error = |message| Problem {
            bytes: key.bytes.clone(),
            message,
        };
        let slot = match key.text.to_ascii_uppercase().as_str() {
            "TEMP" => &mut result.temp,
            "DTEMP" => &mut result.dtemp,
            _ => return Err(error("Unsupported diode option. Expected TEMP or DTEMP.")),
        };
        if slot.is_some() {
            return Err(error("Duplicate diode option."));
        }
        if fields.next().is_none_or(|t| t.text != "=") {
            return Err(error("Expected a diode option assignment."));
        }
        let value = fields
            .next()
            .ok_or_else(|| error("Missing diode option value."))?;
        if matches!(value.text, "=" | "," | "(" | ")") {
            return Err(Problem {
                bytes: value.bytes,
                message: "Expected a diode option value.",
            });
        }
        *slot = Some(value);
    }
    Ok(result)
}
