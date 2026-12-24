//! R, L and C cards with an optional nominal value, model and scalar assignments.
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
    pub tce: Option<Assignment<'a>>,
    pub length: Option<Assignment<'a>>,
    pub width: Option<Assignment<'a>>,
    pub squares: Option<Assignment<'a>>,
    pub turns: Option<Assignment<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Card<'a> {
    pub value: Option<Token<'a>>,
    pub model: Option<Token<'a>>,
    pub options: Options<'a>,
}

/// Parse fields after the two terminals, preserving authored text.
///
/// A numeric first field can be followed by a positional model name or
/// immediately by assignments (including a space before the equals sign).
///
/// # Errors
/// Returns the source range of an invalid assignment or missing value/model.
pub fn read<'a>(head: &Token<'_>, fields: &[Token<'a>]) -> Result<Card<'a>, Problem> {
    let Some((first, rest)) = fields.split_first() else {
        return Err(Problem {
            bytes: head.bytes.clone(),
            message: "Missing passive value or model.",
        });
    };
    let numeric = first.text.starts_with(['+', '-', '.'])
        || first.text.starts_with(|c: char| c.is_ascii_digit());
    let mut model = None;
    let mut tail = rest;
    if !numeric {
        model = Some(first.clone());
    } else if let Some((name, remaining)) = rest.split_first()
        && !name.text.contains('=')
        && !remaining
            .first()
            .is_some_and(|s| s.text.starts_with(|c: char| c.is_ascii_digit()))
        && !remaining.first().is_some_and(|s| s.text.starts_with('='))
    {
        model = Some(name.clone());
        tail = remaining;
    }
    Ok(Card {
        value: numeric.then(|| first.clone()),
        model,
        options: options(tail)?,
    })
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
            "TCE" => &mut result.tce,
            "L" => &mut result.length,
            "W" => &mut result.width,
            "NRS" => &mut result.squares,
            "NT" => &mut result.turns,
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
    fn positional_models_and_dimension_assignments_keep_their_source() -> Result<(), Problem> {
        let text = "Δ local\r\nR1 x 0 1k2 Film\r\n+ l = 4u W=2u\r\nC1 x 0 plate L=6u\r\nL1 x 0 4m IC = 1\r\n.end";
        let deck = scan(text)?;
        let card = |index: usize| {
            let row = &deck.records[index];
            read(&row.head, &row.fields[2..])
        };
        let r = card(0)?;
        assert_eq!(r.value.unwrap().text, "1k2");
        assert_eq!(&text[r.model.unwrap().bytes], "Film");
        assert_eq!(&text[r.options.length.unwrap().value.bytes], "4u");
        let c = card(1)?;
        assert_eq!(c.model.unwrap().text, "plate");
        assert!(c.value.is_none());
        let coil = card(2)?;
        assert_eq!(coil.options.initial.unwrap().value.text, "1");
        assert!(coil.model.is_none());
        Ok(())
    }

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
