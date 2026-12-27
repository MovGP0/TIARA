//! Translate typed editor nodes into the legacy worksheet expression notation.

use crate::equation_text::EquationNode;
use std::collections::BTreeSet;

type Names<'a> = BTreeSet<&'a str>;
const DEGREES: &str = "{0:deg}NAME";

pub(super) fn convert(nodes: &[EquationNode], symbols: &Names<'_>) -> Result<String, String> {
    render(nodes, symbols, true)
}

fn render(
    nodes: &[EquationNode],
    symbols: &Names<'_>,
    assignment_allowed: bool,
) -> Result<String, String> {
    let mut expression = Expression {
        assignment_allowed,
        ..Expression::default()
    };
    for node in nodes {
        match node {
            EquationNode::Text { value } => expression.text(value, symbols)?,
            EquationNode::Fraction {
                numerator,
                denominator,
            } => {
                expression.pair(numerator, '/', denominator, symbols)?;
            }
            EquationNode::Exponent { base, exponent } => {
                expression.pair(base, '^', exponent, symbols)?;
            }
            EquationNode::Index { base, index } => {
                expression.operand(&indexed(literal(base)?, literal(index)?)?)?;
            }
            EquationNode::Symbol { content } => match literal(content)? {
                "°" => expression.degrees()?,
                value => {
                    let letter = match value {
                        "e" | "E" => "F",
                        "f" => "P",
                        _ if value.len() == 1 && valid_name(value) => value,
                        _ => return Err(format!("Unsupported Symbol code {value}.")),
                    };
                    expression.operand(&format!("{{0:\\{letter}}}NAME"))?;
                }
            },
            EquationNode::Overlay { .. } => return Err("Unsupported equation overlay.".into()),
            EquationNode::Anchor { .. } => {
                return Err("Links cannot be exported as equations.".into());
            }
        }
    }
    if !expression.complete || expression.depth != 0 {
        return Err("Incomplete equation or unbalanced parentheses.".into());
    }
    Ok(expression.output)
}

fn literal(nodes: &[EquationNode]) -> Result<&str, String> {
    match nodes {
        [EquationNode::Text { value }] => Ok(value),
        _ => Err("Expected a single, plain index or symbol.".into()),
    }
}

fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn indexed(base: &str, index: &str) -> Result<String, String> {
    if !valid_name(base)
        || index.is_empty()
        || !index
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return Err(format!("Invalid indexed name {base}, {index}."));
    }
    if index.bytes().all(|c| c.is_ascii_digit()) {
        Ok(format!("{{0:{base}}}NAME[{index}"))
    } else {
        Ok(format!("{{0:{base}{index}}}NAME"))
    }
}

pub(super) fn circuit_name(name: &str) -> Result<String, String> {
    if !valid_name(name) {
        return Err(format!("Invalid MathCad symbol name {name}."));
    }
    if name.len() == 1 {
        Ok(format!("{{0:{name}}}NAME"))
    } else {
        indexed(&name[..1], &name[1..])
    }
}

pub(super) fn number(value: &str) -> Result<String, String> {
    if !value.parse::<f64>().is_ok_and(f64::is_finite) {
        return Err(format!("Expected a finite decimal value, got {value}."));
    }
    Ok(value.split_once(['E', 'e']).map_or_else(
        || value.to_owned(),
        |(coefficient, exponent)| format!("{coefficient}*(10)^({exponent})"),
    ))
}

#[derive(Default)]
struct Expression {
    output: String,
    depth: usize,
    complete: bool,
    assignment_allowed: bool,
}

impl Expression {
    fn operand(&mut self, value: &str) -> Result<(), String> {
        if self.complete {
            return Err("Adjacent terms need an explicit operator.".into());
        }
        self.output.push_str(value);
        self.complete = true;
        Ok(())
    }

    fn pair(
        &mut self,
        left: &[EquationNode],
        op: char,
        right: &[EquationNode],
        symbols: &Names<'_>,
    ) -> Result<(), String> {
        let left = render(left, symbols, false)?;
        let right = render(right, symbols, false)?;
        self.operand(&format!("({left}){op}({right})"))
    }

    fn degrees(&mut self) -> Result<(), String> {
        if !self.complete {
            return Err("A degree mark needs a preceding value.".into());
        }
        self.output.push('*');
        self.output.push_str(DEGREES);
        Ok(())
    }

    fn text(&mut self, mut value: &str, symbols: &Names<'_>) -> Result<(), String> {
        while let Some(c) = value.chars().next() {
            if c.is_ascii_alphabetic() {
                let end = value
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count();
                let name = &value[..end];
                value = &value[end..];
                if symbols.contains(name) {
                    self.operand(&circuit_name(name)?)?;
                } else if name == "DegToRad" {
                    self.operand(DEGREES)?;
                    self.operator('*')?;
                } else if name == "Abs" && value.trim_start().starts_with('(') {
                    self.operand("|")?;
                } else {
                    self.operand(&format!("{{0:{name}}}NAME"))?;
                }
            } else if c.is_ascii_digit() || c == '.' {
                let end = numeric_length(value);
                self.operand(&number(&value[..end])?)?;
                value = &value[end..];
            } else {
                value = &value[c.len_utf8()..];
                match c {
                    ' ' | '\t' => (),
                    '°' => self.degrees()?,
                    '×' | '·' => self.operator('*')?,
                    '−' => self.operator('-')?,
                    _ => self.operator(c)?,
                }
            }
        }
        Ok(())
    }

    fn operator(&mut self, op: char) -> Result<(), String> {
        match op {
            '(' => self.depth += 1,
            ')' if self.depth > 0 && self.complete => self.depth -= 1,
            '=' if self.depth == 0 && self.complete && self.assignment_allowed => {
                self.assignment_allowed = false;
            }
            ',' if self.depth > 0 && self.complete => (),
            '+' | '-' => (),
            '*' | '/' | '^' if self.complete => (),
            _ => return Err(format!("Unexpected character or operator {op:?}.")),
        }
        self.output.push(if op == '=' { ':' } else { op });
        self.complete = op == ')';
        Ok(())
    }
}

fn numeric_length(value: &str) -> usize {
    let mut len = value
        .bytes()
        .take_while(|b| b.is_ascii_digit() || *b == b'.')
        .count();
    if value[len..].starts_with(['e', 'E']) {
        len += 1;
        if value[len..].starts_with(['+', '-']) {
            len += 1;
        }
        len += value[len..].bytes().take_while(u8::is_ascii_digit).count();
    }
    len
}
