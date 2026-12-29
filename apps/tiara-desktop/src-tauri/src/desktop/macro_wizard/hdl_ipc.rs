use super::super::with_workspace;
use crate::editor::macro_wizard::Loaded;
use crate::{Edit, Workspace};
use serde_json::{Value, json};
use std::{fs, sync::Mutex};
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_circuit::schematic_document::Point;

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

const INVERTER: &str = "entity Cell is port (D: in bit; Q: out bit); end Cell;
architecture rtl of Cell is begin Q <= not D after 2 ns; end rtl;";
const VERILOG: &str = "module Cell(input D, output Q); assign Q = ~D; endmodule";

// Substitute native file selection only. Each source must be self-contained
// after Save, even when both files have been removed from the computer.
fn placed(language: &str, code: &str) -> Checked<(Workspace, u32)> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join(if language == "verilog" {
        "Cell.v"
    } else {
        "Cell.vhdl"
    });
    fs::write(&path, code)?;
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let owner = editor.wizard_context(&editor.interactive_owner())?;
    let draft = serde_json::to_value(editor.start_wizard(owner, Loaded::read(&path)?)?)?;
    assert_eq!(draft[format!("{language}Inputs")], json!([true, false]));
    assert_eq!(draft["mustEmbed"], true);
    let spec = serde_json::from_value(json!({
        "token":draft["token"],"choice":0,"name":"Cell","embed":true,"device":null,
        "pins":[{"name":"Q","terminal":1},{"name":"D","terminal":0}]
    }))?;
    editor.save_wizard(&spec, &path.with_extension("tsm"))?;
    let placement = editor.place_wizard(
        draft["token"].as_str().ok_or("missing token")?,
        Point::default(),
    )?;
    let id = placement.parts[0].id.number();
    editor.edit(Edit::Select { id: Some(id) })?;
    Ok((workspace, id))
}

#[test]
fn vhdl_edit_recompiles_keeps_the_interface_and_is_one_undo_operation() -> Checked {
    edit(
        "vhdl",
        INVERTER,
        &INVERTER.replace("2 ns", "7 ns"),
        &[
            INVERTER.replace("not D", "Missing"),
            INVERTER.replace("Cell", "Different"),
            INVERTER.replace("D: in bit; Q: out bit", "Q: out bit; D: in bit"),
            INVERTER.replace("Q: out", "Q: buffer"),
        ],
    )
}

#[test]
fn verilog_edit_checks_module_and_language_before_commit_and_undo() -> Checked {
    edit(
        "verilog",
        VERILOG,
        &VERILOG.replace("~D", "D"),
        &[
            VERILOG.replace("~D", "Missing"),
            VERILOG.replace("Cell", "cell"),
            VERILOG.replace("input D, output Q", "output Q, input D"),
            VERILOG.replace('D', "d"),
        ],
    )
}

fn edit(language: &str, original: &str, edited: &str, invalid_programs: &[String]) -> Checked {
    let (workspace, id) = placed(language, original)?;
    let owner = workspace.active().interactive_owner();
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::begin_macro_properties,
            super::preview_macro_properties,
            super::commit_macro_properties
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, body: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(body),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    let begin = || invoke("begin_macro_properties", json!({"owner":owner,"id":id}));
    let draft = begin()?;
    assert_eq!(draft["storage"], language);
    assert_eq!(draft[language], original);
    let other = if language == "vhdl" {
        "verilog"
    } else {
        "vhdl"
    };
    assert!(draft.get(other).is_none());
    let request = |text: &str| {
        json!({"spec":{
            "token":draft["token"],"name":draft["name"],"label":"IC",
            "parameters":"","embed":false,"device":null,(language):text
        }})
    };
    let mut mixed = request(edited);
    mixed["spec"][other] = json!(edited);
    assert!(invoke("commit_macro_properties", mixed.clone()).is_err());
    mixed["spec"][language] = Value::Null;
    assert!(invoke("commit_macro_properties", mixed).is_err());
    for invalid in invalid_programs {
        assert!(
            invoke("preview_macro_properties", request(invalid)).is_err(),
            "{invalid}"
        );
        assert!(
            invoke("commit_macro_properties", request(invalid)).is_err(),
            "{invalid}"
        );
    }
    let preview = invoke("preview_macro_properties", request(edited))?;
    assert_eq!(preview["part"]["pins"], draft["preview"]["part"]["pins"]);
    let after = invoke("commit_macro_properties", request(edited))?;
    assert_eq!(after["parts"][0]["id"], id);
    assert_eq!(after["symbols"][0]["hdlSource"], language);
    assert!(invoke("commit_macro_properties", request(original)).is_err());
    let saved = begin()?;
    assert_eq!(saved[language], edited);
    assert_eq!(saved["label"], "IC");
    with_workspace(&app.state::<Mutex<Workspace>>(), |w| {
        w.active_mut().edit(Edit::Undo {})
    })?;
    let previous = begin()?;
    assert_eq!(previous[language], original);
    assert_eq!(previous["label"], draft["label"]);
    Ok(())
}
