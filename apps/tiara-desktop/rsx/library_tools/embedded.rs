use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct File {
    name: String,
    kind: String,
    checksum: String,
}

impl File {
    fn can_save(&self) -> bool {
        let Some((base, extension)) = self.name.rsplit_once('.') else {
            return false;
        };
        if base.is_empty() {
            return false;
        }
        let extension = extension.to_ascii_lowercase();
        match self.kind.as_str() {
            "font" => matches!(extension.as_str(), "ttf" | "otf"),
            "datasheet" => extension == "pdf",
            "model" => super::model_extension(&extension),
            _ => false,
        }
    }
}

#[derive(Deserialize)]
struct Verification {
    bytes: u64,
    display: String,
    legacy: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum FileCommand {
    Save,
    Verify,
}

#[derive(Deserialize)]
struct Snapshot {
    file: File,
    pending: Option<FileCommand>,
    verification: Option<Verification>,
    saved: Option<bool>,
    error: String,
}

crate::instrument_view!(EmbeddedFileView, Snapshot, FileCommand, render);

fn render(view: &Snapshot, send: Callback<FileCommand>) -> Element {
    let file = &view.file;
    let pending = view.pending.is_some();
    let message = match (&view.pending, view.saved) {
        (Some(FileCommand::Verify), _) => "Verifying…",
        (Some(FileCommand::Save), _) => "Saving…",
        (None, Some(true)) => "Copy saved.",
        (None, Some(false)) => "Save cancelled.",
        (None, None) => "",
    };
    rsx! {
        div {
            class:"embedded-file",
            role:"group",
            aria_label:"{file.name}",
            div {strong {bdi {"{file.name}"}} " · {file.kind}"}
            div {class:"parts-actions",
                button {
                    r#type:"button",
                    disabled:pending,
                    onclick:move |_|send.call(FileCommand::Verify),
                    "Verify"
                }
                if file.can_save() {
                    button {
                        r#type:"button",
                        disabled:pending,
                        onclick:move |_|send.call(FileCommand::Save),
                        "Save copy…"
                    }
                }
            }
            small {"Checksum " code {if file.checksum.is_empty() {"Unavailable"} else {"{file.checksum}"}}}
            if !view.error.is_empty() {small {role:"alert","{view.error}"}}
            else if view.verification.is_some() || !message.is_empty() {
                small {role:"status",
                    if let Some(result)=&view.verification {
                        span {class:result.legacy.then_some("legacy-check"),
                            if result.legacy {"Legacy KiCad checksum matched · limited integrity check"} else {"Verified"}
                            " · {result.display} "
                            if result.bytes==1 {"byte"} else {"bytes"}
                        }
                        if !message.is_empty() {" · "}
                    }
                    "{message}"
                }
            }
        }
    }
}
