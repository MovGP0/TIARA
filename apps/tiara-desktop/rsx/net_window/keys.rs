use wasm_bindgen::prelude::*;
use web_sys::KeyboardEvent;

#[wasm_bindgen]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NetlistFocus {
    Source,
    OtherEditable,
    Menu,
}

#[wasm_bindgen]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NetlistInputCommand {
    Close,
    Help,
    Print,
    SearchAgain,
    Find,
    Replace,
    SelectAll,
    Delete,
    Paste,
    Copy,
    Cut,
    Undo,
    BlockRedo,
    Save,
    Open,
    New,
    Suppress,
}

#[wasm_bindgen]
pub fn netlist_input(kind: &str) -> Option<NetlistInputCommand> {
    use NetlistInputCommand::{BlockRedo, Cut, Paste, Undo};
    match kind {
        "deleteByCut" => Some(Cut),
        "insertFromPaste" | "insertFromPasteAsQuotation" => Some(Paste),
        "historyUndo" => Some(Undo),
        "historyRedo" => Some(BlockRedo),
        _ => None,
    }
}

/// Keep native composition and unrelated fields' selection behavior intact.
/// Some unsupported browser accelerator variants must still be suppressed.
#[wasm_bindgen]
pub fn netlist_shortcut(
    event: &KeyboardEvent,
    focus: NetlistFocus,
    selected: bool,
) -> Option<NetlistInputCommand> {
    use NetlistInputCommand as Cmd;
    let key = event.key();
    let primary = event.ctrl_key() || event.meta_key();
    let plain = !event.alt_key() && !event.shift_key();
    let editable = focus == NetlistFocus::OtherEditable;
    if plain && !event.is_composing() {
        match key.as_str() {
            "F4" if event.ctrl_key() && !event.meta_key() => return Some(Cmd::Close),
            "F1" if !primary => return Some(Cmd::Help),
            "F3" if !primary => return Some(Cmd::SearchAgain),
            "Delete" if selected && !editable && (primary || focus == NetlistFocus::Source) => {
                return Some(Cmd::Delete);
            }
            _ => {}
        }
    }
    if !primary {
        return None;
    }
    let letter = key.to_ascii_lowercase();
    let command = match letter.as_str() {
        "p" if plain && !event.is_composing() => Cmd::Print,
        "f" if plain && !event.is_composing() => Cmd::Find,
        "r" if plain && !event.is_composing() => Cmd::Replace,
        "a" if plain && !event.is_composing() && !editable => Cmd::SelectAll,
        "v" if plain && !editable => Cmd::Paste,
        "c" if plain => Cmd::Copy,
        "x" if plain => Cmd::Cut,
        "z" if plain => Cmd::Undo,
        "z" | "y" if !event.alt_key() => Cmd::BlockRedo,
        "s" if plain => Cmd::Save,
        "n" if plain => Cmd::New,
        "o" if plain => Cmd::Open,
        "s" | "n" | "o" | "p" | "f" | "h" => Cmd::Suppress,
        _ => return None,
    };
    Some(command)
}
