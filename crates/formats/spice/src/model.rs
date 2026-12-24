//! Local model cards with scalar assignments. Model families and their
//! parameter domains belong to the consumer.
use super::source::{Problem, Record, Token, parts};

#[derive(Debug)]
pub struct Declaration<'a> {
    pub name: Token<'a>,
    pub family: Token<'a>,
    pub assignments: Vec<(Token<'a>, Token<'a>)>,
}

fn error(token: &Token<'_>, message: &'static str) -> Problem {
    Problem {
        bytes: token.bytes.clone(),
        message,
    }
}

/// Read a .MODEL name family card with optional parentheses and commas.
///
/// # Errors
/// Reject malformed assignments, unmatched parentheses and stray punctuation.
pub fn parse<'a>(record: &Record<'a>) -> Result<Declaration<'a>, Problem> {
    let mut fields = record.fields.iter().flat_map(parts).peekable();
    let missing = || error(&record.head, "Expected .MODEL name family.");
    if !record.head.text.eq_ignore_ascii_case(".MODEL") {
        return Err(missing());
    }
    let name = fields.next().ok_or_else(missing)?;
    let family = fields.next().ok_or_else(missing)?;
    let open = fields.next_if(|t| t.text == "(");
    let mut assignments = Vec::new();
    loop {
        if open.is_some() && fields.next_if(|t| t.text == ")").is_some() {
            if let Some(extra) = fields.next() {
                return Err(error(&extra, "Unexpected field after model."));
            }
            break;
        }
        let Some(key) = fields.next() else {
            if let Some(start) = open {
                return Err(error(&start, "Missing closing parenthesis."));
            }
            break;
        };
        if matches!(key.text, "(" | ")" | "," | "=") || fields.next_if(|t| t.text == "=").is_none()
        {
            return Err(error(&key, "Expected model parameter assignment."));
        }
        let value = fields
            .next()
            .ok_or_else(|| error(&key, "Missing model parameter value."))?;
        if matches!(value.text, "(" | ")" | "," | "=") {
            return Err(error(&value, "Expected scalar model value."));
        }
        assignments.push((key, value));
        if let Some(comma) = fields.next_if(|t| t.text == ",")
            && fields.peek().is_none_or(|t| t.text == ")")
        {
            return Err(error(&comma, "Expected parameter after comma."));
        }
    }
    Ok(Declaration {
        name,
        family,
        assignments,
    })
}
