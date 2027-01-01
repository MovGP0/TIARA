//! Signal values are read before execution, or after the last scheduled edge
//! when the recording is complete. Instance watches can share a net.
use super::{Change, DebugCommand, Module, Playback, PlaybackCommand, Trace};
use dioxus::prelude::*;
use std::collections::BTreeMap;
use std::rc::Rc;

struct History(BTreeMap<usize, Vec<usize>>);

impl History {
    fn new(changes: &[Change]) -> Self {
        let mut history: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (index, change) in changes.iter().enumerate() {
            history.entry(change.net).or_default().push(index);
        }
        Self(history)
    }

    fn value<'a>(&self, trace: &'a Trace, cursor: usize, net: usize) -> &'a str {
        let Some(indices) = self.0.get(&net) else {
            return "X";
        };
        let count = indices.partition_point(|index| *index < cursor);
        if count == 0 {
            "X"
        } else {
            &trace.changes[indices[count - 1]].value
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pane {
    Locals,
    Watches,
    Breakpoints,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Watch {
    module: usize,
    index: usize,
}

impl Watch {
    fn parse(value: &str) -> Option<Self> {
        let (module, index) = value.split_once(':')?;
        Some(Self {
            module: module.parse().ok()?,
            index: index.parse().ok()?,
        })
    }
}

#[derive(Default)]
struct Watches {
    chosen: Option<Watch>,
    signals: Vec<Watch>,
}

impl Watches {
    fn toggle(&mut self, watch: Watch) {
        self.chosen = None;
        if let Some(index) = self.signals.iter().position(|entry| *entry == watch) {
            self.signals.remove(index);
        } else {
            self.signals.push(watch);
        }
    }
}

fn picker(modules: &[Module], mut watches: Signal<Watches>, toggle: Callback<Watch>) -> Element {
    let chosen = watches.read().chosen;
    let value = chosen.map_or_else(String::new, |watch| {
        format!("{}:{}", watch.module, watch.index)
    });
    rsx! {
        div {
            class: "hdl-picker",
            select {
                aria_label: "Signal to watch",
                value,
                onchange: move |event| watches.write().chosen = Watch::parse(&event.value()),
                option {
                    value: "",
                    "Select a signal…"
                }
                for (module, unit) in modules.iter().enumerate() {
                    optgroup {
                        label: "{unit.path}",
                        for (index, signal) in unit.signals.iter().enumerate() {
                            option {
                                value: "{module}:{index}",
                                disabled: watches.read().signals.contains(&Watch { module, index }),
                                "{unit.path} · {signal.name}"
                            }
                        }
                    }
                }
            }
            button {
                disabled: chosen.is_none(),
                onclick: move |_| {
                    if let Some(watch) = chosen { toggle.call(watch); }
                },
                "Add watch"
            }
        }
    }
}

fn breakpoints(trace: &Trace, state: &Playback, apply: Callback<PlaybackCommand>) -> Element {
    rsx! {
        div {
            class: "hdl-list",
            if state.breaks.is_empty() {
                p { "Click a circle beside an executable line to set a breakpoint." }
            }
            for point in state.breaks.iter().copied() {
                div {
                    key: "{point.module}:{point.line}",
                    class: "hdl-entry",
                    button {
                        aria_label: "{trace.modules[point.module].path} · Line {point.line}",
                        onclick: move |_| apply.call(PlaybackCommand::SelectEvent { point }),
                        "{trace.modules[point.module].path} · Line {point.line}"
                    }
                    button {
                        aria_label: "Remove breakpoint at {trace.modules[point.module].path} line {point.line}",
                        onclick: move |_| apply.call(PlaybackCommand::RemoveCommand { point }),
                        "×"
                    }
                }
            }
        }
    }
}

struct Table<'a> {
    trace: &'a Trace,
    history: &'a History,
    watches: &'a [Watch],
    locals: bool,
    cursor: usize,
    toggle: Callback<Watch>,
}

impl Table<'_> {
    fn row(&self, watch: Watch) -> Element {
        let unit = &self.trace.modules[watch.module];
        let signal = &unit.signals[watch.index];
        let value = self.history.value(self.trace, self.cursor, signal.net);
        let watched = self.watches.contains(&watch);
        let action = if watched { "Remove watch" } else { "Watch" };
        let label = format!("{action} {} · {}", unit.path, signal.name);
        let toggle = self.toggle;
        rsx! {
            tr {
                td { "{signal.name}" }
                td { if self.locals { "{signal.kind}" } else { "{unit.path}" } }
                td {
                    strong {
                        "data-value": value,
                        "{value}"
                    }
                }
                td {
                    button {
                        title: "{label}",
                        aria_label: "{label}",
                        aria_pressed: self.locals.then(|| watched.to_string()),
                        onclick: move |_| toggle.call(watch),
                        if !self.locals { "×" } else if watched { "✓" } else { "+" }
                    }
                }
            }
        }
    }

    fn render(&self, module: usize) -> Element {
        let unit = &self.trace.modules[module];
        let count = if self.locals {
            unit.signals.len()
        } else {
            self.watches.len()
        };
        rsx! {
            div {
                class: "hdl-list",
                if count == 0 {
                    p {
                        if self.locals { "No local signals." } else { "Choose a signal above or add it from Locals." }
                    }
                } else {
                    table {
                        aria_label: if self.locals { "Locals" } else { "Watches" },
                        thead {
                            tr {
                                th { "Signal" }
                                th { if self.locals { "Kind" } else { "Instance" } }
                                th { "Value" }
                                th { "Watch" }
                            }
                        }
                        tbody {
                            for index in 0..count {
                                {self.row(if self.locals { Watch { module, index } } else { self.watches[index] })}
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn render(
    trace: &Trace,
    state: &Playback,
    apply: Callback<PlaybackCommand>,
    send: Callback<DebugCommand>,
) -> Element {
    let history = use_hook(|| Rc::new(History::new(&trace.changes)));
    let mut pane = use_signal(|| Pane::Locals);
    let mut watches = use_signal(Watches::default);
    let toggle = use_callback(move |watch| {
        send.call(DebugCommand::FocusPickerCommand);
        watches.write().toggle(watch);
    });
    let Some(unit) = trace.modules.get(state.selected.module) else {
        return rsx! {};
    };
    let entries = watches.read();
    let table = Table {
        history: &history,
        trace,
        cursor: trace
            .events
            .get(state.index)
            .map_or(trace.changes.len(), |event| event.cursor),
        watches: &entries.signals,
        locals: pane() == Pane::Locals,
        toggle,
    };
    rsx! {
        aside {
            class: "hdl-inspector",
            aria_label: "Signal inspector",
            div {
                class: "hdl-tabs",
                role: "group",
                aria_label: "Inspect",
                for (tab, count) in [
                    (Pane::Locals, 0),
                    (Pane::Watches, entries.signals.len()),
                    (Pane::Breakpoints, state.breaks.len()),
                ] {
                    button {
                        aria_pressed: "{pane() == tab}",
                        onclick: move |_| pane.set(tab),
                        "{tab:?}"
                        if count > 0 { " ({count})" }
                    }
                }
            }
            if pane() == Pane::Breakpoints {
                {breakpoints(trace, state, apply)}
            } else {
                if table.locals {
                    p { "{unit.path} · {unit.name}" }
                } else {
                    {picker(&trace.modules, watches, toggle)}
                }
                {table.render(state.selected.module)}
            }
        }
    }
}
