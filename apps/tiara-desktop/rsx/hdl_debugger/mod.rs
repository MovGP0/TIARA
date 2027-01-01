//! Recorded HDL playback. The source viewport stays in the browser so that
//! scrolling and column markers use actual font measurements.
mod inspector;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::rc::Rc;

crate::instrument_view!(HdlDebugger, Snapshot, DebugCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    title: String,
    // Move the large recording into the mount once. Subsequent snapshots
    // contain just keyboard and source-pane events.
    #[serde(default)]
    trace: RefCell<Option<Trace>>,
    events: Vec<HostEvent>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trace {
    end_ps: f64,
    ideal: bool,
    modules: Vec<Module>,
    events: Vec<Execution>,
    changes: Vec<Change>,
}

#[derive(Deserialize)]
struct Module {
    path: String,
    name: String,
    language: Language,
    signals: Vec<ModuleSignal>,
    statements: Vec<Statement>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Language {
    Vhdl,
    Verilog,
}

#[derive(Deserialize)]
struct ModuleSignal {
    name: String,
    net: usize,
    kind: String,
}

#[derive(Deserialize)]
struct Statement {
    line: usize,
    column: usize,
    net: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Execution {
    time_ps: f64,
    delta: u32,
    module: usize,
    statement: usize,
    value: String,
    due_ps: Option<f64>,
    cursor: usize,
}

#[derive(Deserialize)]
struct Change {
    net: usize,
    value: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Location {
    module: usize,
    line: usize,
}

impl Trace {
    fn location(&self, index: usize) -> Option<Location> {
        let event = self.events.get(index)?;
        let statement = self
            .modules
            .get(event.module)?
            .statements
            .get(event.statement)?;
        Some(Location {
            module: event.module,
            line: statement.line,
        })
    }

    fn executable(&self, point: Location) -> bool {
        self.modules.get(point.module).is_some_and(|unit| {
            unit.statements
                .iter()
                .any(|statement| statement.line == point.line)
        })
    }
}

fn time(ps: f64) -> String {
    for (factor, unit) in [(1e12, "s"), (1e9, "ms"), (1e6, "µs"), (1e3, "ns")] {
        if ps >= factor {
            return format!("{} {unit}", ps / factor);
        }
    }
    format!("{ps} ps")
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
struct HostEvent {
    id: u32,
    command: PlaybackCommand,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "type")]
enum PlaybackCommand {
    RunCommand,
    StepCommand,
    RestartCommand,
    ToggleCommand,
    SelectEvent { point: Location },
    RemoveCommand { point: Location },
    CurrentCommand,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum DebugCommand {
    SourceResponse {
        selected: Location,
        statement: Option<usize>,
        breaks: Vec<usize>,
        complete: bool,
        acknowledged: u32,
    },
    CloseCommand,
    FocusPickerCommand,
}

struct Playback {
    selected: Location,
    index: usize,
    breaks: Vec<Location>,
    new_stop: bool,
    acknowledged: u32,
}

impl Playback {
    fn new(trace: &Trace) -> Self {
        Self {
            selected: trace.location(0).unwrap_or(Location { module: 0, line: 1 }),
            index: 0,
            breaks: Vec::new(),
            new_stop: false,
            acknowledged: 0,
        }
    }

    fn source(&self, trace: &Trace) -> DebugCommand {
        let event = trace.events.get(self.index);
        DebugCommand::SourceResponse {
            selected: self.selected,
            statement: event
                .filter(|step| step.module == self.selected.module)
                .map(|step| step.statement),
            breaks: self
                .breaks
                .iter()
                .filter(|point| point.module == self.selected.module)
                .map(|point| point.line)
                .collect(),
            complete: event.is_none(),
            acknowledged: self.acknowledged,
        }
    }

    fn seek(&mut self, trace: &Trace, index: usize) {
        self.index = index.min(trace.events.len());
        self.new_stop = false;
        if let Some(point) = trace.location(self.index) {
            self.selected = point;
        }
    }

    fn run(&mut self, trace: &Trace) {
        // A newly set breakpoint on the current line must stop before that
        // statement. Resume skips the statement that already caused a stop.
        let first = self.index + usize::from(!self.new_stop);
        let end = trace.events.len();
        let next = if self.breaks.is_empty() {
            end
        } else {
            (first..end)
                .find(|&index| {
                    trace
                        .location(index)
                        .is_some_and(|point| self.breaks.contains(&point))
                })
                .unwrap_or(end)
        };
        self.seek(trace, next);
    }

    fn apply(&mut self, trace: &Trace, command: PlaybackCommand) {
        use self::PlaybackCommand::{
            CurrentCommand, RemoveCommand, RestartCommand, RunCommand, SelectEvent, StepCommand,
            ToggleCommand,
        };
        match command {
            RunCommand => self.run(trace),
            StepCommand => self.seek(trace, self.index + 1),
            RestartCommand => self.seek(trace, 0),
            CurrentCommand => self.seek(trace, self.index),
            SelectEvent { point } => self.selected = point,
            RemoveCommand { point } => {
                self.breaks.retain(|candidate| *candidate != point);
                if trace.location(self.index) == Some(point) {
                    self.new_stop = false;
                }
            }
            ToggleCommand => {
                if self.breaks.contains(&self.selected) {
                    self.apply(
                        trace,
                        RemoveCommand {
                            point: self.selected,
                        },
                    );
                } else if trace.executable(self.selected) {
                    self.breaks.push(self.selected);
                    if trace.location(self.index) == Some(self.selected) {
                        self.new_stop = true;
                    }
                }
            }
        }
    }
}

fn controls(trace: &Trace, state: &Playback, apply: Callback<PlaybackCommand>) -> Element {
    let complete = state.index == trace.events.len();
    rsx! {
        div {
            class: "hdl-controls",
            button {
                class: "hdl-run primary",
                aria_label: "Run",
                disabled: complete,
                onclick: move |_| apply.call(PlaybackCommand::RunCommand),
                "▶ Run "
                kbd { "F5" }
            }
            button {
                aria_label: "Step",
                disabled: complete,
                onclick: move |_| apply.call(PlaybackCommand::StepCommand),
                "Step "
                kbd { "F11" }
            }
            button {
                aria_label: "Step Over",
                disabled: complete,
                title: "One source statement. These assignments have no subprogram calls.",
                onclick: move |_| apply.call(PlaybackCommand::StepCommand),
                "Step Over "
                kbd { "F10" }
            }
            button {
                class: "hdl-restart",
                aria_label: "Restart",
                disabled: trace.events.is_empty(),
                onclick: move |_| apply.call(PlaybackCommand::RestartCommand),
                "Restart "
                kbd { "Shift F5" }
            }
            button {
                aria_label: "Toggle Breakpoint",
                disabled: !trace.executable(state.selected),
                aria_pressed: "{state.breaks.contains(&state.selected)}",
                onclick: move |_| apply.call(PlaybackCommand::ToggleCommand),
                "Toggle Breakpoint "
                kbd { "F9" }
            }
        }
    }
}

fn status(trace: &Trace, state: &Playback, apply: Callback<PlaybackCommand>) -> Element {
    let Some(event) = trace.events.get(state.index) else {
        return rsx! {
            strong { "Complete" }
            b { {time(trace.end_ps)} }
            span { "Final signal values" }
        };
    };
    let unit = &trace.modules[event.module];
    let statement = &unit.statements[event.statement];
    let point = Location {
        module: event.module,
        line: statement.line,
    };
    let paused = !state.new_stop && state.breaks.contains(&point);
    let target = unit
        .signals
        .iter()
        .find(|signal| signal.net == statement.net && signal.kind != "input");
    rsx! {
        strong { if paused { "Breakpoint" } else { "Paused" } }
        b { {time(event.time_ps)} " · Δ {event.delta}" }
        button {
            title: "Show current statement",
            onclick: move |_| apply.call(PlaybackCommand::CurrentCommand),
            "{unit.path} · Line {statement.line}, col {statement.column}"
        }
        code {
            if let Some(signal) = target { "{signal.name}" } else { "Net {statement.net}" }
            " ← {event.value}"
        }
        span {
            if let Some(due) = event.due_ps { "Scheduled at " {time(due)} } else { "No new edge" }
        }
    }
}

fn modules(trace: &Trace, state: &Playback, apply: Callback<PlaybackCommand>) -> Element {
    let current = trace.location(state.index);
    rsx! {
        div {
            class: "hdl-tabs hdl-units",
            role: "group",
            aria_label: "Source modules",
            for (index, unit) in trace.modules.iter().enumerate() {
                {
                    let point = current.filter(|point| point.module == index).unwrap_or_else(|| Location {
                        module: index,
                        line: unit.statements.first().map_or(1, |s| s.line),
                    });
                    rsx! {
                        button {
                            aria_pressed: "{state.selected.module == index}",
                            onclick: move |_| apply.call(PlaybackCommand::SelectEvent { point }),
                            "{unit.path} · {unit.name}"
                            {match unit.language { Language::Vhdl => ".vhd", Language::Verilog => ".v" }}
                        }
                    }
                }
            }
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<DebugCommand>) -> Element {
    let trace = use_hook(|| Rc::new(snapshot.trace.take().unwrap_or_default()));
    let mut playback = use_signal(|| Playback::new(&trace));
    let recording = Rc::clone(&trace);
    let apply = use_callback(move |command| playback.write().apply(&recording, command));
    let recording = Rc::clone(&trace);
    use_effect(use_reactive((&snapshot.events,), move |(events,)| {
        for event in events {
            if event.id > playback.peek().acknowledged {
                let mut state = playback.write();
                state.apply(&recording, event.command);
                state.acknowledged = event.id;
            }
        }
    }));
    let recording = Rc::clone(&trace);
    use_effect(move || {
        send.call(playback.read().source(&recording));
    });
    let state = playback.read();
    let count = trace.events.len();
    let inspector = inspector::render(&trace, &state, apply, send);
    rsx! {
        header {
            h2 { id: "{snapshot.title}", "HDL Debugger" }
            span {
                "Recorded trace · "
                if trace.ideal { "Ideal" } else { "Timed" }
                " · "
                {time(trace.end_ps)}
            }
            button {
                aria_label: "Close HDL Debugger",
                onclick: move |_| send.call(DebugCommand::CloseCommand),
                "×"
            }
        }
        {controls(&trace, &state, apply)}
        div {
            class: "hdl-status",
            role: "status",
            {status(&trace, &state, apply)}
        }
        if !trace.modules.is_empty() {
            div {
                class: "hdl-body",
                div {
                    class: "hdl-program",
                    {modules(&trace, &state, apply)}
                    div { "data-rsx-slot": "source" }
                }
                {inspector}
            }
        }
        footer {
            span { "Statement {(state.index + 1).min(count)} of {count}" }
            progress {
                value: "{state.index}",
                max: "{count.max(1)}",
                aria_label: "Statements executed",
            }
            span { if state.index == count { "Trace complete" } else { "Values before execution" } }
            button {
                onclick: move |_| send.call(DebugCommand::CloseCommand),
                "Close"
            }
        }
    }
}
