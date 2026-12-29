use crate::editor::macro_wizard::linked_tests::{path, place};
use crate::{Edit, Workspace};
use serde_json::{Value, json};
use std::{fs, sync::Mutex};
use tauri::{
    Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{self, MockRuntime},
    webview::InvokeRequest,
};
use tiara_circuit::schematic_document::Point;

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

struct Client {
    app: tauri::App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
    id: u32,
}

impl Client {
    fn divider(file: &str, resolve: bool) -> Checked<Self> {
        let mut workspace = Workspace::default();
        workspace.new_document(false);
        let editor = workspace.active_mut();
        let library = path(file);
        let id = place(editor, &library)?;
        if resolve {
            let target = editor.spice_target(&editor.interactive_owner(), id)?;
            editor.apply_spice_refresh(target.read(&library)?)?;
            let placed = editor.edit(Edit::Place {
                kind: "V".into(),
                at: Point::new(-8, 3),
            })?;
            let pins = placed.parts[1].pin_places();
            editor.edit(Edit::Place {
                kind: "GND".into(),
                at: pins[1].1,
            })?;
            for (name, from) in placed.parts[0].pin_places() {
                let to = match name {
                    "Plus" => pins[0].1,
                    "Minus" => pins[1].1,
                    "Out" => from.moved(0, 2),
                    _ => return Err("unexpected divider pin".into()),
                };
                editor.edit(Edit::Wire { from, to })?;
            }
            editor.edit(Edit::Select { id: Some(id) })?;
        }
        // Even while editing, the model must come from the captured snapshot.
        fs::remove_file(library)?;
        let app = test::mock_builder()
            .manage(Mutex::new(workspace))
            .manage(Mutex::new(crate::ComponentLibrary::default()))
            .invoke_handler(tauri::generate_handler![
                super::current_macro_source,
                super::macro_shapes,
                super::preview_macro,
                super::begin_block_wizard,
                super::stage_block,
                super::place_new_macro,
                crate::desktop::enter_macro_scope,
                crate::desktop::leave_macro_scope,
                super::begin_macro_properties,
                super::preview_macro_properties,
                super::commit_macro_properties,
                super::discard_macro_wizard,
                crate::desktop::snapshot,
                crate::desktop::netlist
            ])
            .build(test::mock_context(test::noop_assets()))?;
        let window =
            WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
        Ok(Self { app, window, id })
    }

    fn invoke(&self, command: &str, body: Value) -> Result<Value, String> {
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url::Url::parse("http://tauri.localhost").map_err(|why| why.to_string())?,
            body: InvokeBody::Json(body),
            headers: tauri::http::HeaderMap::new(),
            invoke_key: test::INVOKE_KEY.to_owned(),
        };
        test::get_ipc_response(&self.window, request)
            .map_err(|why| why.to_string())?
            .deserialize()
            .map_err(|why| why.to_string())
    }

    fn begin(&self, sheet: &Value) -> Result<Value, String> {
        self.invoke(
            "begin_macro_properties",
            json!({"owner":sheet["interactiveOwner"], "id":self.id}),
        )
    }

    fn check_divider(&self, high: f64) -> Checked<()> {
        let deck = self.invoke("netlist", json!({}))?;
        let text = deck.as_str().ok_or("missing netlist")?;
        for (resistor, ohms) in [("R1", high), ("R2", 1000.)] {
            let prefix = format!("RXM{}_{resistor} ", self.id);
            let value = text
                .lines()
                .find(|line| line.starts_with(&prefix))
                .and_then(|line| line.split_whitespace().nth(3))
                .ok_or_else(|| format!("Missing {resistor} in {text}"))?
                .parse::<f64>()?;
            assert!((value - ohms).abs() < 1e-10, "{text}");
        }
        Ok(())
    }
}

#[test]
fn current_macro_source_uses_only_the_open_block_and_expires_on_leave() -> Checked<()> {
    let client = Client::divider("wizard-current.lib", false)?;
    let outer = client.invoke("snapshot", json!({}))?;
    let owner = json!({"owner":outer["interactiveOwner"]});
    assert!(
        client
            .invoke("current_macro_source", owner.clone())
            .is_err()
    );
    let block = client.invoke("begin_block_wizard", owner)?;
    client.invoke(
        "stage_block",
        json!({"token":block["token"],
        "spec":{"name":"Driver","top":"","right":"Y","left":"A","bottom":""}}),
    )?;
    client.invoke(
        "place_new_macro",
        json!({"token":block["token"],"at":{"x":80,"y":50}}),
    )?;
    let inner = client.invoke("enter_macro_scope", json!({}))?;
    let draft = client.invoke(
        "current_macro_source",
        json!({"owner":inner["interactiveOwner"]}),
    )?;
    assert_eq!(draft["current"], true);
    assert_eq!(draft["choices"][0]["terminals"], json!(["Y", "A"]));
    let shapes = client.invoke("macro_shapes", json!({"token":draft["token"],"choice":0}))?;
    assert!(shapes.as_array().is_some_and(|rows| {
        rows.iter()
            .all(|s| s["pins"].as_array().is_some_and(|p| p.len() == 2))
    }));
    let preview = json!({"spec":{"token":draft["token"],"choice":0,"embed":true,"name":"Copy",
        "device":null,"pins":[{"name":"IN","terminal":1},{"name":"OUT","terminal":0}]}});
    assert_eq!(
        client.invoke("preview_macro", preview.clone())?["part"]["value"],
        "Copy"
    );
    client.invoke("leave_macro_scope", json!({}))?;
    assert!(client.invoke("preview_macro", preview).is_err());
    Ok(())
}

fn changes(draft: &Value) -> Value {
    json!({"spec": {
        "token":draft["token"], "name":"Adjusted", "label":"AMP",
        "parameters":"high=2k", "embed":true, "device":null
    }})
}

#[test]
fn macro_properties_preview_retry_embed_undo_and_reopen() -> Checked<()> {
    let client = Client::divider("properties.lib", true)?;
    let before = client.invoke("snapshot", json!({}))?;
    let draft = client.begin(&before)?;
    assert_eq!(draft["storage"], "linked");
    assert_eq!(draft["name"], "Passive");
    assert!(
        draft["defaults"]
            .as_str()
            .is_some_and(|s| s.contains("high=3k"))
    );
    assert!(!draft.to_string().contains(".SUBCKT"));
    let edit = changes(&draft);
    let mut invalid = edit.clone();
    invalid["spec"]["parameters"] = json!("undeclared=2k");
    assert!(client.invoke("commit_macro_properties", invalid).is_err());
    let preview = client.invoke("preview_macro_properties", edit.clone())?;
    assert_eq!(preview["part"]["value"], "Adjusted");
    assert_eq!(preview["part"]["label"], "AMP1");
    assert_eq!(preview["symbol"]["available"], true);
    assert_eq!(
        client.invoke("snapshot", json!({}))?["parts"],
        before["parts"]
    );
    client.check_divider(3000.)?;

    let accepted = client.invoke("commit_macro_properties", edit.clone())?;
    assert!(client.invoke("commit_macro_properties", edit).is_err());
    assert_eq!(accepted["selected"], json!([client.id]));
    assert_eq!(accepted["parts"][0]["value"], "Adjusted");
    // The new default prefix must not rename an addressable instance.
    assert_eq!(accepted["parts"][0]["label"], "U1");
    assert_eq!(accepted["parts"][0]["pins"], before["parts"][0]["pins"]);
    assert_eq!(accepted["wires"], before["wires"]);
    assert!(accepted["spiceLink"].is_null());
    client.check_divider(2000.)?;

    let state = client.app.state::<Mutex<Workspace>>();
    super::with_editor(&state, |editor| editor.edit(Edit::Undo {}))?;
    let undone = client.invoke("snapshot", json!({}))?;
    assert_eq!(undone["parts"], before["parts"]);
    assert_eq!(undone["spiceLink"], before["spiceLink"]);
    client.check_divider(3000.)?;
    let saved = path("properties-reopened.tsm");
    super::with_editor(&state, |editor| {
        editor.edit(Edit::Redo {})?;
        editor.save(&saved)?;
        editor.open(&saved)?;
        editor.edit(Edit::Select {
            id: Some(client.id),
        })
    })?;
    fs::remove_file(saved)?;
    let reopened = client.invoke("snapshot", json!({}))?;
    assert_eq!(reopened["parts"], accepted["parts"]);
    let persisted = client.begin(&reopened)?;
    assert_eq!(persisted["storage"], "embedded");
    assert_eq!(persisted["label"], "AMP");
    assert_eq!(persisted["parameters"], "high=2k");
    assert_eq!(persisted["defaults"], draft["defaults"]);
    client.check_divider(2000.)
}

#[test]
fn macro_properties_refuse_unresolved_embedding_and_cancel_across_tabs() -> Checked<()> {
    let client = Client::divider("properties-unresolved.lib", false)?;
    let before = client.invoke("snapshot", json!({}))?;
    assert!(client.begin(&json!({"interactiveOwner":"stale"})).is_err());
    let draft = client.begin(&before)?;
    assert_eq!(draft["storage"], "unresolved");
    let mut edit = changes(&draft);
    edit["spec"]["parameters"] = draft["parameters"].clone();
    assert!(
        client
            .invoke("commit_macro_properties", edit.clone())
            .is_err_and(|why| why.contains("Resolve the SPICE library"))
    );
    edit["spec"]["embed"] = json!(false);
    client.invoke("preview_macro_properties", edit.clone())?;
    let state = client.app.state::<Mutex<Workspace>>();
    super::with_workspace(&state, |workspace| Ok(workspace.new_document(false)))?;
    assert!(
        client
            .invoke("commit_macro_properties", edit.clone())
            .is_err()
    );
    client.invoke("discard_macro_wizard", json!({"token":draft["token"]}))?;
    let original = before["documentId"]
        .as_str()
        .ok_or("missing original tab")?;
    super::with_workspace(&state, |workspace| workspace.activate(original))?;
    assert!(client.invoke("commit_macro_properties", edit).is_err());
    let after = client.invoke("snapshot", json!({}))?;
    assert_eq!(after["parts"], before["parts"]);
    assert_eq!(after["spiceLink"], before["spiceLink"]);
    Ok(())
}
