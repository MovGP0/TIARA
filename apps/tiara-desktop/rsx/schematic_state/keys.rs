use super::Point;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The event carries independent DOM target, repeat, access and placement flags"
)]
struct KeyEvent {
    key: String,
    gesture: Option<Gesture>,
    mode: Mode,
    meter: Option<i64>,
    #[serde(default)]
    part: bool,
    repeat: bool,
    editable: bool,
    pending: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Gesture {
    Pan,
    Window,
    Marker,
    Selection,
    Component,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Window,
    Exam,
    Polygon,
    General,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum KeyCommand {
    Escape,
    Cancel,
    CancelTool,
    LeaveWindow,
    Ignore,
    Consume,
    Prevent,
    Finish,
    Undo,
    Fit,
    Zoom { factor: f64 },
    Place,
    Move { delta: Point },
    Cursor { delta: Point },
    Select { id: i64 },
}

impl KeyEvent {
    fn command(&self) -> KeyCommand {
        use KeyCommand::{Cancel, CancelTool, Consume, Ignore, LeaveWindow, Prevent};
        let escape = self.key == "Escape";
        if matches!(self.mode, Mode::Window) {
            return match (escape, self.gesture.is_some()) {
                (true, true) => CancelTool,
                (true, false) => LeaveWindow,
                (false, true) => Consume,
                (false, false) => Ignore,
            };
        }
        match self.gesture {
            Some(Gesture::Marker) => return if escape { CancelTool } else { Consume },
            Some(Gesture::Component | Gesture::Selection) => {
                return if escape { Cancel } else { Consume };
            }
            _ => {}
        }
        if let Some(id) = self.meter
            && (self.key == "Enter" || (self.part && self.key == " "))
        {
            return if self.repeat {
                Consume
            } else {
                KeyCommand::Select { id }
            };
        }
        if self.editable && matches!(self.mode, Mode::Polygon) {
            match self.key.as_str() {
                "Backspace" => return KeyCommand::Undo,
                "Enter" if self.repeat => return Consume,
                "Enter" => return KeyCommand::Finish,
                _ => {}
            }
        }
        let (x, y) = match self.key.as_str() {
            "Escape" => return KeyCommand::Escape,
            "Home" => return KeyCommand::Fit,
            "+" | "=" => return KeyCommand::Zoom { factor: 1.25 },
            "-" => return KeyCommand::Zoom { factor: 0.8 },
            _ if matches!(self.mode, Mode::Exam) => return Ignore,
            " " if self.pending => return Prevent,
            "Enter" if self.pending => return KeyCommand::Place,
            "ArrowLeft" => (-1.0, 0.0),
            "ArrowRight" => (1.0, 0.0),
            "ArrowUp" => (0.0, -1.0),
            "ArrowDown" => (0.0, 1.0),
            _ => return Ignore,
        };
        let delta = Point { x, y };
        if !self.editable {
            Ignore
        } else if self.pending {
            KeyCommand::Cursor { delta }
        } else {
            KeyCommand::Move { delta }
        }
    }
}

#[wasm_bindgen]
pub fn schematic_key(input: &str) -> Result<String, JsError> {
    let event: KeyEvent = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&event.command())?)
}
