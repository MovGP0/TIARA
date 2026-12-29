use super::super::with_workspace;
use crate::Workspace;
use crate::editor::exam_manager::{Command as PanelAction, Navigation};
use crate::editor::lesson::{Command, Control, Prepared};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn lesson_handles_handover_fault_measurements_grading_and_an_independent_retry() -> Checked {
    let mut workspace = Workspace::default();
    let original = workspace.new_document(true);
    let owner = original.interactive_owner;
    workspace.exam_manager(&owner, None, PanelAction::Panel(Navigation::Toggle))?;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![super::lesson])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |before: &Value, action: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "lesson".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(
                    json!({"owner":owner,"token":before["token"],"action":action}),
                ),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    let opened = invoke(&Value::Null, json!({"type":"open"}))?;
    // Substitute only the file picker. Everything else goes through Tauri IPC.
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/training/Divider.tiara-exam");
    let state = app.state::<Mutex<Workspace>>();
    let load = Command::Control(Control::Load);
    let token = opened["token"].as_str();
    with_workspace(&state, |w| w.lesson_folder(&owner, token, &load))?;
    let prepared = Prepared::prepare(load, None, Some(&path))?;
    let author = serde_json::to_value(with_workspace(&state, |w| {
        w.finish_lesson_action(&owner, token, prepared)
    })?)?;
    assert_eq!(author["set"]["tasks"][1]["kind"]["type"], "troubleshooting");
    let start = |mode: &str| json!({"type":"start","set":author["set"],"student":"Ada","mode":mode,"code":"teacher-code"});
    let first = invoke(&author, start("exam"))?;
    assert!(invoke(&author, start("exam")).is_err());
    let answer = submit_choice(&first, &invoke)?;
    let fault = invoke(&answer, json!({"type":"select","index":1}))?;
    check_fault(&fault)?;
    let identified = invoke(
        &fault,
        json!({"type":"submit","answer":{"type":"troubleshooting","ids":[3]}}),
    )?;
    let dc = invoke(&identified, json!({"type":"select","index":2}))?;
    let current_answer = invoke(
        &dc,
        json!({"type":"submit","answer":{"type":"dc","value":10.0/(1000.0 + 1000.0),"unit":"A"}}),
    )?;
    let ac = invoke(&current_answer, json!({"type":"select","index":3}))?;
    let solved = invoke(
        &ac,
        json!({"type":"submit","answer":{"type":"ac","value":10.0/2.0,"phase":360,"unit":"V"}}),
    )?;
    assert!(invoke(&solved, json!({"type":"review","code":"teacher-code"})).is_err());
    let finished = invoke(&solved, json!({"type":"finish"}))?;
    assert_eq!(finished["stage"], "finished");
    assert!(finished.get("report").is_none() && finished.get("view").is_none());
    assert!(invoke(&finished, json!({"type":"review","code":"bad-code"})).is_err());
    assert!(invoke(&finished, json!({"type":"select","index":0})).is_err());
    let report = invoke(&finished, json!({"type":"review","code":"teacher-code"}))?;
    assert_eq!(report["report"]["possible"], 50);
    assert_eq!(report["report"]["earned"], 50.0 - 10.0 / 10.0);
    let again = invoke(&report, json!({"type":"back"}))?;
    assert_eq!(again["set"], author["set"]);
    let training = invoke(&again, start("training"))?;
    assert_eq!(training["view"]["penalty"], 0);
    let task = invoke(&training, json!({"type":"select","index":2}))?;
    let wrong = invoke(
        &task,
        json!({"type":"submit","answer":{"type":"dc","value":2.5,"unit":"V"}}),
    )?;
    assert_eq!(wrong["view"]["feedback"], false);
    let current = with_workspace(&state, |w| Ok(w.snapshot()))?;
    assert_eq!(current.document_id, original.document_id);
    assert_eq!(current.modified, original.modified);
    Ok(())
}

fn submit_choice(
    first: &Value,
    invoke: &impl Fn(&Value, Value) -> Result<Value, String>,
) -> Checked<Value> {
    assert_eq!(first["stage"], "student");
    assert_eq!(first["view"]["nextPenalty"], 10);
    for hidden in [
        "teacher-code",
        "Check the value of R1",
        "Divider.tsm",
        "Multiply 10 V",
        "expected",
        "examManager",
        "correct",
    ] {
        assert!(!first.to_string().contains(hidden), "{hidden}");
    }
    for action in ["back", "close", "reset", "load", "browse"] {
        assert!(invoke(first, json!({"type":action})).is_err());
    }
    assert!(invoke(first, json!({"type":"reveal","index":0,"confirm":false})).is_err());
    let hint = invoke(first, json!({"type":"reveal","index":0,"confirm":true}))?;
    assert_eq!(hint["view"]["penalty"], 10);
    let index = hint["view"]["choices"]
        .as_array()
        .ok_or("no choices")?
        .iter()
        .position(|text| text == "2.5 V")
        .ok_or("missing answer")?;
    let answer = invoke(
        &hint,
        json!({"type":"submit","answer":{"type":"choice","index":index}}),
    )?;
    assert!(answer["view"]["feedback"].is_null());
    Ok(answer)
}

fn check_fault(fault: &Value) -> Checked {
    let r1 = fault["sheet"]["parts"]
        .as_array()
        .ok_or("missing circuit")?
        .iter()
        .find(|part| part["label"] == "R1")
        .ok_or("missing R1")?;
    assert_eq!(r1["value"], "1k");
    assert!(!fault.to_string().contains("3k"));
    let readings = fault["measurements"]
        .as_str()
        .ok_or("missing measurements")?;
    assert!(
        readings
            .lines()
            .any(|line| line.starts_with("V(") && line.ends_with("2.500000")),
        "{readings}"
    );
    Ok(())
}
