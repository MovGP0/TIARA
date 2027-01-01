//! Own the flowchart draft and build exactly one revision-bound request at a time.
//! Native code remains responsible for editing the graph and generating firmware.
pub mod blocks;
mod commands;
mod presentation;

use blocks::{Block, Fields, Kind, PALETTE};
use commands::{Action, EditorCommand};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chart {
    session: String,
    revision: u32,
    version: Option<u32>,
    link: Option<Link>,
    dirty: bool,
    name: String,
    target: String,
    can_undo: bool,
    can_redo: bool,
    notice: String,
    problem: String,
    generated: Option<Value>,
    blocks: Vec<Block>,
    connections: Vec<Value>,
}

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    id: u64,
    component: String,
    frequency_hz: f64,
}

#[wasm_bindgen]
pub struct FlowSession {
    chart: Chart,
    selected: Option<u64>,
    place: Option<Kind>,
    draft: Option<Fields>,
    prompt: Option<Action>,
    queue: VecDeque<Action>,
    error: String,
}

impl FlowSession {
    fn selected(&self) -> Option<&Block> {
        self.selected
            .and_then(|id| self.chart.blocks.iter().find(|block| block.id == id))
    }

    fn queue(
        &mut self,
        action: Option<Action>,
        save_first: bool,
        can_apply: bool,
    ) -> Result<(), String> {
        if !can_apply && (save_first || matches!(action, Some(Action::Save))) {
            return Err(self.chart.reselect());
        }
        self.error.clear();
        self.prompt = None;
        if (save_first || matches!(action, None | Some(Action::Save | Action::SaveAs)))
            && let (Some(draft), Some(block)) = (&self.draft, self.selected())
        {
            let updates = block.changes(draft, &self.chart.target)?;
            self.queue.extend(updates);
            if self.queue.is_empty() {
                self.draft = None;
            }
        }
        if save_first {
            self.queue.push_back(Action::Save);
        }
        self.queue.extend(action);
        Ok(())
    }

    fn handle(&mut self, command: EditorCommand, can_apply: bool) -> Result<(), String> {
        match command {
            EditorCommand::Dismiss => self.error.clear(),
            EditorCommand::Cancel => self.prompt = None,
            EditorCommand::Place { index } => {
                self.place = index.and_then(|i| PALETTE.get(i).copied());
            }
            EditorCommand::Select { id } => {
                self.selected = id;
                self.error.clear();
            }
            EditorCommand::Edit { draft } => {
                self.draft = draft;
                self.error.clear();
            }
            EditorCommand::Escape => {
                if self.place.take().is_none() {
                    if self.draft.take().is_none() {
                        self.selected = None;
                    }
                    self.error.clear();
                }
            }
            EditorCommand::Apply => self.queue(None, false, can_apply)?,
            EditorCommand::Confirm { save } => {
                if let Some(mut action) = self.prompt.take() {
                    action.discard();
                    self.queue(Some(action), save, can_apply)?;
                }
            }
            EditorCommand::Add { x, y } => {
                if let Some(kind) = self.place {
                    self.queue(
                        Some(Action::Add {
                            x,
                            y,
                            block: kind.initial(),
                        }),
                        false,
                        can_apply,
                    )?;
                }
            }
            EditorCommand::Native(action) => {
                if action.leaving() && (self.chart.dirty || self.draft.is_some()) {
                    self.prompt = Some(action);
                } else {
                    self.queue(Some(action), false, can_apply)?;
                }
            }
        }
        Ok(())
    }

    fn accept(&mut self, action: &Action, next: Chart) {
        match action {
            Action::Open { .. } | Action::OpenMcu { .. } | Action::New { .. } => {
                self.draft = None;
                self.selected = None;
                self.place = None;
            }
            Action::Add { .. } => {
                self.selected = next
                    .blocks
                    .iter()
                    .find(|new| !self.chart.blocks.iter().any(|old| old.id == new.id))
                    .map(|block| block.id);
                self.place = None;
            }
            Action::Move { id, .. } => self.selected = Some(*id),
            Action::Label { .. } | Action::Update { .. } => {
                // Leave the text intact when an update succeeds but its label fails.
                if !matches!(self.queue.front(), Some(Action::Label { .. })) {
                    self.draft = None;
                }
            }
            _ => {
                self.selected = self
                    .selected
                    .filter(|id| next.blocks.iter().any(|block| block.id == *id));
            }
        }
        self.chart = next;
    }

    fn response(&self, was_dirty: bool, closed: bool) -> Result<String, JsError> {
        let draft = self.draft.is_some();
        let request = self.queue.front().map(|action| {
            json!({
                "session":self.chart.session,
                "revision":self.chart.revision,
                "action":action
            })
        });
        let linked = self.chart.link.is_some() && matches!(self.queue.front(), Some(Action::Save));
        Ok(serde_json::to_string(&json!({
            "request":request,"closed":closed,"linked":linked,
            "flush":linked || self.queue.front().is_some_and(Action::leaving),
            "draft":(draft!=was_dirty).then_some(draft)
        }))?)
    }

    fn dispatch(
        &mut self,
        command: EditorCommand,
        can_apply: bool,
    ) -> Result<Option<String>, JsError> {
        if !self.queue.is_empty() {
            return Ok(None);
        }
        let dirty = self.draft.is_some();
        if let Err(message) = self.handle(command, can_apply) {
            self.error = message;
        }
        self.response(dirty, false).map(Some)
    }
}

#[wasm_bindgen]
impl FlowSession {
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str) -> Result<Self, JsError> {
        Ok(Self {
            chart: serde_json::from_str(source)?,
            selected: None,
            place: None,
            draft: None,
            prompt: None,
            queue: VecDeque::new(),
            error: String::new(),
        })
    }

    pub fn snapshot(&self, can_apply: bool) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.presentation(can_apply))?)
    }

    pub fn command(&mut self, command: &str, can_apply: bool) -> Result<Option<String>, JsError> {
        self.dispatch(serde_json::from_str(command)?, can_apply)
    }

    pub fn shortcut(
        &mut self,
        event: &web_sys::KeyboardEvent,
        can_apply: bool,
    ) -> Result<Option<String>, JsError> {
        self.key_command(event)
            .map_or_else(|| Ok(None), |command| self.dispatch(command, can_apply))
    }

    pub fn replied(&mut self, reply: &str) -> Result<String, JsError> {
        let next: Option<Chart> = serde_json::from_str(reply)?;
        let dirty = self.draft.is_some();
        let action = self
            .queue
            .pop_front()
            .ok_or_else(|| JsError::new("Unexpected flowchart reply"))?;
        let close = matches!(action, Action::Close { .. });
        if let Some(chart) = next {
            self.accept(&action, chart);
        } else {
            // A cancelled native dialog abandons the remainder, including pending close.
            self.queue.clear();
        }
        self.response(dirty, close)
    }

    pub fn rejected(&mut self, reason: &str) {
        self.queue.clear();
        reason.clone_into(&mut self.error);
    }
}
