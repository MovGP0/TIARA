//! Procedural processes suspend on time or signal changes. A tick drains
//! active work before committing nonblocking assignments, then repeats
//! until quiescent. Only the settled state enters the timing diagram.
use super::{
    Argument, Direction, Edge, Expr, Kind, Message, Module, Op, Position, Process, Run, Stmt, Task,
    Trigger, Value,
};
use crate::digital_solver::timing::{Lane, PulseLevel, TimingResult, Transition, Waveforms};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

mod elaborate;
mod report;

type Id = usize;
type Scope<'a> = BTreeMap<&'a str, Id>;

const EXHAUSTED: &str =
    "SystemVerilog execution limit reached. Check for zero-time loops or shorten the run.";

fn diagnostic(pos: Position, why: &str) -> String {
    pos.diagnostic("SystemVerilog", why)
}

struct Net {
    name: String,
    value: Value,
    driver: Option<Id>,
    // Edge controls are one-shot. A process resubscribes when it next waits.
    watchers: BTreeMap<Id, Vec<Trigger>>,
}

impl Net {
    fn matches(before: Value, after: Value, trigger: Trigger) -> bool {
        let pair = (before.bit(0), after.bit(0));
        match trigger {
            Trigger::Change => before != after,
            Trigger::Rise => matches!(pair, ('0', '1' | 'X' | 'Z') | ('X' | 'Z', '1')),
            Trigger::Fall => matches!(pair, ('1', '0' | 'X' | 'Z') | ('X' | 'Z', '0')),
        }
    }
}

struct Thread<'a> {
    process: &'a Process,
    scope: Id,
    unit_ps: u64,
    stack: Vec<Frame<'a>>,
    subscriptions: Vec<Id>,
    sensitivity: Vec<Id>,
    // Continuous assignments have one inertial transaction per driver.
    pending: Option<(u64, Value)>,
}

enum Frame<'a> {
    Statement(&'a Stmt),
    Sequence(&'a [Stmt]),
    Repeat(usize, &'a Stmt),
}

#[derive(Clone, Copy)]
struct Write {
    net: Id,
    value: Value,
}

#[derive(Clone, Copy)]
enum Event {
    Resume(Id),
    Blocking(Id, Write),
    Inertial(Id, Write),
    Nonblocking(Write),
}

#[derive(Default)]
struct Kernel<'a> {
    scopes: Vec<Scope<'a>>,
    nets: Vec<Net>,
    threads: Vec<Thread<'a>>,
    calendar: BTreeMap<u64, Vec<Event>>,
    active: VecDeque<Id>,
    nba: Vec<Write>,
    now: u64,
    end: u64,
    precision: u64,
    budget: usize,
    expression_budget: usize,
    lanes: Vec<Lane>,
    bits: Vec<Vec<u32>>,
    waves: Waveforms,
    changes: usize,
    done: bool,
    report: String,
    passed: usize,
    failed: usize,
    errors: usize,
}

pub(super) fn simulate(modules: &[Module], top: &str, end: u64) -> Result<Run, String> {
    let precision = modules.iter().map(|m| m.precision_ps).min().unwrap_or(1);
    let mut machine = Kernel {
        end,
        precision,
        budget: 1_000_000,
        expression_budget: 8_000_000,
        ..Kernel::default()
    };
    let name = machine.elaborate(modules, top)?;
    machine.initialize()?;
    machine.execute()?;
    let report = machine.summary(name);
    Ok(Run {
        timing: TimingResult {
            end_ps: machine.end,
            nets: machine.waves,
            lanes: machine.lanes,
            inputs: BTreeMap::new(),
            buses: Vec::new(),
            next_ps: None,
        },
        report,
    })
}

impl<'a> Kernel<'a> {
    fn eval(&mut self, scope: Id, expr: &Expr, width: Option<usize>) -> Result<Value, String> {
        self.expression_budget = self
            .expression_budget
            .checked_sub(expr.cost())
            .ok_or(EXHAUSTED)?;
        expr.eval(
            &|name| self.scopes[scope].get(name).map(|&id| self.nets[id].value),
            width,
        )
    }

    fn initialize(&mut self) -> Result<(), String> {
        for index in 0..self.nets.len() {
            let net = &self.nets[index];
            let width = net.value.width();
            let mut ids = Vec::new();
            for i in 0..width {
                let id = u32::try_from(self.lanes.len() + 1).map_err(|why| why.to_string())?;
                ids.push(id);
                let name = if width == 1 {
                    net.name.clone()
                } else {
                    format!("{}[{i}]", net.name)
                };
                self.lanes.push(Lane { name, net: id });
            }
            self.bits.push(ids);
            self.record(index, None)?;
        }
        // Arm edge controls first so they see initial procedural transitions.
        for id in 0..self.threads.len() {
            let process = self.threads[id].process;
            match &process.kind {
                Kind::FlipFlop(edges) => self.listen(id, edges),
                Kind::Always => self.active.push_back(id),
                _ => {}
            }
        }
        for (id, thread) in self.threads.iter().enumerate() {
            if !matches!(thread.process.kind, Kind::FlipFlop(_) | Kind::Always) {
                self.active.push_back(id);
            }
        }
        Ok(())
    }

    fn record(&mut self, net: Id, previous: Option<Value>) -> Result<(), String> {
        let value = self.nets[net].value;
        for (bit, &id) in self.bits[net].iter().enumerate() {
            let current = value.bit(bit);
            if previous.is_some_and(|v| v.bit(bit) == current) {
                continue;
            }
            let level = match current {
                '0' => PulseLevel::Low,
                '1' => PulseLevel::High,
                'Z' => PulseLevel::HighImpedance,
                _ => PulseLevel::DontCare,
            };
            let wave = self.waves.entry(id).or_default();
            if wave.last().is_some_and(|edge| edge.at_ps == self.now) {
                wave.pop();
            }
            if wave.last().is_none_or(|edge| edge.level != level) {
                wave.push(Transition {
                    at_ps: self.now,
                    level,
                });
                self.changes += 1;
                if self.changes > 250_000 {
                    return Err(
                        "Too many SystemVerilog signal transitions. Shorten the run.".into(),
                    );
                }
            }
        }
        Ok(())
    }

    fn listen(&mut self, id: Id, edges: &[Edge]) {
        let thread = &mut self.threads[id];
        for edge in edges {
            let net = self.scopes[thread.scope][edge.name.as_str()];
            self.nets[net]
                .watchers
                .entry(id)
                .or_default()
                .push(edge.trigger);
            thread.subscriptions.push(net);
        }
    }

    fn write(&mut self, update: Write) -> Result<(), String> {
        let Write { net, value } = update;
        let old = self.nets[net].value;
        if old == value {
            return Ok(());
        }
        self.expression_budget = self
            .expression_budget
            .checked_sub(self.nets[net].watchers.len())
            .ok_or(EXHAUSTED)?;
        self.nets[net].value = value;
        self.record(net, Some(old))?;
        let triggered: Vec<_> = self.nets[net]
            .watchers
            .iter()
            .filter_map(|(&id, edges)| {
                edges
                    .iter()
                    .any(|&edge| Net::matches(old, value, edge))
                    .then_some(id)
            })
            .collect();
        for id in triggered {
            for watched in self.threads[id].subscriptions.drain(..) {
                self.nets[watched].watchers.remove(&id);
            }
            self.active.push_back(id);
        }
        Ok(())
    }

    fn schedule(&mut self, delay: u64, event: Event) {
        if delay <= self.end - self.now {
            self.calendar
                .entry(self.now + delay)
                .or_default()
                .push(event);
        }
    }

    fn deliver(&mut self, event: Event) -> Result<(), String> {
        match event {
            Event::Resume(id) => self.active.push_back(id),
            Event::Nonblocking(update) => self.nba.push(update),
            Event::Blocking(id, update) => {
                self.write(update)?;
                self.active.push_back(id);
            }
            Event::Inertial(id, update) => {
                if self.threads[id].pending == Some((self.now, update.value)) {
                    self.threads[id].pending = None;
                    self.write(update)?;
                }
            }
        }
        Ok(())
    }

    fn execute(&mut self) -> Result<(), String> {
        loop {
            while let Some(id) = self.active.pop_front() {
                self.resume(id)?;
                if self.done {
                    self.end = self.now.max(1);
                    return Ok(());
                }
            }
            if !self.nba.is_empty() {
                for update in std::mem::take(&mut self.nba) {
                    self.write(update)?;
                }
                continue;
            }
            let Some((tick, events)) = self.calendar.pop_first() else {
                return Ok(());
            };
            self.now = tick;
            for event in events {
                self.deliver(event)?;
            }
        }
    }

    fn resume(&mut self, id: Id) -> Result<(), String> {
        let process = self.threads[id].process;
        loop {
            let Some(frame) = self.threads[id].stack.pop() else {
                match &process.kind {
                    Kind::Initial => {}
                    Kind::Always => {
                        self.threads[id].stack.push(Frame::Statement(&process.body));
                        continue;
                    }
                    Kind::Comb | Kind::Continuous(_) => {
                        self.threads[id].stack.push(Frame::Statement(&process.body));
                        for &net in &self.threads[id].sensitivity {
                            self.nets[net].watchers.insert(id, vec![Trigger::Change]);
                        }
                        let thread = &mut self.threads[id];
                        thread.subscriptions.clone_from(&thread.sensitivity);
                    }
                    Kind::FlipFlop(edges) => {
                        self.threads[id].stack.push(Frame::Statement(&process.body));
                        self.listen(id, edges);
                    }
                }
                return Ok(());
            };
            self.budget = self
                .budget
                .checked_sub(1)
                .ok_or_else(|| diagnostic(process.pos, EXHAUSTED))?;
            match frame {
                Frame::Sequence(remaining) => {
                    if let Some((first, tail)) = remaining.split_first() {
                        let stack = &mut self.threads[id].stack;
                        if !tail.is_empty() {
                            stack.push(Frame::Sequence(tail));
                        }
                        stack.push(Frame::Statement(first));
                    }
                }
                Frame::Repeat(count, body) => {
                    if count > 0 {
                        let stack = &mut self.threads[id].stack;
                        stack.push(Frame::Repeat(count - 1, body));
                        stack.push(Frame::Statement(body));
                    }
                }
                Frame::Statement(stmt) => {
                    if self
                        .step(id, stmt)
                        .map_err(|why| diagnostic(stmt.pos, &why))?
                    {
                        return Ok(());
                    }
                }
            }
        }
    }

    // True when the thread has suspended on an edge, time, or $finish.
    fn step(&mut self, id: Id, stmt: &'a Stmt) -> Result<bool, String> {
        let scope = self.threads[id].scope;
        match &stmt.op {
            Op::Empty => {}
            Op::Block(body) => self.threads[id].stack.push(Frame::Sequence(body)),
            Op::If(test, yes, no) => {
                let next = if self.eval(scope, test, None)?.truth() == Some(true) {
                    Some(yes)
                } else {
                    no.as_ref()
                };
                if let Some(next) = next {
                    self.threads[id].stack.push(Frame::Statement(next));
                }
            }
            Op::Repeat(count, body) => self.threads[id].stack.push(Frame::Repeat(*count, body)),
            Op::Forever(body) => {
                let stack = &mut self.threads[id].stack;
                stack.push(Frame::Statement(stmt));
                stack.push(Frame::Statement(body));
            }
            Op::Delay(delay, body) => {
                self.threads[id].stack.push(Frame::Statement(body));
                self.schedule(*delay, Event::Resume(id));
                return Ok(true);
            }
            Op::Wait(edges, body) => {
                self.threads[id].stack.push(Frame::Statement(body));
                self.listen(id, edges);
                return Ok(true);
            }
            Op::Assign {
                name,
                value,
                nonblocking,
                delay_ps,
            } => {
                let net = self.scopes[scope][name.as_str()];
                let value = self.eval(scope, value, Some(self.nets[net].value.width()))?;
                return self.assign(id, Write { net, value }, *nonblocking, *delay_ps);
            }
            Op::Assert(test, message) => {
                if self.eval(scope, test, None)?.truth() == Some(true) {
                    self.passed += 1;
                } else {
                    self.failed += 1;
                    self.output(id, stmt.pos, message.as_ref(), true)?;
                }
            }
            Op::Print(message) => self.output(id, stmt.pos, Some(message), false)?,
            Op::Finish => self.done = true,
        }
        Ok(self.done)
    }

    fn assign(
        &mut self,
        id: Id,
        update: Write,
        nonblocking: bool,
        delay: u64,
    ) -> Result<bool, String> {
        if let Kind::Continuous(inertial) = self.threads[id].process.kind
            && inertial > 0
        {
            let pending = &mut self.threads[id].pending;
            if pending.is_some_and(|(_, v)| v == update.value) {
                return Ok(false);
            }
            *pending = None;
            if self.nets[update.net].value != update.value && inertial <= self.end - self.now {
                *pending = Some((self.now + inertial, update.value));
                self.schedule(inertial, Event::Inertial(id, update));
            }
        } else if nonblocking {
            if delay == 0 {
                self.nba.push(update);
            } else {
                self.schedule(delay, Event::Nonblocking(update));
            }
        } else if delay > 0 {
            self.schedule(delay, Event::Blocking(id, update));
            return Ok(true);
        } else {
            self.write(update)?;
        }
        Ok(false)
    }
}
