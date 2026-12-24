//! Instance options after the model in a bipolar Q card.
use super::source::{Problem, Token, parts};

#[derive(Debug)]
pub struct Options<'a> {
    pub area: Option<Token<'a>>,
    pub multiplier: Option<Token<'a>>,
    pub temp: Option<Token<'a>>,
    pub dtemp: Option<Token<'a>>,
    /// VBE followed by optional VCE, with physical source locations.
    pub initial: Vec<Token<'a>>,
}

fn error(token: &Token<'_>, message: &'static str) -> Problem {
    Problem {
        bytes: token.bytes.clone(),
        message,
    }
}

/// Read a positional area or named assignments.
///
/// # Errors
/// Returns the physical field of a duplicate, unsupported or malformed option.
pub fn options<'a>(tokens: &[Token<'a>]) -> Result<Options<'a>, Problem> {
    let mut fields = tokens.iter().flat_map(parts).peekable();
    let mut out = Options {
        area: None,
        multiplier: None,
        temp: None,
        dtemp: None,
        initial: Vec::new(),
    };
    let mut first = true;
    while let Some(key) = fields.next() {
        if first
            && key.text.starts_with([
                '+', '-', '.', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9',
            ])
            && fields.peek().is_none_or(|t| t.text != "=")
        {
            out.area = Some(key);
            first = false;
            continue;
        }
        first = false;
        let name = key.text.to_ascii_uppercase();
        match name.as_str() {
            "IC" if out.initial.is_empty() => (),
            "AREA" if out.area.is_none() => (),
            "M" if out.multiplier.is_none() => (),
            "TEMP" if out.temp.is_none() => (),
            "DTEMP" if out.dtemp.is_none() => (),
            "IC" | "AREA" | "M" | "TEMP" | "DTEMP" => {
                return Err(error(&key, "Duplicate bipolar option."));
            }
            _ => {
                return Err(error(
                    &key,
                    "Unsupported bipolar option. Expected AREA, M, TEMP, DTEMP or IC.",
                ));
            }
        }
        if fields.next_if(|t| t.text == "=").is_none() {
            return Err(error(&key, "Expected bipolar option assignment."));
        }
        let value = |v: Option<Token<'a>>, at: &Token<'_>| {
            let v = v.ok_or_else(|| error(at, "Missing bipolar option value."))?;
            if matches!(v.text, "=" | "," | "(" | ")") {
                return Err(error(&v, "Expected bipolar option value."));
            }
            Ok(v)
        };
        let v = value(fields.next(), &key)?;
        match name.as_str() {
            "AREA" => out.area = Some(v),
            "M" => out.multiplier = Some(v),
            "TEMP" => out.temp = Some(v),
            "DTEMP" => out.dtemp = Some(v),
            _ => {
                out.initial.push(v);
                if let Some(comma) = fields.next_if(|t| t.text == ",") {
                    out.initial.push(value(fields.next(), &comma)?);
                }
                if let Some(comma) = fields.next_if(|t| t.text == ",") {
                    return Err(error(&comma, "Expected IC=VBE[,VCE]."));
                }
            }
        }
    }
    Ok(out)
}
