//! K cards reference winding names, never node numbers.
use super::source::{Problem, Record, Token, parts};

#[derive(Debug)]
pub struct Card<'s> {
    pub windings: Vec<Token<'s>>,
    pub coefficient: Token<'s>,
}

/// Parse a linear K declaration with space or comma separated fields.
///
/// # Errors
/// Returns the physical source range for a missing or malformed field.
pub fn parse<'s>(record: &Record<'s>) -> Result<Card<'s>, Problem> {
    let bad = |token: &Token<'_>, message| Problem {
        bytes: token.bytes.clone(),
        message,
    };
    if !record.head.text.starts_with(['K', 'k']) {
        return Err(bad(&record.head, "Expected K coupling."));
    }
    let mut windings = Vec::new();
    let mut comma = None;
    for token in record.fields.iter().flat_map(parts) {
        if token.text == "," {
            if windings.is_empty() || comma.is_some() {
                return Err(bad(&token, "Missing coupling field."));
            }
            comma = Some(token);
        } else {
            comma = None;
            windings.push(token);
        }
    }
    if let Some(t) = comma {
        return Err(bad(&t, "Trailing comma on K card."));
    }
    let missing = || {
        bad(
            &record.head,
            "Expected two or more windings and one coefficient.",
        )
    };
    let coefficient = windings.pop().ok_or_else(missing)?;
    if windings.len() < 2 {
        return Err(missing());
    }
    Ok(Card {
        windings,
        coefficient,
    })
}
