//! Local finite-resistance switch cards. Branch names on W cards are
//! references rather than circuit nodes.
use super::source::{Problem, Record, Token};

#[derive(Debug)]
pub struct Card<'a, 's> {
    pub terminals: &'a [Token<'s>],
    pub sensor: Option<&'a Token<'s>>,
    pub model: &'a Token<'s>,
    pub initially_on: Option<bool>,
}

/// Read `S a b cp cn model [ON|OFF]` or `W a b Vs model [ON|OFF]`.
///
/// # Errors
/// Returns the physical field of a malformed instance.
pub fn parse<'a, 's>(record: &'a Record<'s>) -> Result<Card<'a, 's>, Problem> {
    let error = |field: &Token<'_>, message| Problem {
        bytes: field.bytes.clone(),
        message,
    };
    let (pins, index) = if record.head.text.starts_with(['S', 's']) {
        (4, 4)
    } else if record.head.text.starts_with(['W', 'w']) {
        (2, 3)
    } else {
        return Err(error(&record.head, "Expected S or W switch."));
    };
    let fields = &record.fields;
    let model = fields
        .get(index)
        .ok_or_else(|| error(&record.head, "Missing switch terminal, control or model."))?;
    let initially_on = match fields.get(index + 1) {
        None => None,
        Some(t) if t.text.eq_ignore_ascii_case("ON") => Some(true),
        Some(t) if t.text.eq_ignore_ascii_case("OFF") => Some(false),
        Some(t) => return Err(error(t, "Expected switch state ON or OFF.")),
    };
    if let Some(t) = fields.get(index + 2) {
        return Err(error(t, "Unexpected switch field."));
    }
    Ok(Card {
        terminals: &fields[..pins],
        sensor: (pins == 2).then(|| &fields[2]),
        model,
        initially_on,
    })
}
