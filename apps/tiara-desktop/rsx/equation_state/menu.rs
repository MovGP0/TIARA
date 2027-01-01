use super::EquationSession;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct MenuQuery {
    formats: Vec<(Picture, String, String)>,
    services: Vec<Service>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Picture {
    Bmp,
    Jpg,
    Emf,
    Svg,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Service {
    Open,
    Save,
    Export,
    Mathcad,
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum FileCommand {
    New,
    Open,
    Save,
    Export(Picture),
    Worksheet,
}

fn entry(id: &str, label: &str, disabled: bool, command: FileCommand) -> Value {
    json!({ "id": id, "label": label, "disabled": disabled, "command": command })
}

#[wasm_bindgen]
impl EquationSession {
    pub fn file_menu(&self, input: &str) -> Result<String, JsError> {
        let MenuQuery { formats, services } = serde_json::from_str(input)?;
        let busy = self.view.operation.is_some();
        let unavailable = |service| busy || !services.contains(&service);
        let mut formats = formats
            .into_iter()
            .map(|(format, id, label)| entry(&id, &label, false, FileCommand::Export(format)))
            .collect::<Vec<_>>();
        if services.contains(&Service::Mathcad) {
            formats.push(entry(
                "MathCadMnu",
                "MathCad…",
                false,
                FileCommand::Worksheet,
            ));
        }
        let save = unavailable(Service::Save);
        Ok(json!({
            "id": "EEFileMnu",
            "label": "File",
            "accelerator": 0,
            "items": [
                entry("EENewMnu", "New", busy, FileCommand::New),
                entry("EEOpenMnu", "Open…", unavailable(Service::Open), FileCommand::Open),
                entry("EESaveMnu", "Save", save, FileCommand::Save),
                entry("EESaveAsMnu", "Save As…", save, FileCommand::Save),
                {
                    "id": "EEExportMnu",
                    "label": "Export",
                    "disabled": unavailable(Service::Export),
                    "children": formats,
                }
            ],
        })
        .to_string())
    }
}
