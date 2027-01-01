use super::super::EquationCommand;
use super::{EquationSession, Mode};
use crate::memo_menu::{MemoShortcut, memo_shortcut};
use wasm_bindgen::prelude::*;
use web_sys::KeyboardEvent;

#[wasm_bindgen]
impl EquationSession {
    // Native clipboard shortcuts on the textarea work even when Clipboard API
    // permission is denied. Ctrl+C on an empty range first expands the selection.
    pub fn shortcut(
        &self,
        event: &KeyboardEvent,
        on_source: bool,
        empty_selection: bool,
    ) -> Result<Option<String>, JsError> {
        let key = event.key();
        let idle = self.view.operation.is_none();
        let editing = self.view.mode == Mode::Edit;
        let primary = event.ctrl_key() || event.meta_key();
        let alt = event.alt_key();
        let shift = event.shift_key();
        let shortcut = memo_shortcut(&key, primary, alt, shift);
        let mut prevent = true;
        let command = match shortcut {
            Some(MemoShortcut::Undo) => (editing && idle).then_some(EquationCommand::Undo),
            Some(MemoShortcut::Redo) => (editing && idle).then_some(EquationCommand::Redo),
            Some(MemoShortcut::SelectAll) => {
                (editing && idle).then_some(EquationCommand::SelectAll)
            }
            Some(kind) if on_source && idle => {
                prevent = false;
                (matches!(kind, MemoShortcut::Copy) && empty_selection)
                    .then_some(EquationCommand::SelectAll)
            }
            Some(MemoShortcut::Copy) => Some(EquationCommand::Copy),
            Some(MemoShortcut::Cut) => Some(EquationCommand::Cut),
            Some(MemoShortcut::Paste) => Some(EquationCommand::Paste),
            None => match key.as_str() {
                "Escape" => idle.then_some(EquationCommand::Close),
                "F5" => None,
                "n" | "N" if primary => (!alt && !shift && idle).then_some(EquationCommand::New),
                "o" | "O" if primary => (!alt && !shift && idle).then_some(EquationCommand::Open),
                "s" | "S" if primary => (!alt && idle).then_some(EquationCommand::Save),
                _ => return Ok(None),
            },
        };
        if prevent {
            event.prevent_default();
        }
        Ok(command.as_ref().map(serde_json::to_string).transpose()?)
    }
}
