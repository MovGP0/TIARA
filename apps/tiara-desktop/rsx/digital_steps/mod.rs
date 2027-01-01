//! Digital Step-by-Step holds the last accepted solver page while a request
//! is pending. A rejected request leaves both the clock and input history intact.
use dioxus::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};

crate::instrument_view!(DigitalSteps, Snapshot, StepsCommand, render);

const LAST_SAFE_PS: u64 = (1 << 53) - 1;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Level {
    Low,
    High,
    DontCare,
    HighImpedance,
}

impl Level {
    const fn value(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::High => "high",
            Self::DontCare => "dontCare",
            Self::HighImpedance => "highImpedance",
        }
    }

    const fn toggle(self) -> Self {
        match self {
            Self::High => Self::Low,
            _ => Self::High,
        }
    }
}

#[derive(Deserialize)]
struct Display {
    level: Level,
    name: String,
    symbol: String,
    color: String,
    option: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Edge {
    at_ps: u64,
    level: Level,
}

type Changes = BTreeMap<usize, Vec<Edge>>;

#[derive(Deserialize)]
struct Node {
    net: usize,
    at: Option<Point>,
    name: String,
    input: bool,
    edges: Vec<Edge>,
}

impl Node {
    fn held(&self, tick: u64) -> usize {
        self.edges
            .partition_point(|edge| edge.at_ps <= tick)
            .saturating_sub(1)
    }

    fn level(&self, tick: u64) -> Option<Level> {
        self.edges.get(self.held(tick)).map(|edge| edge.level)
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    nodes: Vec<Node>,
    next_ps: Option<u64>,
}

fn shared_page<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Rc<Page>, D::Error> {
    Page::deserialize(deserializer).map(Rc::new)
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum StepsEvent {
    Page {
        id: u64,
        #[serde(deserialize_with = "shared_page")]
        page: Rc<Page>,
    },
    Failed {
        id: u64,
    },
}

#[derive(Deserialize)]
struct Snapshot {
    enabled: bool,
    levels: Vec<Display>,
    event: StepsEvent,
}

#[derive(Clone, Serialize)]
struct Marker {
    net: usize,
    at: Point,
    name: String,
    level: Level,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum StepsCommand {
    Close,
    Publish {
        markers: Vec<Marker>,
        reset: bool,
    },
    Request {
        id: u64,
        tick: u64,
        changes: Changes,
        ideal: bool,
    },
}

#[derive(Default)]
struct Inputs {
    tick: u64,
    changes: Changes,
    ideal: bool,
}

#[derive(Default)]
struct Session {
    original: Rc<Page>,
    page: Rc<Page>,
    inputs: Inputs,
    pending: Option<Inputs>,
    playing: bool,
    generation: u64,
}

impl Session {
    fn next(&self) -> Option<u64> {
        self.page
            .nodes
            .iter()
            .filter_map(|node| node.edges.get(node.held(self.inputs.tick) + 1))
            .map(|edge| edge.at_ps)
            .chain(self.page.next_ps)
            .min()
    }

    fn publish(&mut self, reset: bool, send: Callback<StepsCommand>) {
        self.generation += 1;
        if self.next().is_none() {
            self.playing = false;
        }
        let markers = self
            .page
            .nodes
            .iter()
            .filter_map(|node| {
                Some(Marker {
                    net: node.net,
                    at: node.at?,
                    name: node.name.clone(),
                    level: node.level(self.inputs.tick)?,
                })
            })
            .collect();
        send.call(StepsCommand::Publish { markers, reset });
    }

    fn load(&mut self, inputs: Inputs, send: Callback<StepsCommand>) {
        if self.pending.is_some() {
            return;
        }
        self.generation += 1;
        let command = StepsCommand::Request {
            id: self.generation,
            tick: inputs.tick,
            changes: inputs.changes.clone(),
            ideal: inputs.ideal,
        };
        self.pending = Some(inputs);
        send.call(command);
    }

    fn advance(&mut self, send: Callback<StepsCommand>) {
        if self.pending.is_some() {
            return;
        }
        let Some(tick) = self.next() else { return };
        if self.page.next_ps == Some(tick) {
            self.load(
                Inputs {
                    tick,
                    changes: self.inputs.changes.clone(),
                    ideal: self.inputs.ideal,
                },
                send,
            );
        } else {
            self.inputs.tick = tick;
            self.publish(false, send);
        }
    }

    fn drive(&mut self, net: usize, level: Level, send: Callback<StepsCommand>) {
        if self.playing || self.inputs.tick >= LAST_SAFE_PS {
            return;
        }
        // Preserve the inspected event and all prior manual transitions.
        let tick = self.inputs.tick + 1;
        let mut changes = self.inputs.changes.clone();
        changes
            .entry(net)
            .or_default()
            .push(Edge { at_ps: tick, level });
        self.load(
            Inputs {
                tick,
                changes,
                ideal: self.inputs.ideal,
            },
            send,
        );
    }

    fn reset(&mut self, send: Callback<StepsCommand>) {
        self.inputs.tick = 0;
        self.inputs.changes.clear();
        self.playing = false;
        self.page = Rc::clone(&self.original);
        self.publish(true, send);
    }

    fn receive(&mut self, snapshot: &Snapshot, send: Callback<StepsCommand>) {
        // A solver request temporarily disables the workbench. Pause only
        // when an unrelated operation interrupts a running timer.
        if !snapshot.enabled && self.playing && self.pending.is_none() {
            self.playing = false;
            self.publish(false, send);
            return;
        }
        match &snapshot.event {
            StepsEvent::Page { id, page } if *id == self.generation => {
                if let Some(inputs) = self.pending.take() {
                    if inputs.ideal != self.inputs.ideal {
                        self.original = Rc::clone(page);
                    }
                    self.inputs = inputs;
                } else if *id == 0 {
                    self.original = Rc::clone(page);
                } else {
                    return;
                }
                self.page = Rc::clone(page);
                self.publish(false, send);
            }
            StepsEvent::Failed { id } if *id == self.generation && self.pending.is_some() => {
                self.pending = None;
                self.playing = false;
                self.publish(false, send);
            }
            _ => {}
        }
    }
}

// Keep the handle opaque. Browser clock implementations can return IDs
// wider than the i32 used by web_sys, and cancellation must use the exact
// handle before the corresponding WASM closure can safely be dropped.
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = setTimeout, catch)]
    fn schedule_timeout(callback: &js_sys::Function, milliseconds: i32)
    -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = window, js_name = clearTimeout)]
    fn cancel_timeout(handle: &JsValue);
}

// Advance in the timer callback itself. Waiting for an adapter render here
// would postpone the native request beyond the scheduled playback instant.
struct PlaybackTimer {
    id: JsValue,
    _callback: Closure<dyn FnMut()>,
}

impl PlaybackTimer {
    fn schedule(mut state: Signal<Session>, send: Callback<StepsCommand>) -> Option<Self> {
        let session = state.read();
        if !session.playing || session.pending.is_some() {
            return None;
        }
        let generation = session.generation;
        let callback = Closure::wrap(Box::new(move || {
            let mut session = state.write();
            if session.generation == generation && session.playing {
                session.advance(send);
            }
        }) as Box<dyn FnMut()>);
        let id = schedule_timeout(callback.as_ref().unchecked_ref(), 500).ok()?;
        Some(Self {
            id,
            _callback: callback,
        })
    }
}

impl Drop for PlaybackTimer {
    fn drop(&mut self) {
        cancel_timeout(&self.id);
    }
}

fn clock(ps: u64) -> String {
    if ps == 0 {
        return "0 s".into();
    }
    for (scale, unit) in [(1_000_000_000, "ms"), (1_000_000, "µs"), (1_000, "ns")] {
        if ps.is_multiple_of(scale) {
            return format!("{} {unit}", ps / scale);
        }
    }
    format!("{ps} ps")
}

fn drive_control(
    node: &Node,
    levels: &[Display],
    tick: u64,
    disabled: bool,
    mut state: Signal<Session>,
    send: Callback<StepsCommand>,
) -> Element {
    let Some(display) = levels
        .iter()
        .find(|item| Some(item.level) == node.level(tick))
    else {
        return rsx! {};
    };
    let net = node.net;
    let name = &node.name;
    let level = display.level;
    let target = level.toggle();
    let action = target.value();
    rsx! {
        span {
            class: "digital-input",
            button {
                disabled,
                background_color: "{display.color}",
                title: "{name} is {display.name}. Click to drive {action} until Reset.",
                onclick: move |_| state.write().drive(net, target, send),
                "{name} {display.symbol}"
            }
            select {
                aria_label: "Drive {name}",
                value: level.value(),
                disabled,
                onchange: move |event| {
                    let level = match event.value().as_str() {
                        "low" => Level::Low,
                        "high" => Level::High,
                        "dontCare" => Level::DontCare,
                        "highImpedance" => Level::HighImpedance,
                        _ => return,
                    };
                    state.write().drive(net, level, send);
                },
                for item in levels {
                    option {
                        value: item.level.value(),
                        selected: item.level == level,
                        "{item.option}"
                    }
                }
            }
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<StepsCommand>) -> Element {
    let updates = use_context::<Signal<Snapshot>>();
    let mut state = use_signal(Session::default);
    use_effect(move || state.write().receive(&updates.read(), send));
    let mut timer = use_signal(|| None);
    use_effect(move || timer.set(PlaybackTimer::schedule(state, send)));
    let session = state.read();
    let disabled = !snapshot.enabled || session.pending.is_some();
    let finished = session.next().is_none();
    let tick = session.inputs.tick;
    let time = clock(tick);
    let locked = disabled || session.playing;
    rsx! {
        section {
            class: "digital-steps",
            aria_label: "Digital Step-by-Step",
            strong { "Digital Step-by-Step" }
            output {
                aria_label: "Simulation time",
                "{time}"
            }
            button {
                disabled: locked || finished,
                onclick: move |_| state.write().advance(send),
                "Step Forward"
            }
            button {
                disabled: disabled || finished,
                onclick: move |_| {
                    let mut session = state.write();
                    session.playing = !session.playing;
                    session.publish(false, send);
                },
                if session.playing { "Pause" } else { "Play" }
            }
            button {
                disabled,
                onclick: move |_| state.write().reset(send),
                "Reset"
            }
            label {
                title: "Restart at time zero with the saved inputs and no gate propagation delays",
                input {
                    r#type: "checkbox",
                    checked: session.inputs.ideal,
                    disabled: locked,
                    onchange: move |event| {
                        state.write().load(Inputs {
                            ideal: event.checked(),
                            ..Inputs::default()
                        }, send);
                    },
                }
                "Ideal components"
            }
            for node in session.page.nodes.iter().filter(|node| node.input) {
                {drive_control(
                    node,
                    &snapshot.levels,
                    tick,
                    locked || tick >= LAST_SAFE_PS,
                    state,
                    send,
                )}
            }
            button {
                disabled: !snapshot.enabled,
                aria_label: "Close Digital Step-by-Step",
                onclick: move |_| send.call(StepsCommand::Close),
                "Close"
            }
        }
    }
}
