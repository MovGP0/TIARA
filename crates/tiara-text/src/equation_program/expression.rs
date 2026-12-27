//! Render editor markup as arithmetic and check the shape of the result.
//! No symbol lookup or evaluation takes place until the user runs the program.
use crate::equation_text::{self, EquationNode};

pub(super) fn translate(source: &str, condition: bool, periodic: bool) -> Result<String, String> {
    let parsed = equation_text::parse(source).map_err(|why| why.message)?;
    let [nodes] = parsed.lines.as_slice() else {
        return Err("An expression is required.".into());
    };
    let mut body = String::new();
    render(nodes, &mut body)?;
    tokens(&body, condition, periodic)
}

fn render(nodes: &[EquationNode], out: &mut String) -> Result<(), String> {
    for node in nodes {
        match node {
            EquationNode::Text { value } => out.push_str(value),
            EquationNode::Index { base, index } => {
                let start = out.len();
                render(base, out)?;
                render(index, out)?;
                if base.is_empty() || index.is_empty() || !identifier(&out[start..]) {
                    return Err("An index must form one Interpreter variable name.".into());
                }
            }
            EquationNode::Fraction {
                numerator,
                denominator,
            } => {
                out.push_str("((");
                render(numerator, out)?;
                out.push_str(")/(");
                render(denominator, out)?;
                out.push_str("))");
            }
            EquationNode::Exponent { base, exponent } => {
                if matches!(base.as_slice(), [EquationNode::Text { value }] if value == "e") {
                    out.push_str("Exp(");
                    render(exponent, out)?;
                    out.push(')');
                } else {
                    out.push_str("((");
                    render(base, out)?;
                    out.push_str(")^(");
                    render(exponent, out)?;
                    out.push_str("))");
                }
            }
            EquationNode::Symbol { content } => match content.as_slice() {
                [EquationNode::Text { value }] if value == "p" => out.push_str("pi"),
                [EquationNode::Text { value }]
                    if value == "°" || (value.len() == 1 && identifier(value)) =>
                {
                    out.push_str(value);
                }
                _ => {
                    return Err("Unsupported Symbol character in an Interpreter expression.".into());
                }
            },
            EquationNode::Overlay { .. } => {
                return Err(
                    "An overlaid accent has no unambiguous Interpreter variable name.".into(),
                );
            }
            EquationNode::Anchor { .. } => {
                return Err("An action link cannot be used in an Interpreter expression.".into());
            }
        }
    }
    Ok(())
}

pub(super) fn identifier(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && !matches!(
            name.to_ascii_lowercase().as_str(),
            "begin"
                | "end"
                | "if"
                | "then"
                | "else"
                | "function"
                | "while"
                | "do"
                | "and"
                | "or"
                | "draw"
                | "for"
                | "to"
                | "print"
                | "writeln"
        )
}

fn number_len(text: &str) -> Result<usize, String> {
    let mut len = text
        .bytes()
        .take_while(|b| b.is_ascii_digit() || *b == b'.')
        .count();
    if text[len..].starts_with(['e', 'E']) {
        len += 1;
        if text[len..].starts_with(['+', '-']) {
            len += 1;
        }
        len += text[len..].bytes().take_while(u8::is_ascii_digit).count();
    }
    if !text[..len].parse::<f64>().is_ok_and(f64::is_finite) {
        return Err(format!("Invalid Interpreter number '{}'.", &text[..len]));
    }
    let suffix = text[len..]
        .bytes()
        .take_while(u8::is_ascii_alphabetic)
        .count();
    if !matches!(
        text[len..len + suffix].to_ascii_lowercase().as_str(),
        "" | "meg" | "t" | "g" | "k" | "m" | "u" | "n" | "p" | "f"
    ) {
        return Err(format!("Unsupported scale '{}'.", &text[len..len + suffix]));
    }
    Ok(len + suffix)
}

// TIARA symbolic results address a voltage by node. A numeric node number
// is part of the name, never a formal function parameter.
fn voltage_node<'a>(name: &str, text: &'a str, out: &mut String) -> &'a str {
    if name != "V" {
        return text;
    }
    let Some(arguments) = text.strip_prefix('(') else {
        return text;
    };
    let len = arguments.bytes().take_while(u8::is_ascii_digit).count();
    let (number, rest) = arguments.split_at(len);
    if number.is_empty() || !rest.starts_with([',', ')']) {
        return text;
    }
    out.push('_');
    out.push_str(number);
    if rest.starts_with(',') {
        out.push('(');
    }
    &rest[1..]
}

fn tokens(mut text: &str, condition: bool, periodic: bool) -> Result<String, String> {
    let mut out = String::new();
    let mut depth = 0usize;
    let mut complete = false;
    let mut callable = false;
    while let Some(c) = text.chars().next() {
        if depth >= super::MAX_NESTING {
            return Err("Expression nesting limit exceeded.".into());
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let len = text
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
            let name = &text[..len];
            text = &text[len..];
            if condition && complete && matches!(name.to_ascii_lowercase().as_str(), "and" | "or") {
                out.push_str(name);
                complete = false;
                callable = false;
                continue;
            }
            if complete || !identifier(name) {
                return Err(format!("Unexpected Interpreter name '{name}'."));
            }
            out.push_str(if periodic && name == "T" {
                "period"
            } else {
                name
            });
            text = voltage_node(name, text, &mut out);
            if out.ends_with('(') {
                depth += 1;
                complete = false;
                callable = false;
            } else {
                complete = true;
                callable = true;
            }
        } else if (c.is_ascii_digit() || c == '.') && !complete {
            let len = number_len(text)?;
            let number = &text[..len];
            text = &text[len..];
            if let Some(after) = text.strip_prefix('°') {
                out.push_str("DegToRad(");
                out.push_str(number);
                out.push(')');
                text = after;
            } else {
                out.push_str(number);
            }
            complete = true;
            callable = false;
        } else {
            text = &text[c.len_utf8()..];
            let op = match c {
                '−' => '-',
                '×' | '·' => '*',
                '÷' => '/',
                'π' if !complete => {
                    out.push_str("pi");
                    complete = true;
                    callable = false;
                    continue;
                }
                other => other,
            };
            match op {
                ' ' | '\t' => {
                    out.push(' ');
                    continue;
                }
                '(' if !complete || callable => depth += 1,
                ')' if complete && depth > 0 => depth -= 1,
                ',' if complete && depth > 0 => (),
                '+' | '-' => (),
                '*' | '/' | '^' if complete => (),
                '<' | '>' | '=' if condition && complete => {
                    if op != '=' && (text.starts_with('=') || (op == '<' && text.starts_with('>')))
                    {
                        out.push(op);
                        out.push_str(&text[..1]);
                        text = &text[1..];
                        complete = false;
                        callable = false;
                        continue;
                    }
                }
                _ => return Err(format!("Unexpected '{c}' in Interpreter expression.")),
            }
            complete = op == ')';
            callable = false;
            out.push(op);
        }
    }
    if depth != 0 || !complete {
        return Err("Incomplete expression or unmatched parentheses.".into());
    }
    Ok(out.trim().to_owned())
}
