//! A fresh, random window identity scopes a single attachment. Only the main
//! window publishes instrument views. Children can control their own view only.
use super::{MAIN, PREFIX, WRONG_PANE};
use serde::{Deserialize, Serialize};
use t2_bus::prelude::{Client, Path, RequestProtocol, ServerBuilder};
use tauri::{Emitter, Manager, Runtime, WebviewWindow};

#[derive(Default)]
pub(in crate::desktop) struct InstrumentWindows(
    std::sync::Mutex<std::collections::HashSet<String>>,
    tokio::sync::OnceCell<Client>,
);

impl InstrumentWindows {
    pub(super) fn register(&self, id: &str) -> Result<(), String> {
        self.0.lock().map_err(|_| WRONG_PANE)?.insert(id.to_owned());
        Ok(())
    }

    pub(super) fn remove(&self, id: &str) {
        if let Ok(mut active) = self.0.lock() {
            active.remove(id);
        }
    }
}

pub(super) fn is_instrument(id: &str) -> bool {
    id.strip_prefix("instrument-").is_some_and(|key| {
        key.len() == 32
            && key
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    })
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "type")]
pub(in crate::desktop) enum InstrumentMessage {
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
        destination: String,
    },
}

impl InstrumentMessage {
    const fn is_host_message(&self) -> bool {
        matches!(
            self,
            Self::InstrumentSnapshotResponse { .. } | Self::InstrumentUpdatedEvent { .. }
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
                .is_ok_and(|set| set.contains(&command.id))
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
    if !is_instrument(&id)
        || window.label() != sender
        || !window
            .state::<InstrumentWindows>()
            .0
            .lock()
            .map_err(|_| WRONG_PANE)?
            .contains(&id)
        || window.get_webview_window(&child).is_none()
    {
        return Err(WRONG_PANE.into());
    }
    let state = window.state::<InstrumentWindows>();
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
    fn instrument_identity_and_wire_names() -> Result<(), serde_json::Error> {
        assert!(is_instrument("instrument-0123456789abcdef0123456789abcdef"));
        assert!(!is_instrument(
            "instrument-0123456789abcdef0123456789abcde&"
        ));
        assert!(!is_instrument("document-1"));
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
