//! Convert the equation preview into editable scalar Interpreter source.
//! Translation has no editor state and never executes the generated program.

use crate::equation_text::MAX_SOURCE_BYTES;
use std::fmt::Write as _;

mod expression;
mod function;
#[cfg(test)]
mod tests;

const CONFIGURATION: &str = "@ Interpreter configuration";
const MAX_NESTING: usize = 24;
const MAX_TOKENS: usize = 16_384;

/// Generate source from the whole preview up to the configuration marker.
///
/// # Errors
/// Invalid input, unsupported constructs or oversized programs fail before
/// the caller replaces any existing Interpreter text.
pub fn translate(source: &str) -> Result<String, String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err("Equation source exceeds 65,536 UTF-8 bytes.".into());
    }
    let source = source.replace("\r\n", "\n").replace('\r', "\n");
    let mut rows = source
        .lines()
        .enumerate()
        .take_while(|(_, row)| !row.contains(CONFIGURATION))
        .filter(|(_, row)| !row.trim().is_empty())
        .peekable();
    let mut program = Program::default();
    while let Some((index, row)) = rows.next() {
        let line = index + 1;
        if marker(row, "<fbegin>") {
            let mut group = Vec::new();
            loop {
                let (_, part) = rows
                    .next()
                    .ok_or_else(|| diagnostic(line, "Missing <fend> after <fbegin>."))?;
                if marker(part, "<fend>") {
                    break;
                }
                if marker(part, "<fbegin>") {
                    return Err(diagnostic(line, "Unexpected nested <fbegin>."));
                }
                group.push(part);
            }
            program
                .functions
                .push_str(&function::group(&group).map_err(|why| diagnostic(line, &why))?);
            continue;
        }
        if marker(row, "<fend>") || marker(row, "<abegin>") || marker(row, "<aend>") {
            return Err(diagnostic(line, "Unexpected function marker."));
        }
        let mut logical = row.to_owned();
        while logical.ends_with(['\\', '|']) || (logical.ends_with('=') && rows.peek().is_some()) {
            let (_, next) = rows
                .next()
                .ok_or_else(|| diagnostic(line, "Missing continuation line."))?;
            if !logical.ends_with('=') {
                logical.pop();
            }
            logical.push_str(next);
        }
        program
            .add(logical.trim())
            .map_err(|why| diagnostic(line, &why))?;
    }
    program.finish()
}

fn diagnostic(line: usize, why: &str) -> String {
    format!("Equation line {line}: {why}")
}

fn marker(line: &str, tag: &str) -> bool {
    let line = line.trim();
    line == tag
        || line
            .strip_prefix(r"\d(")
            .and_then(|s| s.strip_suffix(')'))
            .is_some_and(|s| s.starts_with(tag))
}

#[derive(Default)]
struct Program {
    functions: String,
    statements: String,
    last: Option<String>,
}

impl Program {
    fn add(&mut self, line: &str) -> Result<(), String> {
        if line.contains("Time shift:") {
            return Err("Time shift requires an Interpreter plot configuration.".into());
        }
        let Some((lhs, rhs)) = line
            .split_once('=')
            .filter(|(_, rhs)| !rhs.trim().is_empty())
        else {
            let body = expression::translate(line.strip_suffix('=').unwrap_or(line), false, false)?;
            writeln!(self.statements, "  {body} =").unwrap_or_default();
            self.last = None;
            return Ok(());
        };
        let name = expression::translate(lhs.trim(), false, false)?;
        let value = expression::translate(rhs.trim(), false, false)?;
        if expression::identifier(&name) {
            writeln!(self.statements, "  {name} := {value};").unwrap_or_default();
            self.last = Some(name);
        } else {
            let function = function::signature(&name)?;
            writeln!(
                self.functions,
                "Function {name};\nBegin\n  {function} := {value};\nEnd;"
            )
            .unwrap_or_default();
        }
        Ok(())
    }

    fn finish(mut self) -> Result<String, String> {
        if let Some(name) = self.last {
            writeln!(self.statements, "  {name} =").unwrap_or_default();
        }
        if !self.statements.is_empty() {
            self.functions.push_str("Begin\n");
            self.functions.push_str(&self.statements);
            self.functions.push_str("End;");
        }
        let mut output = String::new();
        for line in self.functions.lines() {
            wrap(&mut output, line);
        }
        if output.len() > MAX_SOURCE_BYTES {
            return Err("The generated Interpreter program exceeds 65,536 UTF-8 bytes.".into());
        }
        if token_count(&output) > MAX_TOKENS {
            return Err("The generated Interpreter program exceeds the token limit.".into());
        }
        Ok(output)
    }
}

// Only the ASCII subset emitted above can reach this point. Include statement
// separators and line breaks in the same budget as the scalar interpreter.
fn token_count(text: &str) -> usize {
    let mut bytes = text.bytes().peekable();
    let mut count = 0;
    while let Some(first) = bytes.next() {
        if first == b' ' {
            continue;
        }
        count += 1;
        if first.is_ascii_alphabetic() || first == b'_' {
            while bytes
                .next_if(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .is_some()
            {}
        } else if first.is_ascii_digit() || first == b'.' {
            while let Some(part) = bytes.next_if(|b| b.is_ascii_alphanumeric() || *b == b'.') {
                if matches!(part, b'E' | b'e') {
                    bytes.next_if(|b| matches!(b, b'+' | b'-'));
                }
            }
        } else if matches!(first, b':' | b'<' | b'>') {
            bytes.next_if(|b| *b == b'=' || (first == b'<' && *b == b'>'));
        }
    }
    count
}

// Prefer 500 characters and advance to the next plus or minus, skipping
// the sign of a scientific exponent. Rendered tokens are ASCII.
fn wrap(out: &mut String, mut line: &str) {
    while !line.is_empty() {
        let split = line
            .bytes()
            .enumerate()
            .skip(499)
            .find(|(i, b)| {
                matches!(b, b'+' | b'-') && !matches!(line.as_bytes()[i - 1], b'e' | b'E')
            })
            .map_or(line.len(), |(i, _)| i + 1);
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&line[..split]);
        line = &line[split..];
    }
}
