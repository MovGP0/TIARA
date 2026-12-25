//! Lossy transmission lines include differential LTRA `O` cards, grounded TXL `Y`
//! cards and their model declarations. Values stay uninterpreted.
use super::model::Declaration;
use super::source::{Problem, Record, Token, parts};

#[derive(Debug)]
pub enum Card<'a, 's> {
    /// `Oname p n p2 n2 model` with explicit return terminals.
    Ltra {
        terminals: &'a [Token<'s>],
        model: &'a Token<'s>,
    },
    /// `Yname p 0 p2 0 model [LEN=value]` with both returns on ground.
    Txl {
        terminals: &'a [Token<'s>],
        model: &'a Token<'s>,
        length: Option<Token<'s>>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Ltra,
    Txl,
}

#[derive(Debug)]
pub struct Model<'d, 's> {
    pub name: &'d Token<'s>,
    pub family: Family,
    pub resistance: Option<&'d Token<'s>>,
    pub inductance: Option<&'d Token<'s>>,
    pub conductance: Option<&'d Token<'s>>,
    pub capacitance: Option<&'d Token<'s>>,
    pub length: &'d Token<'s>,
}

const PUNCTUATION: [char; 4] = ['(', ')', ',', '='];

fn error(token: &Token<'_>, message: &'static str) -> Problem {
    Problem {
        bytes: token.bytes.clone(),
        message,
    }
}

fn scalar(token: &Token<'_>) -> Result<(), Problem> {
    if let Some(mark) = parts(token).find(|p| p.text.contains(PUNCTUATION)) {
        return Err(error(&mark, "Unexpected punctuation in lossy line name."));
    }
    Ok(())
}

/// Parse `Oname p n p2 n2 model` (LTRA) or `Yname p 0 p2 0 model [LEN=value]` (TXL).
///
/// # Errors
/// Reports the exact source range of punctuation in names, non-ground TXL
/// returns, malformed or duplicate LEN assignments and unexpected fields.
pub fn parse<'a, 's>(record: &'a Record<'s>) -> Result<Card<'a, 's>, Problem> {
    let head = &record.head;
    let ltra = head.text.starts_with(['O', 'o']);
    if !ltra && !head.text.starts_with(['Y', 'y']) {
        return Err(error(head, "Expected an O or Y lossy line."));
    }
    if record.fields.len() < 5 {
        return Err(error(head, "Expected four terminals and a model."));
    }
    let (names, rest) = record.fields.split_at(5);
    for token in std::iter::once(head).chain(names) {
        scalar(token)?;
    }
    let model = &names[4];
    if ltra {
        if let Some(extra) = rest.first() {
            return Err(error(extra, "Unexpected LTRA field."));
        }
        return Ok(Card::Ltra {
            terminals: &names[..4],
            model,
        });
    }
    if let Some(node) = [&names[1], &names[3]].into_iter().find(|t| t.text != "0") {
        return Err(error(node, "TXL returns must be ground node 0."));
    }
    Ok(Card::Txl {
        terminals: &names[..4],
        model,
        length: instance_length(rest)?,
    })
}

fn instance_length<'s>(fields: &[Token<'s>]) -> Result<Option<Token<'s>>, Problem> {
    let mut tokens = fields.iter().flat_map(parts).peekable();
    let Some(key) = tokens.next() else {
        return Ok(None);
    };
    if key.text.eq_ignore_ascii_case("LENGTH") {
        return Err(error(&key, "TXL instance length uses LEN."));
    }
    if !key.text.eq_ignore_ascii_case("LEN") {
        return Err(error(&key, "Expected TXL LEN=value."));
    }
    let Some(equals) = tokens.next_if(|t| t.text == "=") else {
        return Err(error(&key, "Expected LEN=value."));
    };
    let value = match tokens.next() {
        Some(value) if !value.text.contains(PUNCTUATION) => value,
        Some(value) => return Err(error(&value, "Expected scalar LEN value.")),
        None => return Err(error(&equals, "Missing LEN value.")),
    };
    if let Some(extra) = tokens.next() {
        let message = if extra.text.eq_ignore_ascii_case("LEN") {
            "Duplicate TXL LEN."
        } else {
            "Unexpected TXL field."
        };
        return Err(error(&extra, message));
    }
    Ok(Some(value))
}

/// Read `.MODEL name LTRA(R L G C LEN)` or `.MODEL name TXL(R L G C LENGTH)`.
/// R, L, G and C are optional. The family's length keyword is required.
///
/// # Errors
/// Reports the exact source range of an unknown family, punctuation in the
/// model name, the other family's length keyword, unknown or duplicate keys,
/// or the family token when the length is missing.
pub fn model<'d, 's>(declaration: &'d Declaration<'s>) -> Result<Model<'d, 's>, Problem> {
    let kind = &declaration.family;
    let family = if kind.text.eq_ignore_ascii_case("LTRA") {
        Family::Ltra
    } else if kind.text.eq_ignore_ascii_case("TXL") {
        Family::Txl
    } else {
        return Err(error(kind, "Expected LTRA or TXL model."));
    };
    scalar(&declaration.name)?;
    let (mut resistance, mut inductance, mut conductance, mut capacitance, mut length) =
        (None, None, None, None, None);
    for (key, value) in &declaration.assignments {
        let slot = match key.text.to_ascii_uppercase().as_str() {
            "R" => &mut resistance,
            "L" => &mut inductance,
            "G" => &mut conductance,
            "C" => &mut capacitance,
            "LEN" if family == Family::Txl => {
                return Err(error(key, "TXL model length uses LENGTH."));
            }
            "LENGTH" if family == Family::Ltra => {
                return Err(error(key, "LTRA model length uses LEN."));
            }
            "LEN" | "LENGTH" => &mut length,
            _ => return Err(error(key, "Unknown lossy line model parameter.")),
        };
        if slot.replace(value).is_some() {
            return Err(error(key, "Duplicate lossy line model parameter."));
        }
    }
    let missing = match family {
        Family::Ltra => "LTRA model requires LEN.",
        Family::Txl => "TXL model requires LENGTH.",
    };
    Ok(Model {
        name: &declaration.name,
        family,
        resistance,
        inductance,
        conductance,
        capacitance,
        length: length.ok_or_else(|| error(kind, missing))?,
    })
}
