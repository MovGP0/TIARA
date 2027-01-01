use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
enum Tool {
    #[serde(rename = "pan")]
    Pan,
    #[serde(rename = "wire")]
    Wire,
    Voltmeter,
    Ammeter,
    #[serde(rename = "remove")]
    Remove,
}
impl Tool {
    const fn label(self) -> &'static str {
        match self {
            Self::Pan => "Pan",
            Self::Wire => "Wire",
            Self::Voltmeter => "Voltmeter",
            Self::Ammeter => "Ammeter",
            Self::Remove => "Remove",
        }
    }
    const fn instruction(self) -> &'static str {
        match self {
            Self::Pan => "Drag to pan. Scroll to zoom. Changes stay in your attempt.",
            Self::Wire => "Click two grid points or pins. Press Esc to cancel.",
            Self::Voltmeter => "Place on the grid, then wire in parallel.",
            Self::Ammeter => "Open a wire first. Place the ammeter and wire it in series.",
            Self::Remove => "Click a wire segment or meter to remove it.",
        }
    }
}
#[derive(Deserialize)]
struct Snapshot {
    editing: bool,
    tool: Tool,
    miss: bool,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum CircuitCommand {
    Select { tool: Tool },
    Restore,
    Target,
}
crate::instrument_view!(LessonCircuit, Snapshot, CircuitCommand, render);

fn render(state: &Snapshot, send: Callback<CircuitCommand>) -> Element {
    let current = state.tool;
    rsx! {
        if state.editing {
            section {
                class:"lesson-tools",
                aria_label:"Circuit tools",
                div {
                    class:"lesson-row",
                    for tool in [Tool::Pan,Tool::Wire,Tool::Voltmeter,Tool::Ammeter,Tool::Remove] {
                        button {
                            aria_pressed:"{tool==current}",
                            onclick:move |_|send.call(CircuitCommand::Select{tool}),
                            if tool==Tool::Pan {span {"data-rsx-slot":"pan"}}
                            if tool==Tool::Wire {span {"data-rsx-slot":"wire"}}
                            {tool.label()}
                        }
                    }
                    span {class:"toolbar-spacer"}
                    button {
                        onclick:move |_|send.call(CircuitCommand::Restore),
                        span {"data-rsx-slot":"undo"}
                        "Restore…"
                    }
                }
                div {
                    class:"lesson-row",
                    small {
                        aria_live:"polite",
                        class:state.miss.then_some("lesson-cost"),
                        if state.miss {"Choose an unlocked meter or a wire."}else{{current.instruction()}}
                    }
                    if current!=Tool::Pan {
                        button {
                            class:"lesson-target",
                            onclick:move |_|send.call(CircuitCommand::Target),
                            if current==Tool::Wire {"Connect pins…"}
                            else if current==Tool::Remove {"Choose item…"}
                            else {"Coordinates…"}
                        }
                    }
                }
            }
        }
        div {
            class:"lesson-sheet",
            div {"data-rsx-slot":"sheet"}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
struct Point {
    x: i32,
    y: i32,
}

impl std::fmt::Display for Point {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}
#[derive(Deserialize)]
struct Part {
    id: usize,
    kind: String,
    label: String,
    at: Point,
    pins: Vec<Pin>,
}
#[derive(Deserialize)]
struct Pin {
    name: String,
    at: Point,
}
#[derive(Deserialize)]
struct Wire {
    id: usize,
    from: Point,
    to: Point,
}
#[derive(Deserialize)]
struct Target {
    tool: Tool,
    parts: Vec<Part>,
    wires: Vec<Wire>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum TargetEvent {
    Remove { id: usize },
    Wire { from: Point, to: Point },
    Place { kind: Tool, at: Point },
}
#[derive(Serialize)]
struct TargetResponse {
    action: Option<TargetEvent>,
}

impl Target {
    fn choices(&self) -> Vec<(usize, String, Point)> {
        if self.tool == Tool::Remove {
            self.parts
                .iter()
                .map(|p| (p.id, format!("{} {} {}", p.kind, p.label, p.at), p.at))
                .chain(self.wires.iter().map(|w| {
                    (
                        w.id,
                        format!("Wire {} · {} to {}", w.id, w.from, w.to),
                        w.from,
                    )
                }))
                .collect()
        } else {
            self.parts
                .iter()
                .flat_map(|part| {
                    let name = if part.label.is_empty() {
                        &part.kind
                    } else {
                        &part.label
                    };
                    part.pins.iter().enumerate().map(move |(i, pin)| {
                        let label = if pin.name.is_empty() {
                            (i + 1).to_string()
                        } else {
                            pin.name.clone()
                        };
                        (format!("{name} · {label} {}", pin.at), pin.at)
                    })
                })
                .enumerate()
                .map(|(i, (label, at))| (i, label, at))
                .collect()
        }
    }
}

fn action(tool: Tool, points: &[Point], first: &str, second: &str) -> Option<TargetEvent> {
    Some(match tool {
        Tool::Remove => TargetEvent::Remove {
            id: first.parse().ok()?,
        },
        Tool::Wire => {
            let from = *points.get(first.parse::<usize>().ok()?)?;
            let to = *points.get(second.parse::<usize>().ok()?)?;
            if from == to {
                return None;
            }
            TargetEvent::Wire { from, to }
        }
        Tool::Voltmeter | Tool::Ammeter => TargetEvent::Place {
            kind: tool,
            at: Point {
                x: first.parse().ok()?,
                y: second.parse().ok()?,
            },
        },
        Tool::Pan => return None,
    })
}

crate::instrument_view!(LessonTarget, Target, TargetResponse, target);

fn target(state: &Target, send: Callback<TargetResponse>) -> Element {
    let tool = state.tool;
    let first = use_signal(String::new);
    let second = use_signal(String::new);
    let choices = state.choices();
    let points = choices.iter().map(|(_, _, at)| *at).collect::<Vec<_>>();
    use_effect(move || {
        send.call(TargetResponse {
            action: action(tool, &points, &first.read(), &second.read()),
        });
    });
    let fields = match tool {
        Tool::Wire => vec![("From pin", first), ("To pin", second)],
        Tool::Remove => vec![("Wire or meter", first)],
        _ => vec![("Grid X", first), ("Grid Y", second)],
    };
    rsx! {
        for (index,(label,mut field)) in fields.into_iter().enumerate() {
            label {
                "{label}"
                if matches!(tool,Tool::Wire|Tool::Remove) {
                    select {
                        required:true,
                        value:"{field}",
                        onmounted:move |event|async move {if index==0 {let _=event.set_focus(true).await;}},
                        onchange:move |event|field.set(event.value()),
                        option {value:"","Select"}
                        for (id,text,_) in &choices {
                            option {
                                key:"{id}",
                                value:"{id}",
                                "{text}"
                            }
                        }
                    }
                } else {
                    input {
                        r#type:"number",
                        required:true,
                        value:"{field}",
                        onmounted:move |event|async move {if index==0 {let _=event.set_focus(true).await;}},
                        oninput:move |event|field.set(event.value()),
                    }
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Replacement {
    candidates: Vec<usize>,
    replacements: Vec<usize>,
    labels: std::collections::HashMap<usize, String>,
}
#[derive(Serialize)]
struct ReplaceCommand {
    id: usize,
}
crate::instrument_view!(LessonReplacement, Replacement, ReplaceCommand, replacement);

fn replacement(state: &Replacement, send: Callback<ReplaceCommand>) -> Element {
    let mut selected = use_signal(|| None::<usize>);
    let label = |id: &usize| {
        state
            .labels
            .get(id)
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("Part {id}"))
    };
    let remaining = state
        .candidates
        .iter()
        .filter(|id| !state.replacements.contains(id))
        .collect::<Vec<_>>();
    let choice = selected().filter(|id| remaining.contains(&id));
    let value = choice.map_or_else(String::new, |id| id.to_string());
    let replaced = state
        .replacements
        .iter()
        .map(label)
        .collect::<Vec<_>>()
        .join(", ");
    rsx! {
        section {
            class:"lesson-advisor",
            aria_label:"Replacement",
            label {
                "Component to replace"
                select {
                    value:"{value}",
                    disabled:remaining.is_empty(),
                    onchange:move |event|selected.set(event.value().parse().ok()),
                    option {
                        value:"",
                        selected:choice.is_none(),
                        "Select"
                    }
                    for &&id in &remaining {
                        option {
                            value:"{id}",
                            selected:choice==Some(id),
                            {label(&id)}
                        }
                    }
                }
            }
            small {"Restores the nominal value for this attempt. Each replacement is recorded and cannot be undone."}
            button {
                disabled:choice.is_none(),
                onclick:move |_|if let Some(id)=choice {send.call(ReplaceCommand{id});},
                "Replace with nominal"
            }
            if !replaced.is_empty() {
                small {
                    aria_live:"polite",
                    "Replaced {replaced}"
                }
            }
        }
    }
}
