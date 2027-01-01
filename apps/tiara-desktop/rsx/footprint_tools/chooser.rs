use super::Comparison;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

#[derive(Deserialize)]
struct Identity {
    library: String,
    name: String,
    record: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    library: Option<String>,
    record: Option<u64>,
    #[serde(default)]
    board_footprint: bool,
    kind: String,
    reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Initial {
    mechanical: bool,
    power: bool,
    on_board: bool,
    default_id: Option<u64>,
    field: Option<String>,
    issue: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Choice {
    Selected {
        id: u64,
        library: String,
        name: String,
    },
    Unassigned,
}

struct Pending {
    id: u64,
    row: Option<Identity>,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum SelectionEvent {
    MechanicalEvent {
        mechanical: bool,
    },
    SelectedEvent {
        id: u64,
        row: Identity,
    },
    DefaultEvent,
    UnassignedEvent,
    FailedEvent {
        error: String,
    },
    ComparedEvent {
        part: Part,
        comparison: Comparison,
    },
    DismissEvent,
    FilterEvent {
        enabled: bool,
    },
    #[serde(rename = "ToggleEvent")]
    TogglePicker,
}

#[derive(Serialize, Deserialize)]
enum Problem {
    Message(String),
    Mismatch,
}

#[derive(Serialize, Deserialize)]
enum Availability {
    Mechanical,
    Applicable,
    Inactive,
}

#[derive(Serialize, Deserialize)]
enum Status {
    Checking,
    Blocked,
    Ready,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SelectionResponse {
    availability: Availability,
    status: Status,
    caption: String,
    library_default: String,
    issue: Option<String>,
    request: Option<u64>,
    choice: Option<Choice>,
    preview: Option<u64>,
    problem: Option<Problem>,
    picking: bool,
    filters: bool,
}

#[wasm_bindgen]
pub struct FootprintChoiceSession {
    initial: Initial,
    state: SelectionResponse,
    pending: Option<Pending>,
    verified: Option<String>,
}

#[wasm_bindgen]
impl FootprintChoiceSession {
    #[wasm_bindgen(constructor)]
    pub fn new(input: &str) -> Result<Self, JsError> {
        let initial: Initial = serde_json::from_str(input)?;
        let library_default = initial
            .field
            .as_deref()
            .map(str::trim)
            .filter(|s| *s != "~")
            .unwrap_or_default()
            .into();
        let pending = initial
            .default_id
            .filter(|_| !initial.mechanical && !initial.power && initial.on_board)
            .map(|id| Pending { id, row: None });
        Ok(Self {
            initial,
            pending,
            verified: None,
            state: SelectionResponse {
                availability: Availability::Inactive,
                status: Status::Ready,
                caption: String::new(),
                library_default,
                issue: None,
                request: None,
                choice: None,
                preview: None,
                problem: None,
                picking: false,
                filters: true,
            },
        })
    }

    pub fn dispatch(&mut self, input: &str) -> Result<String, JsError> {
        if let Some(event) = serde_json::from_str::<Option<SelectionEvent>>(input)? {
            match event {
                SelectionEvent::MechanicalEvent { mechanical } => {
                    self.initial.mechanical = mechanical;
                }
                SelectionEvent::SelectedEvent { id, row } => {
                    self.select(Some(Pending { id, row: Some(row) }), false);
                }
                SelectionEvent::DefaultEvent => self.select(
                    self.initial.default_id.map(|id| Pending { id, row: None }),
                    false,
                ),
                SelectionEvent::UnassignedEvent => self.select(None, true),
                SelectionEvent::FailedEvent { error } => {
                    self.pending = None;
                    self.state.problem = Some(Problem::Message(error));
                }
                SelectionEvent::ComparedEvent { part, comparison } => {
                    self.compare(&part, comparison);
                }
                SelectionEvent::DismissEvent => self.state.picking = false,
                SelectionEvent::FilterEvent { enabled } => self.state.filters = enabled,
                SelectionEvent::TogglePicker => self.state.picking = !self.state.picking,
            }
        }
        self.refresh();
        Ok(serde_json::to_string(&self.state)?)
    }
}

impl FootprintChoiceSession {
    fn select(&mut self, pending: Option<Pending>, unassigned: bool) {
        self.state.picking = false;
        self.state.problem = None;
        self.pending = pending;
        // A failed check must leave the previous verified assignment intact.
        if self.pending.is_none() {
            self.verified = None;
            self.state.preview = None;
            self.state.choice = unassigned.then_some(Choice::Unassigned);
        }
    }

    fn compare(&mut self, part: &Part, comparison: Comparison) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        if let Some(problem) = validate(pending.row.as_ref(), part, &comparison) {
            self.state.problem = Some(problem);
            return;
        }
        self.state.problem = None;
        self.verified = Some(format!("{}:{}", comparison.library, comparison.name));
        self.state.preview = Some(pending.id);
        self.state.choice = pending.row.map(|_| Choice::Selected {
            id: pending.id,
            library: comparison.library,
            name: comparison.name,
        });
    }

    fn refresh(&mut self) {
        let state = &mut self.state;
        let initial = &self.initial;
        let mechanical = initial.mechanical;
        let applicable = !mechanical && !initial.power && initial.on_board;
        state.availability = if mechanical {
            Availability::Mechanical
        } else if applicable {
            Availability::Applicable
        } else {
            Availability::Inactive
        };
        state.request = self.pending.as_ref().filter(|_| !mechanical).map(|p| p.id);
        let empty = state.choice.is_none() && state.preview.is_none();
        let unresolved = ((applicable && empty) || (mechanical && initial.default_id.is_none()))
            && !state.library_default.is_empty();
        if unresolved {
            state.issue.clone_from(&initial.issue);
        } else {
            state.issue = None;
        }
        state.caption =
            if mechanical && !state.library_default.is_empty() && initial.default_id.is_some() {
                state.library_default.clone()
            } else if let Some(name) = self.verified.as_ref().filter(|_| !mechanical) {
                name.clone()
            } else if unresolved {
                if state.request.is_some() {
                    "Checking…".into()
                } else {
                    format!("Unresolved · {}", state.library_default)
                }
            } else {
                "Unassigned".into()
            };
        state.status = if state.request.is_some() {
            Status::Checking
        } else if applicable
            && empty
            && initial.default_id.is_some()
            && initial.issue.as_deref().is_none_or(str::is_empty)
        {
            Status::Blocked
        } else {
            Status::Ready
        };
    }
}

fn validate(row: Option<&Identity>, part: &Part, result: &Comparison) -> Option<Problem> {
    let mismatch = row.is_some_and(|row| {
        row.library != result.library || row.name != result.name || row.record != result.record
    }) || part
        .library
        .as_ref()
        .is_some_and(|name| !name.is_empty() && *name != result.library)
        || part.record != result.record;
    if mismatch {
        return Some(Problem::Message(
            "Error: The footprint changed. Search again to check its current pads.".into(),
        ));
    }
    if part.board_footprint {
        return Some(Problem::Message(
            "Error: Choose a standalone footprint. This one belongs to a board.".into(),
        ));
    }
    if part.kind == "unavailableFootprint" {
        return Some(Problem::Message(format!(
            "Error: {}",
            part.reason.as_deref().unwrap_or_default()
        )));
    }
    if part.kind != "footprint" {
        return Some(Problem::Message(
            "Error: The selected footprint is unavailable.".into(),
        ));
    }
    if result.check.mapping.as_ref().is_none_or(Vec::is_empty) {
        return Some(Problem::Mismatch);
    }
    if let Some(pins) = result
        .check
        .external_pins
        .as_ref()
        .filter(|pins| row.is_some() && !pins.is_empty())
    {
        return Some(Problem::Message(format!(
            "Error: PCB transfer cannot map off-board contacts {}.",
            pins.join(", ")
        )));
    }
    None
}

#[derive(Deserialize)]
struct Snapshot {
    state: SelectionResponse,
    issue: Option<String>,
}

#[derive(Serialize)]
enum ChooserCommand {
    #[serde(rename = "ToggleEvent")]
    TogglePicker,
    UnassignedEvent,
    DefaultEvent,
}

crate::instrument_view!(FootprintChooserView, Snapshot, ChooserCommand, render);

fn render(view: &Snapshot, send: Callback<ChooserCommand>) -> Element {
    let state = &view.state;
    let busy = matches!(state.status, Status::Checking);
    let default = !state.library_default.is_empty();
    let unassign = matches!(state.choice, Some(Choice::Selected { .. }))
        || (state.choice.is_none() && default);
    rsx! {
        section {
            aria_label:"PCB footprint",
            class:"sidebar-footprint",
            strong {"PCB footprint"}
            div {"{state.caption}"}
            if matches!(state.availability,Availability::Mechanical) && default {
                small {"Placement keeps the library footprint. Physical fit is unverified."}
                if let Some(issue)=state.issue.as_ref().filter(|s|!s.is_empty()) {p {"{issue}"}}
            }
            if matches!(state.availability,Availability::Applicable) {
                div {class:"pad-actions",
                    button {
                        r#type:"button",
                        aria_expanded:state.picking.to_string(),
                        disabled:busy && state.choice.is_none() && state.preview.is_none(),
                        onclick:move |_|send.call(ChooserCommand::TogglePicker),
                        if state.picking {"Cancel search"} else {"Choose footprint…"}
                    }
                    if unassign {
                        button {
                            r#type:"button",
                            onclick:move |_|send.call(ChooserCommand::UnassignedEvent),
                            "Unassign footprint"
                        }
                    }
                    if state.choice.is_some() && default {
                        button {
                            r#type:"button",
                            onclick:move |_|send.call(ChooserCommand::DefaultEvent),
                            "Use library default"
                        }
                    }
                }
                if state.picking {div {"data-rsx-slot":"picker"}}
                if busy {small {role:"status","Checking footprint…"}}
                if let Some(problem)=&state.problem {
                    div {role:"alert",
                        if let Problem::Message(message)=problem {"{message}"}
                        else {div {"data-rsx-slot":"problem"}}
                    }
                }
                if let Some(issue)=state.issue.as_ref().filter(|s|!s.is_empty()) {p {"{issue}"}}
                if state.preview.is_some() {
                    div {"data-rsx-slot":"preview"}
                    if let Some(issue)=view.issue.as_ref().filter(|s|!s.is_empty()) {p {"{issue}"}}
                    details {
                        summary {"Pin and pad mapping"}
                        div {"data-rsx-slot":"mapping"}
                    }
                }
            }
        }
    }
}
