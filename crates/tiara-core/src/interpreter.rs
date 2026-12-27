//! Scalar IPR execution. Each run starts with a fresh symbol table and only
//! returns output if the whole program completes. No file or host calls.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use tiara_circuit::expression::{self, Names};

mod parser;
#[cfg(test)]
mod tests;

const MAX_SOURCE: usize = 65_536;
const MAX_OUTPUT: usize = 65_536;
const MAX_STEPS: usize = 100_000;
const MAX_CALLS: usize = 12;

/// One-based source coordinates. A column counts Unicode scalar values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

type Result<T> = std::result::Result<T, Diagnostic>;

#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    line: usize,
    column: usize,
}

impl Token<'_> {
    fn error(self, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            line: self.line,
            column: self.column,
            message: message.into(),
        }
    }

    const fn is(self, word: &str) -> bool {
        self.text.eq_ignore_ascii_case(word)
    }
}

struct Program<'a> {
    functions: BTreeMap<String, Function<'a>>,
    body: Block<'a>,
}

struct Function<'a> {
    parameters: Vec<String>,
    body: Block<'a>,
}

type Block<'a> = Vec<Statement<'a>>;
type Expr<'a> = Vec<Operation<'a>>;

struct Statement<'a> {
    start: Token<'a>,
    kind: StatementKind<'a>,
}

enum StatementKind<'a> {
    Assign(String, Expr<'a>),
    Output(String, Expr<'a>),
    If(Expr<'a>, Block<'a>, Block<'a>),
    While(Expr<'a>, Block<'a>),
    For(String, Expr<'a>, Expr<'a>, Block<'a>),
    Group(Block<'a>),
}

/// Expressions are compiled once into postfix operations, so long left
/// associative sums and repeated loop bodies don't recurse or reparse.
enum Operation<'a> {
    Number(f64),
    Name(Token<'a>),
    Negate(Token<'a>),
    Binary(Token<'a>),
    Call(Token<'a>, usize),
}

struct Runtime<'a> {
    functions: &'a BTreeMap<String, Function<'a>>,
    globals: Names,
    output: String,
    steps: usize,
    nesting: usize,
    cancelled: &'a AtomicBool,
}

#[derive(Default)]
struct Frame {
    locals: Names,
    result: String,
    depth: usize,
}

/// Run a scalar program, or evaluate one expression in isolation. Bare
/// expressions and postfix `=` requests produce output in source order.
///
/// # Errors
/// Reports the source position of syntax errors, unsupported operations,
/// non-finite arithmetic, cancellation and exhausted execution budgets.
pub fn run(source: &str, evaluate: bool, cancelled: &AtomicBool) -> Result<String> {
    let start = Token {
        text: "",
        line: 1,
        column: 1,
    };
    if source.len() > MAX_SOURCE {
        return Err(start.error("Interpreter source exceeds 65,536 UTF-8 bytes."));
    }
    if cancelled.load(Ordering::Relaxed) {
        return Err(start.error("Execution stopped."));
    }
    let program = parser::compile(source, evaluate)?;
    let mut machine = Runtime {
        functions: &program.functions,
        globals: Names::new(),
        output: String::new(),
        steps: MAX_STEPS,
        nesting: 0,
        cancelled,
    };
    machine.execute(&program.body, &mut Frame::default())?;
    Ok(machine.output)
}

impl Runtime<'_> {
    fn step(&mut self, token: Token<'_>) -> Result<()> {
        if self.cancelled.load(Ordering::Relaxed) {
            return Err(token.error("Execution stopped."));
        }
        self.steps = self
            .steps
            .checked_sub(1)
            .ok_or_else(|| token.error("Interpreter step limit reached."))?;
        Ok(())
    }

    fn assign(&mut self, frame: &mut Frame, name: &str, value: f64) {
        if frame.depth == 0
            || (frame.result != name
                && !frame.locals.contains_key(name)
                && self.globals.contains_key(name))
        {
            self.globals.insert(name.into(), value);
        } else {
            frame.locals.insert(name.into(), value);
        }
    }

    fn execute(&mut self, block: &[Statement<'_>], frame: &mut Frame) -> Result<()> {
        self.nesting += 1;
        for statement in block {
            let at = statement.start;
            if self.nesting > 32 {
                return Err(at.error("Interpreter execution nesting limit exceeded."));
            }
            self.step(at)?;
            match &statement.kind {
                StatementKind::Assign(name, expr) => {
                    let value = self.value(expr, frame)?;
                    self.assign(frame, name, value);
                }
                StatementKind::Output(label, expr) => {
                    let value = self.value(expr, frame)?;
                    let line = if label.is_empty() {
                        value.to_string()
                    } else {
                        format!("{label} = [{value}]")
                    };
                    if !self.output.is_empty() {
                        self.output.push('\n');
                    }
                    if self.output.len() + line.len() > MAX_OUTPUT {
                        return Err(at.error("Interpreter output exceeds 65,536 bytes."));
                    }
                    self.output.push_str(&line);
                }
                StatementKind::Group(body) => self.execute(body, frame)?,
                StatementKind::If(test, yes, no) => {
                    let body = if self.value(test, frame)? == 0.0 {
                        no
                    } else {
                        yes
                    };
                    self.execute(body, frame)?;
                }
                StatementKind::While(test, body) => loop {
                    if self.value(test, frame)? == 0.0 {
                        break;
                    }
                    self.step(at)?;
                    self.execute(body, frame)?;
                },
                StatementKind::For(name, first, last, body) => {
                    let start = loop_bound(at, self.value(first, frame)?)?;
                    let end = loop_bound(at, self.value(last, frame)?)?;
                    for index in start..=end {
                        self.step(at)?;
                        self.assign(frame, name, f64::from(index));
                        self.execute(body, frame)?;
                    }
                }
            }
        }
        self.nesting -= 1;
        Ok(())
    }

    fn value(&mut self, expr: &[Operation<'_>], frame: &Frame) -> Result<f64> {
        let mut stack: Vec<f64> = Vec::new();
        for op in expr {
            let number = match *op {
                Operation::Number(value) => value,
                Operation::Negate(at) => -stack
                    .pop()
                    .ok_or_else(|| at.error("Missing unary operand."))?,
                Operation::Name(token) => {
                    let key = token.text.to_ascii_lowercase();
                    if let Some(value) = frame.locals.get(&key).or_else(|| self.globals.get(&key)) {
                        *value
                    } else {
                        expression::evaluate(token.text)
                            .map_err(|why| token.error(why.to_string()))?
                    }
                }
                Operation::Binary(token) => {
                    self.step(token)?;
                    let rhs = stack
                        .pop()
                        .ok_or_else(|| token.error("Missing right operand."))?;
                    let lhs = stack
                        .pop()
                        .ok_or_else(|| token.error("Missing left operand."))?;
                    binary(token, lhs, rhs)?
                }
                Operation::Call(token, arity) => {
                    self.step(token)?;
                    let values = &stack[stack.len() - arity..];
                    let result = self.call(token, values, frame.depth)?;
                    stack.truncate(stack.len() - arity);
                    result
                }
            };
            stack.push(number);
        }
        Ok(stack[0])
    }

    fn call(&mut self, token: Token<'_>, args: &[f64], depth: usize) -> Result<f64> {
        let name = token.text.to_ascii_lowercase();
        let Some(function) = self.functions.get(&name) else {
            return builtin(token, &name, args);
        };
        if args.len() != function.parameters.len() {
            return Err(token.error(format!(
                "{} expects {} arguments.",
                token.text,
                function.parameters.len()
            )));
        }
        if depth >= MAX_CALLS {
            return Err(token.error("Interpreter function call depth exceeded."));
        }
        let mut frame = Frame {
            locals: function
                .parameters
                .iter()
                .cloned()
                .zip(args.iter().copied())
                .collect(),
            result: name.clone(),
            depth: depth + 1,
        };
        self.execute(&function.body, &mut frame)?;
        frame
            .locals
            .get(&name)
            .copied()
            .ok_or_else(|| token.error(format!("Function {} did not assign a result.", token.text)))
    }
}

fn loop_bound(token: Token<'_>, bound: f64) -> Result<i32> {
    if bound.fract() != 0.0 || !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&bound) {
        return Err(token.error("For requires integer bounds in the 32-bit range."));
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Checked integer and range above"
    )]
    Ok(bound as i32)
}

fn finite(token: Token<'_>, result: f64) -> Result<f64> {
    if result.is_finite() {
        Ok(result)
    } else {
        Err(token.error("Non-finite arithmetic result."))
    }
}

fn builtin(token: Token<'_>, name: &str, args: &[f64]) -> Result<f64> {
    let result = match (name, args) {
        ("sqr", [x]) => x * x,
        ("mod", [x, y]) => x % y,
        ("int", [x]) => x.trunc(),
        ("degtorad", [x]) => x.to_radians(),
        ("radtodeg", [x]) => x.to_degrees(),
        (_, [x]) => {
            expression::evaluate_with(&format!("{name}(x)"), &Names::from([("x".into(), *x)]))
                .map_err(|why| token.error(why.to_string()))?
        }
        (_, [x, y]) => expression::evaluate_with(
            &format!("{name}(x,y)"),
            &Names::from([("x".into(), *x), ("y".into(), *y)]),
        )
        .map_err(|why| token.error(why.to_string()))?,
        _ => {
            return Err(token.error(format!(
                "Unsupported function or argument count for {}.",
                token.text
            )));
        }
    };
    finite(token, result)
}

fn binary(token: Token<'_>, lhs: f64, rhs: f64) -> Result<f64> {
    let result = match token.text {
        "+" => lhs + rhs,
        "-" => lhs - rhs,
        "*" => lhs * rhs,
        "/" if rhs == 0.0 => return Err(token.error("Division by zero.")),
        "/" => lhs / rhs,
        "^" => lhs.powf(rhs),
        "<" => f64::from(lhs < rhs),
        ">" => f64::from(lhs > rhs),
        "<=" => f64::from(lhs <= rhs),
        ">=" => f64::from(lhs >= rhs),
        "=" => f64::from(lhs.partial_cmp(&rhs) == Some(std::cmp::Ordering::Equal)),
        "<>" => f64::from(lhs.partial_cmp(&rhs) != Some(std::cmp::Ordering::Equal)),
        _ if token.is("and") => f64::from(lhs != 0.0 && rhs != 0.0),
        _ if token.is("or") => f64::from(lhs != 0.0 || rhs != 0.0),
        _ => return Err(token.error("Unsupported operator.")),
    };
    finite(token, result)
}
