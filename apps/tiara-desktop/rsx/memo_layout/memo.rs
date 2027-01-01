use js_sys::{Function, JsString};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
enum Direction {
    #[default]
    None,
    Forward,
    Backward,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default)]
struct Selection {
    start: u32,
    end: u32,
    direction: Direction,
}

impl Selection {
    fn parse(input: &str, body: &JsString) -> Result<Self, JsError> {
        serde_json::from_str::<Self>(input)
            .ok()
            .filter(|range| range.start <= range.end && range.end <= body.length())
            .ok_or_else(|| JsError::new("The text selection is no longer valid."))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
enum Mode {
    View,
    Edit,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
enum Format {
    Tina,
    Plain,
}

// Keep the original UTF-16 code units even during incomplete keyboard input.
// JS strings are immutable, so the history can share them with the editor.
#[derive(Clone)]
struct Fragment {
    body: JsString,
    range: Selection,
    format: Format,
}

struct Edit {
    before: Fragment,
    after: Fragment,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    mode: Mode,
    revision: u32,
    range: Selection,
    text_format: Format,
    can_undo: bool,
    can_redo: bool,
}

#[wasm_bindgen]
pub struct TextMemoSession {
    current: Fragment,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    mode: Mode,
    revision: u32,
    dirty: bool,
}

impl TextMemoSession {
    fn commit(&mut self, next: Fragment, mode: Mode) -> bool {
        let changed = self.current.body != next.body || self.current.format != next.format;
        if changed {
            self.undo.push(Edit {
                before: self.current.clone(),
                after: next.clone(),
            });
            self.redo.clear();
        }
        self.dirty |= next.range != self.current.range;
        self.current = next;
        if changed || mode != self.mode {
            self.mode = mode;
            self.advance();
        }
        changed
    }

    const fn advance(&mut self) {
        self.revision += 1;
        self.dirty = true;
    }

    fn splice(&self, value: &JsString, end: u32, format: Format) -> Fragment {
        let start = self.current.range.start;
        let caret = start + value.length();
        let body = &self.current.body;
        Fragment {
            body: body
                .slice(0, start)
                .concat(value)
                .concat(&body.slice(end, body.length())),
            range: Selection {
                start: caret,
                end: caret,
                direction: Direction::None,
            },
            format,
        }
    }
}

#[wasm_bindgen]
impl TextMemoSession {
    #[wasm_bindgen(constructor)]
    pub fn new(body: JsString, format: &str) -> Result<Self, JsError> {
        Ok(Self {
            current: Fragment {
                body,
                range: Selection::default(),
                format: serde_json::from_str(format)?,
            },
            undo: Vec::new(),
            redo: Vec::new(),
            mode: Mode::Edit,
            revision: 0,
            dirty: true,
        })
    }

    pub fn body(&self) -> JsString {
        self.current.body.clone()
    }

    pub fn snapshot(&mut self) -> Result<Option<String>, JsError> {
        if !self.dirty {
            return Ok(None);
        }
        self.dirty = false;
        Ok(Some(serde_json::to_string(&Snapshot {
            mode: self.mode,
            revision: self.revision,
            range: self.current.range,
            text_format: self.current.format,
            can_undo: self.mode == Mode::Edit && !self.undo.is_empty(),
            can_redo: self.mode == Mode::Edit && !self.redo.is_empty(),
        })?))
    }

    pub fn select(&mut self, selection: &str) -> Result<(), JsError> {
        let range = Selection::parse(selection, &self.current.body)?;
        self.dirty |= range != self.current.range;
        self.current.range = range;
        Ok(())
    }

    pub fn change_mode(&mut self, mode: &str) -> Result<(), JsError> {
        let next: Mode = serde_json::from_str(mode)?;
        if self.mode != next {
            self.mode = next;
            self.advance();
        }
        Ok(())
    }

    pub fn input(&mut self, body: JsString, selection: &str) -> Result<bool, JsError> {
        if self.mode == Mode::View {
            return Ok(false);
        }
        let range = Selection::parse(selection, &body)?;
        Ok(self.commit(
            Fragment {
                body,
                range,
                format: self.current.format,
            },
            self.mode,
        ))
    }

    pub fn check(&self, body: &JsString, captured: &str, editing: bool) -> Result<(), JsError> {
        let state: Snapshot = serde_json::from_str(captured)?;
        if (editing && self.mode == Mode::View)
            || self.mode != state.mode
            || self.revision != state.revision
            || &self.current.body != body
            || self.current.range != state.range
            || self.current.format != state.text_format
        {
            return Err(JsError::new(
                "The text draft, selection or mode changed. Repeat the command.",
            ));
        }
        Ok(())
    }

    pub fn replace(&mut self, value: &JsString) {
        let next = self.splice(value, self.current.range.end, self.current.format);
        self.commit(next, self.mode);
    }

    pub fn load(&mut self, body: JsString, mode: &str) -> Result<bool, JsError> {
        Ok(self.commit(
            Fragment {
                body,
                range: Selection::default(),
                format: Format::Tina,
            },
            serde_json::from_str(mode)?,
        ))
    }

    pub fn insert(&mut self, template: &JsString, validate: &Function) -> Result<bool, JsValue> {
        if self.mode == Mode::View {
            return Ok(false);
        }
        let next = self.splice(template, self.current.range.start, Format::Tina);
        validate.call1(&JsValue::UNDEFINED, &next.body)?;
        Ok(self.commit(next, self.mode))
    }

    pub fn undo(&mut self) -> bool {
        if self.mode == Mode::Edit
            && let Some(edit) = self.undo.pop()
        {
            self.current = edit.before.clone();
            self.redo.push(edit);
            self.advance();
            return true;
        }
        false
    }

    pub fn redo(&mut self) -> bool {
        if self.mode == Mode::Edit
            && let Some(edit) = self.redo.pop()
        {
            self.current = edit.after.clone();
            self.undo.push(edit);
            self.advance();
            return true;
        }
        false
    }
}
