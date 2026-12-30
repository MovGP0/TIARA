//! IPR execution with real and complex values. Each run starts with a fresh symbol table and only
//! returns output if the whole program completes. No file or host calls.
use num_complex::Complex64;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use tiara_circuit::expression;
type Names = BTreeMap<String, Complex64>;
mod number;
use number::{checked, complex_binary, complex_builtin, display, real};

mod assessment;
pub use assessment::{AssessmentResult, run_assessment};
mod bindings;
mod calculus;
mod circuit;
mod signal;
pub use bindings::{Bindings, InterpreterSymbol};
pub use signal::SignalProgram;
mod drawing;
mod parser;
mod system;

pub use drawing::{Drawing, Options, Projection, Report, Trace};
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
    Assessment(assessment::Request<'a>),
    Output(String, Expr<'a>),
    If(Expr<'a>, Block<'a>, Block<'a>),
    While(Expr<'a>, Block<'a>),
    For(String, Expr<'a>, Expr<'a>, Block<'a>),
    System(Vec<String>, Vec<(Expr<'a>, Expr<'a>)>),
    Draw(Expr<'a>, String),
    Group(Block<'a>),
}

/// Expressions are compiled once into postfix operations, so long left
/// associative sums and repeated loop bodies don't recurse or reparse.
enum Operation<'a> {
    Calculus(Token<'a>, Box<calculus::Calculus<'a>>),
    Number(f64),
    Name(Token<'a>),
    Negate(Token<'a>),
    Binary(Token<'a>),
    Call(Token<'a>, usize),
}

struct Runtime<'a> {
    bindings: &'a Bindings,
    functions: &'a BTreeMap<String, Function<'a>>,
    globals: Names,
    solving: Vec<String>,
    options: &'a Options,
    sampling: usize,
    traces: Vec<Trace>,
    output: String,
    steps: usize,
    nesting: usize,
    cancelled: &'a AtomicBool,
}

#[derive(Clone, Default)]
struct Frame {
    locals: Names,
    result: String,
    depth: usize,
    assessment: Option<AssessmentResult>,
}

/// Run a program without a drawing destination, or evaluate an expression. Bare
/// expressions and postfix `=` requests produce output in source order.
///
/// # Errors
/// Reports the source position of syntax errors, unsupported operations,
/// non-finite arithmetic, cancellation and exhausted execution budgets.
pub fn run(source: &str, evaluate: bool, cancelled: &AtomicBool) -> Result<String> {
    let report = run_with_options(source, evaluate, cancelled, &Options::default())?;
    Ok(report.output)
}

/// Execute a program with its numerical and plot settings. A failed run
/// returns no partial curves, variable assignments or text.
///
/// # Errors
/// Returns diagnostics for invalid expressions, sampling errors and resource limits.
pub fn run_with_options(
    source: &str,
    evaluate: bool,
    cancelled: &AtomicBool,
    options: &Options,
) -> Result<Report> {
    run_bound(source, evaluate, cancelled, options, &Bindings::default())
}

const START: Token<'static> = Token {
    text: "",
    line: 1,
    column: 1,
};

fn compile(source: &str, evaluate: bool) -> Result<Program<'_>> {
    parser::compile(source, evaluate)
}

/// Evaluate with a read-only snapshot of circuit parameters and result curves.
/// Assignments shadow snapshot names for the current run only.
///
/// # Errors
/// Returns diagnostics for invalid programs, unavailable data or resource limits.
pub fn run_bound(
    source: &str,
    evaluate: bool,
    cancelled: &AtomicBool,
    options: &Options,
    bindings: &Bindings,
) -> Result<Report> {
    if cancelled.load(Ordering::Relaxed) {
        return Err(START.error("Execution stopped."));
    }
    let program = compile(source, evaluate)?;
    let mut machine = Runtime::new(&program, bindings, options, cancelled);
    machine.execute(&program.body, &mut Frame::default())?;
    Ok(Report {
        output: machine.output,
        traces: machine.traces,
        assignments: machine.globals,
    })
}

impl<'a> Runtime<'a> {
    const fn new(
        program: &'a Program<'a>,
        bindings: &'a Bindings,
        options: &'a Options,
        cancelled: &'a AtomicBool,
    ) -> Self {
        Self {
            functions: &program.functions,
            bindings,
            options,
            traces: Vec::new(),
            sampling: 0,
            globals: Names::new(),
            solving: Vec::new(),
            output: String::new(),
            steps: MAX_STEPS,
            nesting: 0,
            cancelled,
        }
    }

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

    fn is_global(&self, frame: &Frame, name: &str) -> bool {
        frame.depth == 0
            || (frame.result != name
                && !frame.locals.contains_key(name)
                && self.globals.contains_key(name))
    }

    fn check_assignment(&self, frame: &Frame, name: &str, at: Token<'_>) -> Result<()> {
        if self.sampling != 0 && self.is_global(frame, name) {
            return Err(at.error("A sampled function cannot change global variables."));
        }
        Ok(())
    }

    fn assign(
        &mut self,
        frame: &mut Frame,
        name: &str,
        value: Complex64,
        at: Token<'_>,
    ) -> Result<()> {
        self.check_assignment(frame, name, at)?;
        if self.is_global(frame, name) {
            self.globals.insert(name.into(), value);
        } else {
            frame.locals.insert(name.into(), value);
        }
        Ok(())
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
                StatementKind::Assessment(request) => self.assess(at, request, frame)?,
                StatementKind::Assign(name, expr) => {
                    let value = self.value(expr, frame)?;
                    self.assign(frame, name, value, at)?;
                }
                StatementKind::System(names, equations) => {
                    self.solve(at, names, equations, frame)?;
                }
                StatementKind::Draw(expr, label) => self.draw(at, expr, label, frame)?,
                StatementKind::Output(label, expr) => {
                    if self.sampling != 0 {
                        return Err(at.error("A sampled function cannot write output."));
                    }
                    let value = self.value(expr, frame)?;
                    let value = self.options.format.map_or_else(
                        || display(value),
                        |format| format.complex(value.re, value.im),
                    );
                    let line = if label.is_empty() {
                        value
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
                    let body = if real(at, self.value(test, frame)?)? == 0.0 {
                        no
                    } else {
                        yes
                    };
                    self.execute(body, frame)?;
                }
                StatementKind::While(test, body) => loop {
                    if real(at, self.value(test, frame)?)? == 0.0 {
                        break;
                    }
                    self.step(at)?;
                    self.execute(body, frame)?;
                },
                StatementKind::For(name, first, last, body) => {
                    let start = loop_bound(at, real(at, self.value(first, frame)?)?)?;
                    let end = loop_bound(at, real(at, self.value(last, frame)?)?)?;
                    for index in start..=end {
                        self.step(at)?;
                        self.assign(frame, name, Complex64::from(f64::from(index)), at)?;
                        self.execute(body, frame)?;
                    }
                }
            }
        }
        self.nesting -= 1;
        Ok(())
    }

    fn value(&mut self, expr: &[Operation<'_>], frame: &Frame) -> Result<Complex64> {
        let mut stack: Vec<Complex64> = Vec::new();
        for op in expr {
            let number = match *op {
                Operation::Calculus(at, ref request) => {
                    self.step(at)?;
                    self.calculus(at, request, frame)?
                }
                Operation::Number(value) => value.into(),
                Operation::Negate(at) => -stack
                    .pop()
                    .ok_or_else(|| at.error("Missing unary operand."))?,
                Operation::Name(token) => {
                    let key = token.text.to_ascii_lowercase();
                    if let Some(value) = frame.locals.get(&key).or_else(|| self.globals.get(&key)) {
                        *value
                    } else if self.solving.contains(&key) {
                        return Err(token.error("A Sys coefficient cannot depend on an unknown."));
                    } else if let Some(value) = self.bindings.scalar(&key, token)? {
                        value.into()
                    } else if key == "j" || key == "i" {
                        Complex64::i()
                    } else {
                        expression::evaluate(token.text)
                            .map(Complex64::from)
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
                    complex_binary(token, lhs, rhs)?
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

    fn call(&mut self, token: Token<'_>, args: &[Complex64], depth: usize) -> Result<Complex64> {
        let name = token.text.to_ascii_lowercase();
        let Some(function) = self.functions.get(&name) else {
            if let Some(value) = self.bindings.sample(&name, token, args)? {
                return Ok(value.into());
            }
            return complex_builtin(token, &name, args);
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
            assessment: None,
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
        ("sgn", [x]) if *x == 0.0 => 0.0,
        ("e", [x]) => f64::from(*x > 0.0),
        ("db", [x]) if *x > 0.0 => 20.0 * x.log10(),
        ("db", [_]) => return Err(token.error("Db requires a positive magnitude.")),
        ("replus", [x, y]) => {
            if x + y == 0.0 {
                return Err(token.error("Replus requires a nonzero sum of impedances."));
            }
            // Avoid overflowing the product of two large impedances.
            if x.abs() < y.abs() {
                x / (1.0 + x / y)
            } else {
                y / (1.0 + y / x)
            }
        }
        ("periodic", [x, period]) if *period > 0.0 => {
            let phase = x.rem_euclid(*period);
            if phase < *period { phase } else { 0.0 }
        }
        ("periodic", [_, _]) => return Err(token.error("Periodic requires a positive period.")),
        ("not", [x]) => {
            let value =
                loop_bound(token, *x).map_err(|_| token.error("Not requires a 32-bit integer."))?;
            f64::from(!value)
        }
        ("re", [x]) => *x,
        ("im", [_]) => 0.0,
        ("arc", [x]) if *x < 0.0 => std::f64::consts::PI,
        ("arc", [x]) if *x > 0.0 => 0.0,
        ("arc", [_]) => return Err(token.error("Arc is undefined at zero magnitude.")),
        ("mod", [x, y]) => x % y,
        ("int", [x]) => x.trunc(),
        ("degtorad", [x]) => x.to_radians(),
        ("radtodeg", [x]) => x.to_degrees(),
        (_, [x]) => expression::evaluate_with(
            &format!("{name}(x)"),
            &expression::Names::from([("x".into(), *x)]),
        )
        .map_err(|why| token.error(why.to_string()))?,
        (_, [x, y]) => expression::evaluate_with(
            &format!("{name}(x,y)"),
            &expression::Names::from([("x".into(), *x), ("y".into(), *y)]),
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
