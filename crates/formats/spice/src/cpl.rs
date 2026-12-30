//! Coupled transmission lines. Keep each matrix entry in source units
//! so the solver can diagnose a particular coefficient after conversion.
use super::source::{Problem, Record, Token, parts};
use std::collections::VecDeque;

#[derive(Debug)]
pub struct Card<'a, 's> {
    /// Near signals and return, then far signals and return.
    pub terminals: &'a [Token<'s>],
    pub model: &'a Token<'s>,
    /// Optional instance override for the declared length.
    pub length: Option<Token<'s>>,
}

/// The L and C vectors follow the packed upper triangle in row order.
/// An omitted R or G is represented by an empty vector.
#[derive(Debug)]
pub struct Model<'s> {
    pub name: Token<'s>,
    pub family: Token<'s>,
    pub length: Token<'s>,
    pub inductance: Vec<Token<'s>>,
    pub capacitance: Vec<Token<'s>>,
    pub resistance: Vec<Token<'s>>,
    pub conductance: Vec<Token<'s>>,
}

const MARKS: [char; 4] = ['(', ')', ',', '='];
const MAX_SIGNALS: usize = 8;
const MAX_ENTRIES: usize = MAX_SIGNALS * (MAX_SIGNALS + 1) / 2;
// Fully comma-separated and parenthesized. Count the name, family, outer
// delimiters, four separators, LENGTH=(x) and four M=(x,...,x) assignments.
const MAX_FIELDS: usize = 2 + 2 + 4 + 5 + 4 * (4 + 2 * MAX_ENTRIES - 1);

fn error(token: &Token<'_>, message: &'static str) -> Problem {
    Problem {
        bytes: token.bytes.clone(),
        message,
    }
}

/// Read a P instance with 1 to 8 signals per end and optional LEN=value.
///
/// # Errors
/// Rejects unequal port sizes, punctuation in names and invalid overrides.
pub fn parse<'a, 's>(record: &'a Record<'s>) -> Result<Card<'a, 's>, Problem> {
    let head = &record.head;
    if !head.text.starts_with(['P', 'p']) {
        return Err(error(head, "Expected a P coupled line."));
    }
    // A terminal or model can itself be called LEN. Only '=' starts an
    // assignment, and its key can be in the preceding physical field.
    let fields = &record.fields;
    let split = fields
        .iter()
        .position(|t| t.text.contains('='))
        .map_or(fields.len(), |i| {
            i.saturating_sub(usize::from(fields[i].text.starts_with('=')))
        });
    let (names, rest) = fields.split_at(split);
    for token in std::iter::once(head).chain(names) {
        if let Some(mark) = parts(token).find(|p| p.text.contains(MARKS)) {
            return Err(error(&mark, "Unexpected punctuation in coupled line name."));
        }
    }
    let Some((model, terminals)) = names.split_last() else {
        return Err(error(head, "Expected coupled line terminals and model."));
    };
    if !(4..=2 * (MAX_SIGNALS + 1)).contains(&terminals.len()) || !terminals.len().is_multiple_of(2)
    {
        return Err(error(
            head,
            "Expected two equal ports with 1 to 8 signals and a return each, then a CPL model.",
        ));
    }
    Ok(Card {
        terminals,
        model,
        length: instance_length(rest)?,
    })
}

fn instance_length<'s>(fields: &[Token<'s>]) -> Result<Option<Token<'s>>, Problem> {
    let mut tokens = fields.iter().flat_map(parts);
    let Some(key) = tokens.next() else {
        return Ok(None);
    };
    if !key.text.eq_ignore_ascii_case("LEN") {
        return Err(error(&key, "Expected CPL instance LEN=value."));
    }
    let Some(equals) = tokens.next().filter(|t| t.text == "=") else {
        return Err(error(&key, "Expected LEN=value."));
    };
    let value = tokens
        .next()
        .ok_or_else(|| error(&equals, "Missing LEN value."))?;
    if value.text.contains(MARKS) {
        return Err(error(&value, "Expected scalar LEN value."));
    }
    if let Some(extra) = tokens.next() {
        let message = if extra.text.eq_ignore_ascii_case("LEN") {
            "Duplicate CPL LEN."
        } else {
            "Unexpected CPL instance field."
        };
        return Err(error(&extra, message));
    }
    Ok(Some(value))
}

fn values<'s>(
    fields: &mut VecDeque<Token<'s>>,
    key: &Token<'_>,
    max: usize,
) -> Result<Vec<Token<'s>>, Problem> {
    let open = fields.pop_front_if(|t| t.text == "(");
    let mut entries = Vec::new();
    loop {
        if fields.get(1).is_some_and(|t| t.text == "=") {
            if entries.is_empty() {
                return Err(error(key, "Missing CPL parameter value."));
            }
            break;
        }
        let value = fields
            .pop_front()
            .ok_or_else(|| error(key, "Missing CPL parameter value."))?;
        if value.text.contains(MARKS) {
            return Err(error(&value, "Expected CPL parameter value."));
        }
        if entries.len() == max {
            return Err(error(
                &value,
                if max == 1 {
                    "Expected scalar CPL LENGTH."
                } else {
                    "Too many CPL matrix entries."
                },
            ));
        }
        entries.push(value);
        if fields.front().is_none_or(|t| t.text == ")") {
            break;
        }
        // A comma can separate coefficients or introduce the next assignment.
        if let Some(comma) = fields.pop_front_if(|t| t.text == ",")
            && fields.front().is_none_or(|t| t.text == ")")
        {
            return Err(error(&comma, "Expected CPL value after comma."));
        }
    }
    if let Some(start) = open
        && fields.pop_front_if(|t| t.text == ")").is_none()
    {
        return Err(error(&start, "Missing closing parenthesis in CPL vector."));
    }
    Ok(entries)
}

/// Read a .MODEL name CPL card with LENGTH, L, C and optional R and G.
/// The caller checks dimensions and numeric domains after interpreting units.
///
/// # Errors
/// Reports the source token of a missing, repeated or malformed assignment
/// or unmatched delimiter.
pub fn model<'s>(record: &Record<'s>) -> Result<Model<'s>, Problem> {
    let missing = || error(&record.head, "Expected .MODEL name CPL.");
    if !record.head.text.eq_ignore_ascii_case(".MODEL") {
        return Err(missing());
    }
    // Bound punctuation expansion even for a single malformed physical token.
    let mut fields: VecDeque<_> = record
        .fields
        .iter()
        .flat_map(parts)
        .take(MAX_FIELDS + 1)
        .collect();
    if let Some(extra) = fields.get(MAX_FIELDS) {
        return Err(error(extra, "Too many CPL model fields."));
    }
    let name = fields.pop_front().ok_or_else(missing)?;
    if name.text.contains(MARKS) {
        return Err(error(&name, "Expected CPL model name."));
    }
    let family = fields.pop_front().ok_or_else(missing)?;
    if !family.text.eq_ignore_ascii_case("CPL") {
        return Err(error(&family, "Expected CPL model."));
    }
    let open = fields.pop_front_if(|t| t.text == "(");
    let (mut length, mut inductance, mut capacitance, mut resistance, mut conductance) =
        (None, None, None, None, None);
    while let Some(key) = fields.pop_front_if(|t| t.text != ")") {
        let (slot, max) = match key.text.to_ascii_uppercase().as_str() {
            "LENGTH" => (&mut length, 1),
            "L" => (&mut inductance, MAX_ENTRIES),
            "C" => (&mut capacitance, MAX_ENTRIES),
            "R" => (&mut resistance, MAX_ENTRIES),
            "G" => (&mut conductance, MAX_ENTRIES),
            _ => return Err(error(&key, "Unknown CPL model parameter.")),
        };
        if slot.is_some() {
            return Err(error(&key, "Duplicate CPL model parameter."));
        }
        if fields.pop_front_if(|t| t.text == "=").is_none() {
            return Err(error(&key, "Expected CPL parameter assignment."));
        }
        *slot = Some(values(&mut fields, &key, max)?);
        if let Some(comma) = fields.pop_front_if(|t| t.text == ",")
            && fields.front().is_none_or(|t| t.text == ")")
        {
            return Err(error(&comma, "Expected CPL parameter after comma."));
        }
    }
    if let Some(start) = open
        && fields.pop_front_if(|t| t.text == ")").is_none()
    {
        return Err(error(&start, "Missing closing parenthesis in CPL model."));
    }
    if let Some(extra) = fields.front() {
        return Err(error(extra, "Unexpected field after CPL model."));
    }
    Ok(Model {
        length: length
            .and_then(|mut v| v.pop())
            .ok_or_else(|| error(&family, "CPL model requires LENGTH."))?,
        inductance: inductance.ok_or_else(|| error(&family, "CPL model requires L."))?,
        capacitance: capacitance.ok_or_else(|| error(&family, "CPL model requires C."))?,
        resistance: resistance.unwrap_or_default(),
        conductance: conductance.unwrap_or_default(),
        name,
        family,
    })
}
