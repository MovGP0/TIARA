//! Text entry operations. A request reserves the entry synchronously, including
//! while an OS dialog owns focus. Only successful submission or cancellation
//! closes the entry. Draft ownership is checked again after every native wait.
mod ports;
mod selection;

use js_sys::{JsString, Promise};
use ports::{Ports, Snapshot};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise};

const EDIT: &str = "Edit";
const VIEW: &str = "View";

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum TextActionCommand {
    Accept,
    Cancel,
    Help,
    Copy,
    Cut,
    Paste,
    Save,
    Open,
    View,
    Insert,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Running,
    Closed,
}

#[wasm_bindgen]
pub struct TextActionSession {
    session: String,
    phase: Rc<Cell<Phase>>,
    clipboard: bool,
    files: bool,
    help: bool,
}

#[wasm_bindgen]
impl TextActionSession {
    #[wasm_bindgen(constructor)]
    pub fn new(session: String, clipboard: bool, files: bool, help: bool) -> Self {
        Self {
            session,
            phase: Rc::new(Cell::new(Phase::Idle)),
            clipboard,
            files,
            help,
        }
    }

    pub fn busy(&self) -> bool {
        self.phase.get() == Phase::Running
    }

    pub fn available(&self) -> bool {
        self.phase.get() == Phase::Idle
    }

    pub fn allows(&self, command: TextActionCommand) -> bool {
        use TextActionCommand::{Copy, Cut, Help, Open, Paste, Save};
        self.available()
            && match command {
                Copy | Cut | Paste => self.clipboard,
                Save | Open => self.files,
                Help => self.help,
                _ => true,
            }
    }

    pub fn execute(&self, command: TextActionCommand, ports: Ports) -> Promise {
        if !self.allows(command) {
            return idle();
        }
        let operation = match Operation::prepare(command, &ports) {
            Ok(Some(operation)) => operation,
            Ok(None) => return idle(),
            Err(reason) => {
                ports.error(&reason);
                return idle();
            }
        };
        self.phase.set(Phase::Running);
        ports.busy(true);
        ports.error(&JsValue::from_str(""));

        // Dispatch before yielding so native pickers retain the user gesture.
        let first = operation.start(&self.session, &ports).map(JsFuture::from);
        let phase = Rc::clone(&self.phase);
        let session = self.session.clone();
        future_to_promise(async move {
            let result = async {
                let response = first?.await?;
                operation.apply(&session, &ports, &response).await
            }
            .await;
            match (operation, result) {
                (Operation::Cancel, _) => {
                    phase.set(Phase::Closed);
                    ports.close(false);
                }
                (Operation::Accept, Ok(())) => {
                    phase.set(Phase::Closed);
                    ports.close(true);
                }
                (_, result) => {
                    if let Err(reason) = result {
                        ports.error(&reason);
                    }
                    phase.set(Phase::Idle);
                }
            }
            ports.busy(false);
            Ok(JsValue::UNDEFINED)
        })
    }
}

fn idle() -> Promise {
    Promise::resolve(&JsValue::UNDEFINED)
}

enum Operation {
    Accept,
    Cancel,
    Help,
    Copy(JsString),
    Cut(Snapshot, JsString),
    Paste(Snapshot),
    Save(Snapshot),
    Open(Snapshot),
    View(Snapshot),
}

impl Operation {
    fn prepare(command: TextActionCommand, ports: &Ports) -> Result<Option<Self>, JsValue> {
        use TextActionCommand as Command;
        let operation = match command {
            Command::Accept => {
                let invalid = ports.invalid(&ports.body());
                if !invalid.is_undefined() {
                    return Err(invalid);
                }
                Self::Accept
            }
            Command::Cancel => Self::Cancel,
            Command::Help => Self::Help,
            Command::Copy => {
                let text = ports.selected(&ports.body(), &ports.range())?;
                if text.length() == 0 {
                    return Ok(None);
                }
                Self::Copy(text)
            }
            Command::Insert => {
                if ports.insert()? {
                    ports.error(&JsValue::from_str(""));
                }
                return Ok(None);
            }
            Command::Save => Self::Save(ports.memo().snapshot()),
            Command::Open => Self::Open(ports.memo().snapshot()),
            Command::Cut | Command::Paste | Command::View => {
                let captured = ports.memo().snapshot();
                if captured.mode() != EDIT {
                    return Ok(None);
                }
                match command {
                    Command::Cut => {
                        let text = ports.selected(&captured.text(), &captured.selection())?;
                        if text.length() == 0 {
                            return Ok(None);
                        }
                        Self::Cut(captured, text)
                    }
                    Command::Paste => Self::Paste(captured),
                    _ => Self::View(captured),
                }
            }
        };
        Ok(Some(operation))
    }

    fn start(&self, session: &str, ports: &Ports) -> Result<Promise, JsValue> {
        match self {
            Self::Cancel | Self::Accept | Self::Help => ports.submit(session),
            Self::Copy(text) | Self::Cut(_, text) => ports.write(session, text),
            Self::Paste(_) | Self::Open(_) => ports.read(session),
            Self::View(captured) => ports.preview(session, &captured.text(), &captured.format()),
            Self::Save(captured) => {
                let body = captured.text();
                ports.validate(&body)?;
                ports.choose(session, &body)
            }
        }
    }

    #[allow(
        clippy::future_not_send,
        reason = "The editor callbacks and JS promises belong to the webview thread"
    )]
    async fn apply(&self, session: &str, ports: &Ports, response: &JsValue) -> Result<(), JsValue> {
        match self {
            Self::Cut(captured, _) => ports.memo().replace(captured, &JsString::from("")),
            Self::View(captured) => {
                let memo = ports.memo();
                memo.current(captured)?;
                ports.show(response)?;
                memo.change_mode(VIEW)
            }
            Self::Paste(captured) if !response.is_null() => {
                let replacement = ports.replacement(captured, response)?;
                ports.memo().replace(captured, &replacement)
            }
            Self::Save(captured) if !response.is_null() => {
                ports.memo().unchanged(captured)?;
                JsFuture::from(ports.write(session, response)?).await?;
                Ok(())
            }
            Self::Open(captured) if !response.is_null() => {
                load_file(session, ports, captured, response).await
            }
            _ => Ok(()),
        }
    }
}

#[allow(
    clippy::future_not_send,
    reason = "The preview callbacks and JS promises belong to the webview thread"
)]
async fn load_file(
    session: &str,
    ports: &Ports,
    captured: &Snapshot,
    response: &JsValue,
) -> Result<(), JsValue> {
    let source = ports.source(response)?;
    let memo = ports.memo();
    memo.unchanged(captured)?;
    if captured.mode() == EDIT {
        return memo.load(captured, &source, &captured.mode());
    }
    let render = async |format: &str| {
        JsFuture::from(ports.preview(session, &source, &JsValue::from_str(format))?).await
    };
    match render("Tina").await {
        Ok(content) => {
            memo.load(captured, &source, &captured.mode())?;
            ports.show(&content)
        }
        Err(reason) => {
            // A malformed source remains editable only if this entry still owns it.
            render("Plain").await?;
            memo.load(captured, &source, &JsValue::from_str(EDIT))?;
            Err(reason)
        }
    }
}
