//! Four-terminal lossless transmission line with physical source ranges.
use super::source::{Problem, Record, Token, parts};

#[derive(Debug)]
pub struct Card<'a, 's> {
    pub terminals: &'a [Token<'s>],
    pub impedance: Token<'s>,
    pub timing: Timing<'s>,
}
#[derive(Debug)]
pub enum Timing<'s> {
    Delay(Token<'s>),
    Electrical {
        frequency: Token<'s>,
        wavelengths: Option<Token<'s>>,
    },
}
fn error(t: &Token<'_>, message: &'static str) -> Problem {
    Problem {
        bytes: t.bytes.clone(),
        message,
    }
}

/// Parse a T card with Z0 and either TD or F with optional NL.
///
/// # Errors
/// Reports the source token for malformed, ambiguous or unknown assignments.
pub fn parse<'a, 's>(record: &'a Record<'s>) -> Result<Card<'a, 's>, Problem> {
    let head = &record.head;
    if !head.text.starts_with(['T', 't']) || record.fields.len() < 4 {
        return Err(error(head, "Expected a T line with four terminals."));
    }
    let (terminals, args) = record.fields.split_at(4);
    let mut fields = args.iter().flat_map(parts).peekable();
    let (mut impedance, mut delay, mut frequency, mut wavelengths) = (None, None, None, None);
    while let Some(key) = fields.next() {
        let slot = match key.text.to_ascii_uppercase().as_str() {
            "Z0" | "ZO" => &mut impedance,
            "TD" if frequency.is_none() && wavelengths.is_none() => &mut delay,
            "F" if delay.is_none() => &mut frequency,
            "NL" if delay.is_none() => &mut wavelengths,
            "TD" | "F" | "NL" => return Err(error(&key, "Use either TD or F with optional NL.")),
            _ => return Err(error(&key, "Unsupported transmission line parameter.")),
        };
        if slot.is_some() {
            return Err(error(&key, "Duplicate transmission line parameter."));
        }
        if fields.next_if(|t| t.text == "=").is_none() {
            return Err(error(&key, "Expected parameter=value."));
        }
        *slot = Some(
            fields
                .next()
                .ok_or_else(|| error(&key, "Missing line parameter value."))?,
        );
        if let Some(comma) = fields.next_if(|t| t.text == ",")
            && fields.peek().is_none()
        {
            return Err(error(&comma, "Trailing comma on T card."));
        }
    }
    let impedance = impedance.ok_or_else(|| error(head, "Missing characteristic impedance Z0."))?;
    let timing = if let Some(token) = delay {
        Timing::Delay(token)
    } else {
        Timing::Electrical {
            frequency: frequency
                .ok_or_else(|| error(head, "Specify TD or reference frequency F."))?,
            wavelengths,
        }
    };
    Ok(Card {
        terminals,
        impedance,
        timing,
    })
}
