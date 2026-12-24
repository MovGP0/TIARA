//! Scalar assignments following the nominal value of an R, L or C card.
//! Keep physical source locations even when an assignment crosses lines.
use super::source::{Problem, Token, parts};

#[derive(Debug, PartialEq, Eq)]
pub struct Assignment<'a> {
    pub key: Token<'a>,
    pub value: Token<'a>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options<'a> {
    pub multiplier: Option<Assignment<'a>>,
    pub initial: Option<Assignment<'a>>,
    pub scale: Option<Assignment<'a>>,
    pub temp: Option<Assignment<'a>>,
    pub dtemp: Option<Assignment<'a>>,
    pub tc1: Option<Assignment<'a>>,
    pub tc2: Option<Assignment<'a>>,
}

/// Read scalar options in any order. The mapper interprets units, terminal
/// quantities and whether the device can store energy.
///
/// # Errors
/// Returns the source range of an unsupported, incomplete or duplicate field.
pub fn options<'a>(tokens: &[Token<'a>]) -> Result<Options<'a>, Problem> {
    let mut result = Options::default();
    let mut fields = tokens.iter().flat_map(parts);
    while let Some(key) = fields.next() {
        let slot = match key.text.to_ascii_uppercase().as_str() {
            "IC" => &mut result.initial,
            "M" => &mut result.multiplier,
            "SCALE" => &mut result.scale,
            "TEMP" => &mut result.temp,
            "DTEMP" => &mut result.dtemp,
            "TC1" => &mut result.tc1,
            "TC2" => &mut result.tc2,
            _ => {
                return Err(Problem {
                    bytes: key.bytes,
                    message: "Unsupported passive device option.",
                });
            }
        };
        if slot.is_some() {
            return Err(Problem {
                bytes: key.bytes,
                message: "Duplicate passive device option.",
            });
        }
        let Some(eq) = fields.next().filter(|t| t.text == "=") else {
            return Err(Problem {
                bytes: key.bytes,
                message: "Expected a passive device assignment.",
            });
        };
        let Some(value) = fields.next() else {
            return Err(Problem {
                bytes: key.bytes.start..eq.bytes.end,
                message: "Missing passive device value.",
            });
        };
        if matches!(value.text, "=" | "," | "(" | ")") {
            return Err(Problem {
                bytes: value.bytes,
                message: "Expected a scalar passive device value.",
            });
        }
        *slot = Some(Assignment { key, value });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::scan;

    #[test]
    fn local_settings_preserve_spelling_and_locations() -> Result<(), Problem> {
        let text = "Δ local\nR1 x 0 1k sCaLe=2 tC1=1m\n+ tc2=1e-6 Temp = 25 dtemp=-2\n.end";
        let deck = scan(text)?;
        let p = options(&deck.records[0].fields[3..])?;
        for (field, key, value) in [
            (p.scale, "sCaLe", "2"),
            (p.tc1, "tC1", "1m"),
            (p.tc2, "tc2", "1e-6"),
            (p.temp, "Temp", "25"),
            (p.dtemp, "dtemp", "-2"),
        ] {
            let field = field.unwrap();
            assert_eq!(&text[field.key.bytes], key);
            assert_eq!(&text[field.value.bytes], value);
        }
        Ok(())
    }

    #[test]
    fn original_assignment_tokens_survive_utf8_and_continuations() -> Result<(), Problem> {
        let text = "Δ storage\r\nL1 left 0 1m iC = -2m\r\n+ m=\r\n+ 4\r\n.end";
        let deck = scan(text)?;
        let p = options(&deck.records[0].fields[3..])?;
        let initial = p.initial.unwrap();
        let multiplier = p.multiplier.unwrap();
        for (t, want) in [
            (initial.key, "iC"),
            (initial.value, "-2m"),
            (multiplier.key, "m"),
            (multiplier.value, "4"),
        ] {
            assert_eq!(t.text, want);
            assert_eq!(&text[t.bytes], want);
        }
        Ok(())
    }
}
