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

/// SPICE J card fields plus the geometry tokens TIARA accepts.
///
/// Values are source tokens only. Numeric checks and rules between fields
/// belong to the mapper service.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct TiaraOptions<'a> {
    /// Standard J-card fields.
    pub options: Options<'a>,
    /// Channel width, `W`.
    pub width: Option<Token<'a>>,
    /// Channel length, `L`.
    pub length: Option<Token<'a>>,
    /// Number of fingers, `NF`.
    pub fingers: Option<Token<'a>>,
}

/// Which option names a J card may use.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialect {
    Spice,
    Tiara,
}

const UNSUPPORTED: &str = "Unsupported JFET option. Expected AREA, M, TEMP, DTEMP or IC.";
const UNSUPPORTED_TIARA: &str =
    "Unsupported JFET option. Expected AREA, M, TEMP, DTEMP, IC, W, L or NF.";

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
    read(tokens, Dialect::Spice).map(|fields| fields.options)
}

/// Read J-card options including the optional `W`, `L` and `NF`
/// assignments, preserving source ranges.
///
/// # Errors
/// Returns the field of a duplicate, unsupported or malformed assignment.
pub fn tiara_options<'a>(tokens: &[Token<'a>]) -> Result<TiaraOptions<'a>, Problem> {
    read(tokens, Dialect::Tiara)
}

fn read<'a>(tokens: &[Token<'a>], dialect: Dialect) -> Result<TiaraOptions<'a>, Problem> {
    let mut fields = tokens.iter().flat_map(parts).peekable();
    let area = fields.next_if(|t| {
        t.text.starts_with(['+', '-', '.'])
            || t.text.as_bytes().first().is_some_and(u8::is_ascii_digit)
    });
    let mut out = TiaraOptions {
        options: Options {
            area,
            ..Options::default()
        },
        ..TiaraOptions::default()
    };
    while let Some(key) = fields.next() {
        let fail = |message| Problem {
            bytes: key.bytes.clone(),
            message,
        };
        let slot = match (key.text.to_ascii_uppercase().as_str(), dialect) {
            ("AREA", _) => Some(&mut out.options.area),
            ("M", _) => Some(&mut out.options.multiplier),
            ("TEMP", _) => Some(&mut out.options.temp),
            ("DTEMP", _) => Some(&mut out.options.dtemp),
            ("W", Dialect::Tiara) => Some(&mut out.width),
            ("L", Dialect::Tiara) => Some(&mut out.length),
            ("NF", Dialect::Tiara) => Some(&mut out.fingers),
            ("IC", _) => None,
            (_, Dialect::Spice) => return Err(fail(UNSUPPORTED)),
            (_, Dialect::Tiara) => return Err(fail(UNSUPPORTED_TIARA)),
        };
        if slot
            .as_ref()
            .map_or_else(|| !out.options.initial.is_empty(), |s| s.is_some())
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
        out.options.initial.push(first);
        if let Some(comma) = fields.next_if(|t| t.text == ",") {
            out.options.initial.push(value(fields.next(), &comma)?);
        }
        if let Some(comma) = fields.next_if(|t| t.text == ",") {
            return Err(error(&comma, "Expected IC=VDS[,VGS]."));
        }
    }
    Ok(out)
}
