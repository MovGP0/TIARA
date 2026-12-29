//! Bounded, in-process `SystemVerilog` simulation for digital models and test benches.
use crate::hdl::Position;
use expr::{Expr, Value};

mod expr;
mod parser;
mod runtime;

/// A timing diagram and the textual output from the same execution.
#[derive(Debug)]
pub struct Run {
    pub timing: crate::digital_solver::timing::TimingResult,
    pub report: String,
}

/// Run a standalone model or a test bench with all its modules in one source.
/// The end tick is inclusive. A blank top selects the unique root module.
///
/// # Errors
/// Rejects invalid source, unsupported constructs, ambiguous connections,
/// zero-time loops and simulations exceeding the recording budget.
pub fn simulate(source: &str, top: &str, end_ps: u64) -> Result<Run, String> {
    if end_ps == 0 || end_ps > crate::digital_solver::timing::LAST_TICK {
        return Err("Choose a positive SystemVerilog end time in range.".into());
    }
    let modules = parser::parse(source)?;
    runtime::simulate(&modules, top.trim(), end_ps)
}

#[cfg(test)]
mod tests;

#[derive(Debug)]
struct Module {
    name: String,
    unit_ps: u64,
    precision_ps: u64,
    signals: Vec<Signal>,
    instances: Vec<Instance>,
    processes: Vec<Process>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Input,
    Output,
    Local,
}

#[derive(Debug)]
struct Signal {
    pos: Position,
    name: String,
    direction: Direction,
    width: usize,
    wire: bool,
    initial: Option<Expr>,
}

#[derive(Debug)]
struct Instance {
    pos: Position,
    module: String,
    name: String,
    // Optional formal port name, then the actual parent signal.
    ports: Vec<(Option<String>, String)>,
}

#[derive(Debug)]
struct Process {
    pos: Position,
    kind: Kind,
    body: Stmt,
}

#[derive(Debug)]
enum Kind {
    Initial,
    Always,
    Comb,
    FlipFlop(Vec<Edge>),
    Continuous(u64),
}

#[derive(Debug, Clone, Copy)]
enum Trigger {
    Rise,
    Fall,
    Change,
}

#[derive(Debug, Clone)]
struct Edge {
    trigger: Trigger,
    name: String,
}

#[derive(Debug)]
struct Stmt {
    pos: Position,
    op: Op,
}

#[derive(Debug)]
enum Op {
    Block(Vec<Stmt>),
    Assign {
        name: String,
        value: Expr,
        nonblocking: bool,
        delay_ps: u64,
    },
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    Repeat(usize, Box<Stmt>),
    Forever(Box<Stmt>),
    Delay(u64, Box<Stmt>),
    Wait(Vec<Edge>, Box<Stmt>),
    Assert(Expr, Option<Message>),
    Print(Message),
    Finish,
    Empty,
}

#[derive(Debug)]
struct Message {
    kind: Task,
    text: String,
    args: Vec<Argument>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Task {
    Display,
    Error,
    Fatal,
}

#[derive(Debug)]
enum Argument {
    Value(Expr),
    Time,
}
