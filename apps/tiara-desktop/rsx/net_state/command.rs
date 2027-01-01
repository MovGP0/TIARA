use super::{NetlistSession, clear_reports, copy, dialog, field, flag, put, same, selected};
use js_sys::Object;
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Kind {
    Analyze,
    Text,
    Transient,
    AcTransfer,
    Temperature,
    DcTransfer,
    AcNodalVoltages,
    SelectAll,
    Compile,
    Erc,
    Noise,
    DcNodalVoltages,
    Find,
    FindReplacement,
    Replace,
    Cut,
    Copy,
    Paste,
    Delete,
    BeginParameters,
    SearchAgain,
    RequestClose,
    CancelQuestion,
    DiscardQuestion,
    SaveAs,
    Save,
    New,
    OpenFile,
    ReadOpen,
    Undo,
    OpenFind,
    OpenReplace,
    CloseFind,
    BeginOptions,
    BeginMode,
    BeginPrinterSetup,
    BeginPrint,
    Help,
    ToggleWarnings,
}

impl Kind {
    pub(super) const fn nodal(self) -> bool {
        matches!(self, Self::AcNodalVoltages | Self::DcNodalVoltages)
    }
    pub(super) const fn configured(self) -> bool {
        matches!(
            self,
            Self::Transient | Self::Temperature | Self::AcTransfer | Self::DcTransfer
        )
    }
    pub(super) const fn sweep(self) -> bool {
        self.configured() || matches!(self, Self::Analyze | Self::Noise)
    }
    pub(super) const fn validates(self) -> bool {
        self.nodal() || self.sweep() || matches!(self, Self::Compile | Self::Erc)
    }
    pub(super) const fn keeps_selection(self) -> bool {
        self.validates() || matches!(self, Self::Help | Self::ToggleWarnings)
    }
    pub(super) const fn mode(self) -> &'static str {
        match self {
            Self::Analyze => "analysis",
            Self::AcNodalVoltages => "AC",
            _ => "DC",
        }
    }
    fn enabled(self, session: &NetlistSession, command: &JsValue) -> bool {
        if !session.active() {
            return false;
        }
        let info = session.info();
        let search = field(&info, "search");
        match self {
            Self::BeginParameters => session.editable(),
            Self::Help => session.ready() && flag(&info, "helpAvailable"),
            Self::BeginPrint => session.ready() && flag(&info, "printAvailable"),
            Self::BeginPrinterSetup => session.ready() && flag(&info, "printerSetupAvailable"),
            Self::Undo => session.ready() && (flag(&info, "canUndo") || !session.idle()),
            Self::Find => session.ready() && flag(&search, "open"),
            Self::FindReplacement => session.ready() && flag(&search, "replaceOpen"),
            Self::Replace => session.editable() && flag(&search, "replaceOpen"),
            Self::SearchAgain => session.ready() && flag(&search, "againEnabled"),
            Self::Cut | Self::Copy | Self::Paste | Self::Delete => {
                let range = field(&field(command, "source"), "selection");
                session.ready()
                    && (self == Self::Copy || session.editable())
                    && (self == Self::Paste || field(&range, "start") != field(&range, "end"))
            }
            Self::RequestClose
            | Self::CancelQuestion
            | Self::DiscardQuestion
            | Self::SaveAs
            | Self::Save
            | Self::New
            | Self::OpenFile
            | Self::ReadOpen
            | Self::Text => true,
            _ => session.ready(),
        }
    }
}

#[wasm_bindgen]
pub struct NetlistCommand {
    pub(super) kind: Kind,
    pub(super) command: JsValue,
    pub(super) sequence: u32,
    pub(super) preserved: JsValue,
    pub(super) control: bool,
}

#[wasm_bindgen]
impl NetlistSession {
    pub fn edit(&mut self, text: &JsValue, selection: &JsValue) -> Option<NetlistCommand> {
        if !self.editable() {
            return None;
        }
        let change = Object::new();
        put(&change, "body", text);
        put(&change, "pendingEdits", self.pending() + 1.0);
        put(&change, "error", "");
        put(&change, "restoredSelection", JsValue::NULL);
        put(&change, "selected", JsValue::NULL);
        self.publish(&change);
        let command = Object::new();
        put(&command, "type", "text");
        put(&command, "text", text);
        if selection.is_object() {
            put(&command, "selection", selection);
        }
        Some(self.queue(Kind::Text, command.into(), false))
    }

    pub fn command(&mut self, command: JsValue) -> Option<NetlistCommand> {
        let kind: Kind =
            serde_json::from_value(field(&command, "type").as_string()?.into()).ok()?;
        if !kind.enabled(self, &command) {
            return None;
        }
        let change = Object::new();
        put(&change, "busy", true);
        put(&change, "error", "");
        put(&change, "restoredSelection", JsValue::NULL);
        if kind.validates() {
            clear_reports(&change);
            if kind == Kind::Analyze || (kind.configured() && flag(&command, "settings")) {
                put(&change, "transfer", field(&self.snapshot, "transfer"));
            }
        }
        self.publish(&change);
        Some(self.queue(kind, command, true))
    }

    pub fn action(&self, job: &NetlistCommand) -> Result<Object, JsError> {
        if job.control {
            self.drained()?;
        }
        let info = self.info();
        let source = field(&job.command, "source");
        if source.is_object() && !same(&source, &info, &["text", "generation"]) {
            return Err(JsError::new(
                "This netlist selection is no longer current. Select the source again.",
            ));
        }
        if (job.kind == Kind::SelectAll || job.kind.validates())
            && !same(&job.command, &info, &["text", "generation"])
        {
            return Err(JsError::new(
                "This netlist source is no longer current. Select the source again.",
            ));
        }
        let action = dialog::action(&info, "change");
        put(&action, "command", &job.command);
        Ok(action)
    }

    pub fn caret(&mut self, verb: &str) -> JsValue {
        let source = field(&self.snapshot, "selected");
        if source.is_object() {
            return source;
        }
        let info = self.info();
        let matches = self.body() == field(&info, "text");
        if verb != "parameters" && (self.pending() > 0.0 || !matches) {
            self.update("error", format!("Set the netlist caret before {verb}."));
            return JsValue::NULL;
        }
        let range = if matches {
            copy(&field(&info, "selection"))
        } else {
            let empty = Object::new();
            put(&empty, "start", 0);
            put(&empty, "end", 0);
            empty
        };
        selected(&self.body(), &info, &range).into()
    }
    pub fn reject(&mut self, job: &NetlistCommand, error: &JsValue) {
        let change = Object::new();
        put(&change, "error", error);
        put(&change, "exitRequested", false);
        if job.kind == Kind::Analyze {
            put(&change, "transfer", JsValue::NULL);
        }
        for source in [&job.preserved, &field(&job.command, "source")] {
            if source.is_object() && self.current(source) {
                put(&change, "restoredSelection", field(source, "selection"));
            }
        }
        self.publish(&change);
    }
    pub fn finish(&mut self, job: &NetlistCommand) {
        if job.control {
            self.update("busy", false);
        } else {
            self.update("pendingEdits", self.pending() - 1.0);
        }
    }
}

impl NetlistSession {
    fn queue(&mut self, kind: Kind, command: JsValue, control: bool) -> NetlistCommand {
        self.sequence = self.sequence.wrapping_add(1);
        let preserved = if kind.keeps_selection() {
            field(&self.snapshot, "selected")
        } else {
            JsValue::NULL
        };
        NetlistCommand {
            kind,
            command,
            sequence: self.sequence,
            preserved,
            control,
        }
    }
}
