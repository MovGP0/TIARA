//! Source fields following the model name on a J card.
use super::source::{Problem, Token, parts};

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Options<'a> {
    pub area: Option<Token<'a>>,
    pub multiplier: Option<Token<'a>>,
    pub temp: Option<Token<'a>>,
    pub dtemp: Option<Token<'a>>,
}

/// Read a positional area and named assignments, preserving source ranges.
///
/// # Errors
/// Returns the field of a duplicate, unsupported or malformed assignment.
pub fn options<'a>(tokens: &[Token<'a>]) -> Result<Options<'a>, Problem> {
    let mut fields = tokens.iter().flat_map(parts).peekable();
    let area = fields.next_if(|t| {
        t.text.starts_with(['+', '-', '.'])
            || t.text.as_bytes().first().is_some_and(u8::is_ascii_digit)
    });
    let mut out = Options {
        area,
        ..Options::default()
    };
    while let Some(key) = fields.next() {
        let fail = |message| Problem {
            bytes: key.bytes.clone(),
            message,
        };
        let slot = match key.text.to_ascii_uppercase().as_str() {
            "AREA" => &mut out.area,
            "M" => &mut out.multiplier,
            "TEMP" => &mut out.temp,
            "DTEMP" => &mut out.dtemp,
            _ => {
                return Err(fail(
                    "Unsupported JFET option. Expected AREA, M, TEMP or DTEMP.",
                ));
            }
        };
        if slot.is_some() {
            return Err(fail("Duplicate JFET option."));
        }
        if fields.next_if(|t| t.text == "=").is_none() {
            return Err(fail("Expected JFET option assignment."));
        }
        let value = fields
            .next()
            .ok_or_else(|| fail("Missing JFET option value."))?;
        if matches!(value.text, "=" | "," | "(" | ")") {
            return Err(Problem {
                bytes: value.bytes,
                message: "Expected a JFET option value.",
            });
        }
        *slot = Some(value);
    }
    Ok(out)
}
