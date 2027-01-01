//! A fresh, random window identity scopes a single attachment. Only the main
//! window publishes instrument views. Children can control their own view only.
use super::{MAIN, PREFIX, WRONG_PANE};
use serde::{Deserialize, Serialize};
use t2_bus::prelude::{Client, Path, RequestProtocol, ServerBuilder};
use tauri::{Emitter, Manager, Runtime, WebviewWindow};

#[derive(Default)]
pub(in crate::desktop) struct InstrumentWindows(
    std::sync::Mutex<std::collections::HashMap<String, String>>,
    tokio::sync::OnceCell<Client>,
);

impl InstrumentWindows {
    pub(super) fn register(&self, id: &str) -> Result<(), String> {
        self.0
            .lock()
            .map_err(|_| WRONG_PANE)?
            .insert(id.to_owned(), String::new());
        Ok(())
    }

    pub(super) fn owns(&self, group: &str, document: &str) -> bool {
        document.starts_with("document-")
            && self
                .0
                .lock()
                .is_ok_and(|windows| windows.get(group).is_some_and(|id| id == document))
    }

    pub(super) fn remove(&self, id: &str) {
        if let Ok(mut active) = self.0.lock() {
            active.remove(id);
        }
    }
}

pub(super) fn is_bus_window(id: &str) -> bool {
    id.strip_prefix("instrument-")
        .or_else(|| id.strip_prefix("editor-"))
        .is_some_and(|key| {
            key.len() == 32
                && key
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        })
}

use destination::WindowDestination;

// Serde generates empty field-name enums for the two variants that reject all fields.
#[allow(clippy::empty_enums)]
mod destination {
    use serde::{Deserialize, Serialize};
    #[derive(Clone, Deserialize, Serialize)]
    #[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
    pub(in crate::desktop) enum WindowDestination {
        Main {},
        New {},
        Window { id: String },
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "type")]
pub(in crate::desktop) enum InstrumentMessage {
    DocumentUpdatedEvent {
        view: serde_json::Value,
    },
    InstrumentSnapshotQuery,
    InstrumentSnapshotResponse {
        view: serde_json::Value,
    },
    InstrumentUpdatedEvent {
        view: serde_json::Value,
    },
    InstrumentControlCommand {
        control: serde_json::Value,
    },
    RedockInstrumentCommand,
    SelectWindowTabCommand {
        session: String,
    },
    MoveWindowTabCommand {
        session: String,
        destination: WindowDestination,
    },
}

impl InstrumentMessage {
    const fn is_host_message(&self) -> bool {
        matches!(
            self,
            Self::DocumentUpdatedEvent { .. }
                | Self::InstrumentSnapshotResponse { .. }
                | Self::InstrumentUpdatedEvent { .. }
        )
    }
}

#[derive(Deserialize, Serialize)]
struct DeliverInstrumentCommand {
    id: String,
    message: InstrumentMessage,
}

impl RequestProtocol for DeliverInstrumentCommand {
    type Rsp = Result<(), String>;
    fn prefix() -> &'static str {
        "instrument"
    }
}

async fn start_bus<R: Runtime>(app: tauri::AppHandle<R>) -> Result<Client, String> {
    let (server, connector) = ServerBuilder::new()
        .serve_memory()
        .build()
        .await
        .map_err(|e| e.to_string())?;
    let connector = connector.ok_or("Missing instrument bus connector")?;
    let receiver = connector.connect().await.map_err(|e| e.to_string())?;
    let sender = connector.connect().await.map_err(|e| e.to_string())?;
    let mut commands = receiver
        .serve::<DeliverInstrumentCommand>(Path::root())
        .await
        .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn(async move {
        let _server = server;
        while let Some((_, request, command)) = commands.recv().await {
            let child = format!("{PREFIX}{}", command.id);
            let target = if command.message.is_host_message() {
                child.as_str()
            } else {
                MAIN
            };
            let result = if app
                .state::<InstrumentWindows>()
                .0
                .lock()
                .is_ok_and(|set| set.contains_key(&command.id))
            {
                app.emit_to(target, "tiara:instrument", (command.id, command.message))
                    .map_err(|why| why.to_string())
            } else {
                Err(WRONG_PANE.into())
            };
            let _ = receiver
                .respond::<DeliverInstrumentCommand>(request, &result)
                .await;
        }
    });
    Ok(sender)
}

#[tauri::command]
pub(in crate::desktop) async fn instrument_message<R: Runtime>(
    window: WebviewWindow<R>,
    id: String,
    message: InstrumentMessage,
) -> Result<(), String> {
    let child = format!("{PREFIX}{id}");
    let sender = if message.is_host_message() {
        MAIN
    } else {
        child.as_str()
    };
    if !is_bus_window(&id)
        || window.label() != sender
        || !window
            .state::<InstrumentWindows>()
            .0
            .lock()
            .map_err(|_| WRONG_PANE)?
            .contains_key(&id)
        || window.get_webview_window(&child).is_none()
    {
        return Err(WRONG_PANE.into());
    }
    let state = window.state::<InstrumentWindows>();
    if let InstrumentMessage::DocumentUpdatedEvent { view } = &message {
        let session = view["session"].as_str().ok_or(WRONG_PANE)?;
        if !id.starts_with("editor-") {
            return Err(WRONG_PANE.into());
        }
        let mut windows = state.0.lock().map_err(|_| WRONG_PANE)?;
        for active in windows.values_mut() {
            if active == session {
                active.clear();
            }
        }
        session.clone_into(windows.get_mut(&id).ok_or(WRONG_PANE)?);
    }
    let client = state
        .1
        .get_or_try_init(|| start_bus(window.app_handle().clone()))
        .await?;
    client
        .request(Path::root(), &DeliverInstrumentCommand { id, message })
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_destinations() -> Result<(), serde_json::Error> {
        use serde_json::{from_value, json, to_value};
        for destination in [
            json!({"kind":"main"}),
            json!({"kind":"new"}),
            json!({"kind":"window","id":"editor-0123456789abcdef0123456789abcdef"}),
        ] {
            let message =
                json!({"type":"MoveWindowTabCommand","session":"pcb","destination":destination});
            assert_eq!(
                to_value(from_value::<InstrumentMessage>(message.clone())?)?,
                message
            );
        }
        for invalid in [
            json!({"kind":"window"}),
            json!({"kind":"main","id":"x"}),
            json!("new"),
        ] {
            assert!(from_value::<WindowDestination>(invalid).is_err());
        }
        Ok(())
    }

    #[test]
    fn instrument_identity_and_wire_names() -> Result<(), serde_json::Error> {
        assert!(is_bus_window("instrument-0123456789abcdef0123456789abcdef"));
        assert!(!is_bus_window(
            "instrument-0123456789abcdef0123456789abcde&"
        ));
        assert!(!is_bus_window("document-1"));
        for (name, host) in [
            ("InstrumentSnapshotQuery", false),
            ("InstrumentUpdatedEvent", true),
            ("InstrumentSnapshotResponse", true),
            ("RedockInstrumentCommand", false),
            ("InstrumentControlCommand", false),
        ] {
            let message: InstrumentMessage = serde_json::from_value(
                serde_json::json!({"type": name, "view": {}, "control": {}}),
            )?;
            assert_eq!(message.is_host_message(), host);
            assert_eq!(serde_json::to_value(message)?["type"], name);
        }
        Ok(())
    }
}
