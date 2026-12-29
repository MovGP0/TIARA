//! Record the scheduler's actual evaluations, including intermediate states
//! which disappear when zero-delay changes collapse into one diagram tick.
use super::storage::Assignment;
use super::{BTreeMap, BTreeSet, Circuit, High, Low, PulseLevel, Wired, X, Z};
use crate::hdl::{Design, Language};
use serde::Serialize;
use tiara_circuit::macro_interface::Source;

#[cfg(test)]
mod tests;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugTrace {
    end_ps: u64,
    ideal: bool,
    modules: Vec<Module>,
    events: Vec<Event>,
    changes: Vec<Change>,
}

#[derive(Debug, Serialize)]
struct Module {
    path: String,
    name: String,
    language: &'static str,
    source: String,
    signals: Vec<Signal>,
    statements: Vec<Statement>,
}

#[derive(Debug, Serialize)]
struct Signal {
    name: String,
    net: u32,
    kind: &'static str,
}

#[derive(Debug, Serialize)]
struct Statement {
    line: usize,
    column: usize,
    net: u32,
}

#[derive(Debug, Serialize)]
struct Change {
    net: u32,
    value: char,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    time_ps: u64,
    delta: usize,
    module: usize,
    statement: usize,
    value: char,
    due_ps: Option<u64>,
    // Read the prefix ending here to inspect signals BEFORE this instruction.
    cursor: usize,
}

const fn logic(level: PulseLevel) -> char {
    match level {
        Low => '0',
        High => '1',
        X => 'X',
        Z => 'Z',
    }
}

const LIMIT: &str = "HDL debug recording is full. Shorten the run or disable the HDL debugger.";
const MAX_CHANGES: usize = 200_000;

pub(super) struct Recorder {
    trace: DebugTrace,
    outputs: BTreeMap<u32, (usize, usize)>,
    resets: BTreeMap<u32, (usize, usize)>,
    named: BTreeSet<u32>,
    // Only zero-delay predecessors at the same tick contribute to depth.
    depth: BTreeMap<u32, (u64, usize)>,
    evaluating: Option<(u32, usize)>,
    source_budget: usize,
}

impl Recorder {
    pub const fn new(end_ps: u64, ideal: bool) -> Self {
        Self {
            trace: DebugTrace {
                end_ps,
                ideal,
                modules: vec![],
                events: vec![],
                changes: vec![],
            },
            outputs: BTreeMap::new(),
            resets: BTreeMap::new(),
            named: BTreeSet::new(),
            depth: BTreeMap::new(),
            evaluating: None,
            source_budget: 4 * 1024 * 1024,
        }
    }

    pub fn module(
        &mut self,
        path: String,
        input: &Source,
        design: &Design,
        nets: &[u32],
    ) -> Result<(), String> {
        let (language, source) = Language::embedded(input).ok_or("Missing embedded HDL source.")?;
        self.source_budget = self
            .source_budget
            .checked_sub(source.len())
            .ok_or("Debugging more than 4 MiB of expanded HDL source is unsupported.")?;
        let signals = design
            .signals
            .iter()
            .map(|signal| {
                let net = nets[signal.net];
                self.named.insert(net);
                let kind = match design.ports.get(signal.net) {
                    Some(port) if port.input => "input",
                    Some(_) => "output",
                    None => "signal",
                };
                Signal {
                    name: signal.name.clone(),
                    net,
                    kind,
                }
            })
            .collect();
        let mut statements = Vec::new();
        for statement in &design.statements {
            let net = nets[statement.output];
            if self
                .outputs
                .insert(net, (self.trace.modules.len(), statements.len()))
                .is_some()
            {
                return Err(format!("Multiple HDL drivers on N{net}."));
            }
            statements.push(Statement {
                line: statement.line,
                column: statement.column,
                net,
            });
        }
        for location in design
            .registers
            .iter()
            .filter_map(|reg| reg.reset_statement)
        {
            let net = nets[location.output];
            self.resets
                .insert(net, (self.trace.modules.len(), statements.len()));
            statements.push(Statement {
                line: location.line,
                column: location.column,
                net,
            });
        }
        self.trace.modules.push(Module {
            path,
            name: design.entity.clone(),
            language: match language {
                Language::Vhdl => "vhdl",
                Language::Verilog => "verilog",
            },
            source: source.to_string(),
            signals,
            statements,
        });
        Ok(())
    }

    pub const fn has_modules(&self) -> bool {
        !self.trace.modules.is_empty()
    }

    pub fn start(
        &mut self,
        circuit: &Circuit<'_>,
        state: &BTreeMap<u32, PulseLevel>,
    ) -> Result<(), String> {
        // Feedback uses simultaneous snapshots instead of ordered drives.
        // Never present a sequential history for such a region.
        if circuit.ordered[circuit.feedback_start..]
            .iter()
            .any(|gate| self.outputs.contains_key(&gate.wired.output))
        {
            return Err("Cannot step HDL in a feedback region. Disable the HDL debugger for regular timing.".into());
        }
        for (&net, &level) in state {
            self.change(net, level);
        }
        Ok(())
    }

    pub fn evaluate(&mut self, gate: &Wired, now: u64, level: PulseLevel) -> Result<(), String> {
        self.record(gate.output, gate.inputs.iter(), now, level, false)
    }

    // Clocked assignments all see the same pre-drive change cursor. Only
    // their clock/reset edges can cause a new delta at the current tick.
    pub fn capture(
        &mut self,
        net: u32,
        clock: u32,
        branch: Assignment,
        now: u64,
        level: PulseLevel,
        held: PulseLevel,
    ) -> Result<(), String> {
        let reset = match branch {
            Assignment::Data => None,
            Assignment::Reset(net) => Some(net),
        };
        self.record(
            net,
            std::iter::once(&clock).chain(reset.as_ref()),
            now,
            level,
            reset.is_some(),
        )?;
        if held != level {
            self.schedule(net, now, now);
        }
        self.evaluating = None;
        Ok(())
    }

    fn record<'a>(
        &mut self,
        output: u32,
        inputs: impl Iterator<Item = &'a u32>,
        now: u64,
        level: PulseLevel,
        reset: bool,
    ) -> Result<(), String> {
        let delta = inputs
            .filter_map(|net| self.depth.get(net))
            .filter_map(|&(tick, depth)| (tick == now).then_some(depth))
            .max()
            .unwrap_or_default();
        let statement_output = if reset { &self.resets } else { &self.outputs }.get(&output);
        self.evaluating = Some((output, delta + usize::from(statement_output.is_some())));
        if let Some(&(module, statement)) = statement_output {
            if self.trace.events.len() >= 100_000 {
                return Err(LIMIT.into());
            }
            self.trace.events.push(Event {
                time_ps: now,
                delta,
                module,
                statement,
                value: logic(level),
                due_ps: None,
                cursor: self.trace.changes.len(),
            });
        }
        Ok(())
    }

    // Called only for a newly scheduled edge, never for a retained, cancelled
    // or out-of-window transition.
    pub fn schedule(&mut self, net: u32, now: u64, due: u64) {
        let Some((_, depth)) = self.evaluating.filter(|&(output, _)| output == net) else {
            return;
        };
        if self.outputs.contains_key(&net)
            && let Some(event) = self.trace.events.last_mut()
        {
            event.due_ps = Some(due);
        }
        if now == due {
            self.depth.insert(net, (now, depth));
        }
    }

    pub fn change(&mut self, net: u32, level: PulseLevel) {
        if self.trace.changes.len() <= MAX_CHANGES && self.named.contains(&net) {
            self.trace.changes.push(Change {
                net,
                value: logic(level),
            });
        }
    }

    pub fn finish(self) -> Result<Option<DebugTrace>, String> {
        if self.trace.changes.len() > MAX_CHANGES {
            return Err(LIMIT.into());
        }
        if self.has_modules() && self.trace.events.is_empty() {
            return Err("No executable HDL statements to step.".into());
        }
        Ok(self.has_modules().then_some(self.trace))
    }
}
