//! Board operations produce one persistent panel snapshot and at most one
//! side effect. Only acknowledgement of a successful edit ends placement.
use super::{Command, Point};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Tool {
    Select,
    Route,
    Place,
    Text,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Layer {
    #[default]
    Front,
    Back,
}

#[derive(Deserialize)]
struct Component {
    reference: String,
    at: Option<Point>,
    rotation: i32,
}
#[derive(Deserialize)]
struct Track {
    net: String,
    layer: Option<Layer>,
}
#[derive(Deserialize)]
struct Layout {
    width: f64,
    height: f64,
    parts: Vec<Component>,
    tracks: Vec<Track>,
    #[serde(default)]
    legends: Vec<Legend>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Legend {
    text: String,
    layer: String,
    height: f64,
    rotation: f64,
    mirrored: bool,
    at: Point,
}

#[derive(Serialize, Deserialize)]
pub(super) struct TextDraft {
    index: Option<usize>,
    legend: Legend,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PadEvent {
    reference: String,
    number: String,
    kind: String,
    net: Option<String>,
    at: Point,
}

#[derive(Serialize, Deserialize)]
pub(super) struct ProposedEvent {
    layer: Layer,
    requested: Vec<String>,
    accepted: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub(super) enum CommittedEvent {
    Rules,
    Place {
        reference: String,
    },
    Legend {
        index: Option<usize>,
        legend: Legend,
    },
    #[serde(other)]
    Other,
}

#[derive(Serialize, Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent keyboard modifiers and event flags"
)]
pub(super) struct KeyEvent {
    key: String,
    primary: bool,
    shift: bool,
    alt: bool,
    repeat: bool,
    input: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    tool: Tool,
    reference: Option<String>,
    net: String,
    layer: Layer,
    draft: Vec<Point>,
    hint: String,
    visible: BTreeMap<String, bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    placing: Option<TextDraft>,
    #[serde(skip_serializing_if = "Option::is_none")]
    selected_text: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_pad: Option<Point>,
    #[serde(skip_serializing_if = "Option::is_none")]
    review_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    track: Option<usize>,
    requested: Vec<String>,
    accepted: Vec<String>,
}

#[derive(Deserialize)]
struct Issue {
    targets: Vec<Target>,
    net: Option<String>,
    layer: Option<Layer>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Target {
    Package { reference: String },
    Trace { track: usize },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EditorSnapshot {
    layout: Layout,
    diagnostics: Vec<Issue>,
    can_undo: bool,
    can_redo: bool,
    proposal: bool,
}

#[derive(Deserialize)]
struct Input {
    state: State,
    action: Command,
    busy: bool,
    copper: Layer,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    state: State,
    effect: Effect,
    prevent: bool,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
enum Effect {
    #[default]
    None,
    Close,
    Focus,
    Dismiss,
    Modal(Command),
    Edit(EditCommand),
    Send(Command),
    History(Command),
    Discard,
    AddText(TextDraft),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
enum EditCommand {
    AutoPlace,
    ClearTracks,
    Place {
        reference: String,
        at: Option<Point>,
        rotation: i32,
    },
    Route {
        net: String,
        points: Vec<Point>,
    },
    RouteOn {
        net: String,
        points: Vec<Point>,
        layer: Layer,
    },
    RemoveTrack {
        index: usize,
    },
    Legend {
        index: Option<usize>,
        legend: Legend,
    },
}

impl State {
    fn select_track(&mut self, layout: &Layout, index: Option<usize>) {
        self.mode(Tool::Select);
        if let Some(track) = index.and_then(|i| layout.tracks.get(i)) {
            self.track = index;
            self.net.clone_from(&track.net);
            self.layer = track.layer.unwrap_or_default();
        }
    }

    fn select_layer(&mut self, side: &str) {
        self.layer = if side == "back" {
            Layer::Back
        } else {
            Layer::Front
        };
        self.track = None;
        self.hint.clear();
    }

    fn select_net(&mut self, net: String) {
        self.net = net;
        self.track = None;
        self.hint.clear();
    }

    fn select_text(&mut self, layout: &Layout, index: Option<usize>) {
        self.mode(Tool::Select);
        self.text(
            index,
            index
                .and_then(|i| layout.legends.get(i))
                .map(|item| item.layer.as_str()),
        );
    }

    fn place_text(&mut self, draft: TextDraft) -> Effect {
        self.mode(Tool::Text);
        self.net.clear();
        self.placing = Some(draft);
        Effect::Dismiss
    }

    fn toggle_legend(&mut self, layout: &Layout, layer: String, checked: bool) {
        if !checked
            && self
                .selected_text
                .and_then(|i| layout.legends.get(i))
                .is_some_and(|item| item.layer == layer)
        {
            self.selected_text = None;
        }
        self.visible.insert(layer, checked);
    }

    fn proposed(&mut self, result: ProposedEvent) -> Effect {
        self.mode(Tool::Select);
        self.net.clear();
        self.layer = result.layer;
        self.accepted = result.accepted;
        self.requested = result.requested;
        Effect::Dismiss
    }

    fn mode(&mut self, tool: Tool) {
        self.tool = tool;
        self.track = None;
        self.draft.clear();
        self.end_pad = None;
        self.hint.clear();
        self.placing = None;
        self.selected_text = None;
    }

    fn component(&mut self, part: &Component) {
        self.mode(if part.at.is_some() {
            Tool::Select
        } else {
            Tool::Place
        });
        self.reference = Some(part.reference.clone());
        self.net.clear();
    }

    fn inspect(&mut self, index: usize, issue: Option<&Issue>) {
        self.mode(Tool::Select);
        self.review_index = Some(index);
        self.net = issue.and_then(|item| item.net.clone()).unwrap_or_default();
        self.layer = issue.and_then(|item| item.layer).unwrap_or_default();
        let Some(issue) = issue else { return };
        for target in issue.targets.iter().rev() {
            match target {
                Target::Package { reference } => self.reference = Some(reference.clone()),
                Target::Trace { track } => self.track = Some(*track),
            }
        }
    }

    fn text(&mut self, index: Option<usize>, layer: Option<&str>) {
        self.selected_text = index;
        self.net.clear();
        if let Some(key) = layer {
            self.visible.insert(key.to_owned(), true);
        }
    }

    fn committed(&mut self, edit: CommittedEvent, len: usize) -> Effect {
        self.mode(Tool::Select);
        match edit {
            CommittedEvent::Place { reference } => self.reference = Some(reference),
            CommittedEvent::Rules => return Effect::Dismiss,
            CommittedEvent::Legend { index, legend } => {
                self.text(Some(index.unwrap_or(len)), Some(&legend.layer));
                return Effect::Dismiss;
            }
            CommittedEvent::Other => {}
        }
        Effect::None
    }

    fn point(&mut self, layout: &Layout, point: Point) -> Effect {
        if let Some(draft) = &mut self.placing {
            if !(0.0..=layout.width).contains(&point[0])
                || !(0.0..=layout.height).contains(&point[1])
            {
                "Choose a text center inside the board.".clone_into(&mut self.hint);
                return Effect::None;
            }
            return Effect::Edit(EditCommand::Legend {
                index: draft.index,
                legend: Legend {
                    text: draft.legend.text.clone(),
                    layer: draft.legend.layer.clone(),
                    at: point,
                    ..draft.legend
                },
            });
        }
        match self.tool {
            Tool::Place => return self.place(layout, Some(point), false),
            Tool::Route if !self.draft.is_empty() => {
                self.hint.clear();
                self.draft.push(point);
            }
            Tool::Select => {
                self.mode(Tool::Select);
                self.net.clear();
            }
            _ => {}
        }
        Effect::None
    }

    fn place(&self, layout: &Layout, at: Option<Point>, rotate: bool) -> Effect {
        layout
            .part(self.reference.as_deref())
            .map_or(Effect::None, |part| {
                part.place(if rotate { part.at } else { at }, rotate)
            })
    }

    #[allow(
        clippy::float_cmp,
        reason = "Routing rejects only the identical snapped pad center"
    )]
    fn pad(&mut self, layout: &Layout, pad: PadEvent, copper: Layer) -> Effect {
        if self.tool != Tool::Route {
            if let Some(part) = layout.part(Some(&pad.reference)) {
                self.component(part);
            }
            self.hint = format!(
                "{} · Pad {} · {}",
                pad.reference,
                if pad.number.is_empty() {
                    "hole"
                } else {
                    &pad.number
                },
                pad.net.as_deref().unwrap_or("Not connected")
            );
            self.net = pad.net.unwrap_or_default();
            return Effect::None;
        }
        let net = pad.net.unwrap_or_default();
        self.hint = if net.is_empty() || pad.kind == "np_thru_hole" {
            "Choose an electrical pad with an assigned net.".into()
        } else if copper == Layer::Back && pad.kind != "thru_hole" {
            "Choose a plated through-hole pad for back copper.".into()
        } else if self.draft.is_empty() {
            self.net = net;
            self.draft.push(pad.at);
            String::new()
        } else if self.net != net {
            format!("Choose another pad on {}.", self.net)
        } else if self.draft[0] == pad.at {
            "Choose a different pad.".into()
        } else {
            self.hint.clear();
            let mut points = self.draft.clone();
            points.push(pad.at);
            return Effect::Edit(if copper == Layer::Back {
                EditCommand::RouteOn {
                    net,
                    points,
                    layer: copper,
                }
            } else {
                EditCommand::Route { net, points }
            });
        };
        Effect::None
    }
}

impl Layout {
    fn part(&self, reference: Option<&str>) -> Option<&Component> {
        self.parts
            .iter()
            .find(|item| Some(item.reference.as_str()) == reference)
    }
    fn text(&self, copper: Layer) -> Effect {
        let back = copper == Layer::Back;
        Effect::AddText(TextDraft {
            index: None,
            legend: Legend {
                text: String::new(),
                at: [self.width / 2.0, self.height / 2.0],
                height: 1.5,
                rotation: 0.0,
                layer: if back { "backSilk" } else { "frontSilk" }.into(),
                mirrored: back,
            },
        })
    }
}

impl Component {
    fn place(&self, at: Option<Point>, rotate: bool) -> Effect {
        Effect::Edit(EditCommand::Place {
            reference: self.reference.clone(),
            at,
            rotation: if rotate {
                (self.rotation + 90) % 360
            } else {
                self.rotation
            },
        })
    }
}

impl EditorSnapshot {
    fn history(&self, state: &mut State, undo: bool) -> Effect {
        if state.draft.is_empty() {
            if undo && self.can_undo {
                return Effect::History(Command::Undo);
            }
            if !undo && self.can_redo {
                return Effect::History(Command::Redo);
            }
        } else if undo {
            if state.draft.len() == 1 {
                state.end_pad = None;
            }
            state.hint.clear();
            state.draft.pop();
        }
        Effect::None
    }

    fn key(&self, state: &State, event: &KeyEvent, busy: bool) -> (bool, Option<Command>) {
        let key = event.key.as_str();
        let plain = !(event.primary || event.alt || event.shift);
        let review = state.review_index.is_some();
        let blocked = busy || event.repeat;
        let idle = !blocked && state.draft.is_empty() && state.placing.is_none() && !self.proposal;
        if key == "Escape" {
            return (true, (!blocked).then_some(Command::Escape));
        }
        if key == "F7" && plain {
            return (
                true,
                idle.then_some(if review {
                    Command::InspectDone
                } else {
                    Command::Inspect(0)
                }),
            );
        }
        let letter = key.to_ascii_lowercase();
        let shortcut =
            event.primary && matches!(letter.as_str(), "p" | "n" | "o" | "s" | "z" | "y");
        if review {
            return (shortcut || matches!(key, "F3" | "F4" | "F5"), None);
        }
        if plain && matches!(key, "F3" | "F4") {
            return (
                true,
                idle.then_some(if key == "F3" {
                    Command::Viewer
                } else {
                    Command::Rules
                }),
            );
        }
        if !shortcut || event.input && matches!(letter.as_str(), "y" | "z") {
            return (key == "F5", None);
        }
        if blocked || self.proposal || state.placing.is_some() {
            return (true, None);
        }
        (
            true,
            match letter.as_str() {
                "p" if !event.shift && idle => Some(Command::Print),
                "s" if idle => Some(if event.shift {
                    Command::SaveAs
                } else {
                    Command::Save
                }),
                "z" if !event.shift => Some(Command::Undo),
                "y" | "z" => Some(Command::Redo),
                _ => None,
            },
        )
    }

    fn apply(&self, state: &mut State, command: Command, copper: Layer) -> Effect {
        match command {
            Command::Select => state.mode(Tool::Select),
            Command::Route => state.mode(if state.tool == Tool::Route {
                Tool::Select
            } else {
                Tool::Route
            }),
            Command::Place => state.mode(if state.tool == Tool::Place {
                Tool::Select
            } else {
                Tool::Place
            }),
            Command::Escape if state.review_index.is_none() => {
                if self.proposal {
                    return Effect::Discard;
                }
                if state.tool == Tool::Select {
                    return Effect::Close;
                }
                state.mode(Tool::Select);
            }
            Command::Escape | Command::InspectDone => {
                state.review_index = None;
                return Effect::Focus;
            }
            Command::Inspect(index) => state.inspect(index, self.diagnostics.get(index)),
            Command::Rotate => return state.place(&self.layout, None, true),
            Command::Unplace => return state.place(&self.layout, None, false),
            Command::Undo => return self.history(state, true),
            Command::Redo => return self.history(state, false),
            Command::Text => return self.layout.text(copper),
            Command::Rules
            | Command::Annotate
            | Command::Builtin
            | Command::Topola
            | Command::Viewer
            | Command::Print
            | Command::EditTrack => return Effect::Modal(command),
            Command::AutoPlace => return Effect::Edit(EditCommand::AutoPlace),
            Command::ClearTracks => return Effect::Edit(EditCommand::ClearTracks),
            Command::RemoveTrack => {
                return state.track.map_or(Effect::None, |index| {
                    Effect::Edit(EditCommand::RemoveTrack { index })
                });
            }
            Command::Component(reference) => {
                if let Some(part) = self.layout.part(Some(&reference)) {
                    state.component(part);
                }
            }
            Command::Moved { reference, at } => {
                return self
                    .layout
                    .part(Some(&reference))
                    .map_or(Effect::None, |part| part.place(Some(at), false));
            }
            Command::Track(index) => state.select_track(&self.layout, index),
            Command::Layer(side) => state.select_layer(&side),
            Command::Net(net) => state.select_net(net),
            Command::Point(at) => return state.point(&self.layout, at),
            Command::Pad(pad) => return state.pad(&self.layout, pad, copper),
            Command::SelectText(index) => state.select_text(&self.layout, index),
            Command::PlaceText(draft) => return state.place_text(draft),
            Command::ToggleLegend { layer, checked } => {
                state.toggle_legend(&self.layout, layer, checked);
            }
            Command::Proposed(result) => return state.proposed(result),
            Command::Committed(edit) => return state.committed(edit, self.layout.legends.len()),
            Command::Save | Command::SaveAs | Command::SaveTemplate | Command::Export => {
                return Effect::Send(command);
            }
            Command::Key(_) => {}
        }
        Effect::None
    }
}

#[wasm_bindgen]
pub struct PcbEditor(EditorSnapshot);

#[wasm_bindgen]
impl PcbEditor {
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str) -> Result<Self, JsError> {
        Ok(Self(serde_json::from_str(source)?))
    }

    pub fn dispatch(&self, source: &str) -> Result<String, JsError> {
        let Input {
            mut state,
            action,
            busy,
            copper,
        } = serde_json::from_str(source)?;
        let (prevent, command) = if let Command::Key(event) = action {
            self.0.key(&state, &event, busy)
        } else {
            (false, Some(action))
        };
        let effect = command.map_or(Effect::None, |cmd| self.0.apply(&mut state, cmd, copper));
        Ok(serde_json::to_string(&Response {
            state,
            effect,
            prevent,
        })?)
    }
}
