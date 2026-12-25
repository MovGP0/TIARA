//! Source fields following the model name on a J card.
use super::source::{Problem, Token, parts};

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Options<'a> {
    pub area: Option<Token<'a>>,
    pub multiplier: Option<Token<'a>>,
    pub temp: Option<Token<'a>>,
    pub dtemp: Option<Token<'a>>,
    /// VDS followed by optional VGS, with physical source locations.
    pub initial: Vec<Token<'a>>,
}

fn error(token: &Token<'_>, message: &'static str) -> Problem {
    Problem {
        bytes: token.bytes.clone(),
        message,
    }
}

/// Accept one value token, reporting a missing value at `at`.
fn value<'a>(next: Option<Token<'a>>, at: &Token<'_>) -> Result<Token<'a>, Problem> {
    let v = next.ok_or_else(|| error(at, "Missing JFET option value."))?;
    if matches!(v.text, "=" | "," | "(" | ")") {
        return Err(error(&v, "Expected a JFET option value."));
    }
    Ok(v)
}

/// Read a positional area and named assignments, preserving source ranges.
/// IC takes VDS and an optional comma-separated VGS.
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
            "AREA" => Some(&mut out.area),
            "M" => Some(&mut out.multiplier),
            "TEMP" => Some(&mut out.temp),
            "DTEMP" => Some(&mut out.dtemp),
            "IC" => None,
            _ => {
                return Err(fail(
                    "Unsupported JFET option. Expected AREA, M, TEMP, DTEMP or IC.",
                ));
            }
        };
        if slot
            .as_ref()
            .map_or_else(|| !out.initial.is_empty(), |s| s.is_some())
        {
            return Err(fail("Duplicate JFET option."));
        }
        if fields.next_if(|t| t.text == "=").is_none() {
            return Err(fail("Expected JFET option assignment."));
        }
        let first = value(fields.next(), &key)?;
        if let Some(scalar) = slot {
            *scalar = Some(first);
            continue;
        }
        out.initial.push(first);
        if let Some(comma) = fields.next_if(|t| t.text == ",") {
            out.initial.push(value(fields.next(), &comma)?);
        }
        if let Some(comma) = fields.next_if(|t| t.text == ",") {
            return Err(error(&comma, "Expected IC=VDS[,VGS]."));
        }
    }
    Ok(out)
}
