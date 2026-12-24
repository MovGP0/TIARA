//! Assignment tail of a four-terminal MOSFET instance. Retain physical
//! source spans, including individual initial voltages across continuations.
use super::source::{Problem, Token, parts};

#[derive(Debug, PartialEq, Eq)]
pub struct Assignment<'a> {
    pub name: Token<'a>,
    /// One scalar, or IC voltages in VDS, VGS, VBS order.
    pub values: Vec<Token<'a>>,
}

fn error(token: &Token<'_>, message: &'static str) -> Problem {
    Problem {
        bytes: token.bytes.clone(),
        message,
    }
}

/// Read the fields after the model reference. IC takes one to three
/// comma-separated voltage values. Other assignments are scalar.
///
/// # Errors
/// Return the physical location of an incomplete assignment or invalid list.
pub fn assignments<'a>(tokens: &[Token<'a>]) -> Result<Vec<Assignment<'a>>, Problem> {
    let mut fields = tokens.iter().flat_map(parts).peekable();
    let mut result = Vec::new();
    while let Some(name) = fields.next() {
        if matches!(name.text, "(" | ")" | "," | "=") || fields.next_if(|t| t.text == "=").is_none()
        {
            return Err(error(
                &name,
                "Expected MOSFET instance parameter assignment.",
            ));
        }
        let mut values = Vec::new();
        let initial = name.text.eq_ignore_ascii_case("IC");
        loop {
            let value = fields
                .next()
                .ok_or_else(|| error(&name, "Missing MOSFET instance value."))?;
            if matches!(value.text, "(" | ")" | "," | "=") {
                return Err(error(&value, "Expected a MOSFET instance value."));
            }
            values.push(value);
            if !initial {
                break;
            }
            let Some(comma) = fields.next_if(|t| t.text == ",") else {
                break;
            };
            if values.len() == 3 || fields.peek().is_none() {
                return Err(error(&comma, "Expected IC=VDS[,VGS[,VBS]]."));
            }
        }
        result.push(Assignment { name, values });
    }
    Ok(result)
}
