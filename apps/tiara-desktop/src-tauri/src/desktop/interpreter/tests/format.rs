use super::{Check, Document, EditorState, Ordering, Path, Session};
use serde_json::{Value, json};

const OPEN: &str = "open_numerical_format";
const CHANGE: &str = "change_numerical_format";
const RUN: &str = "run_interpreter";
const APPLY: &str = "apply_interpreter_values";
type Invoke<'a> = dyn Fn(&str, Value) -> Result<Value, String> + 'a;

pub(super) fn verify(
    invoke: &Invoke<'_>,
    session: &Session,
    workspace: &EditorState<'_>,
    path: &Path,
) -> Check {
    invoke("new_interpreter", json!({}))?;
    invoke("interpreter_dirty", json!({"dirty":false}))?;
    let old = invoke(OPEN, json!({}))?;
    invoke("new_interpreter", json!({}))?;
    assert!(invoke(CHANGE, old).is_err());
    let mut input = invoke(OPEN, json!({}))?;
    let controls = &mut input["controls"];
    assert_eq!(controls["precision"], "4");
    assert_eq!(controls["allowComponentValues"], false);
    controls["notation"] = json!(1);
    controls["imaginary"] = json!(0);
    controls["precision"] = json!("invalid");
    controls["allowComponentValues"] = json!(true);
    let result = invoke(CHANGE, input.clone())?;
    assert_eq!(result["changed"], false);
    assert_eq!(result["permissionChanged"], false);
    assert!(!session.dirty());
    input["controls"]["precision"] = json!("13");
    let result = invoke(CHANGE, input.clone())?;
    assert_eq!(result["changed"], false);
    assert_eq!(result["permissionChanged"], true);
    assert!(!session.dirty());
    input["controls"]["precision"] = json!("2");
    input["controls"]["differentiationStep"] = json!("0.25");
    input["controls"]["integrationSubdivisions"] = json!("0");
    let partial = invoke(CHANGE, input.clone())?;
    assert_eq!(partial["changed"], true);
    assert!(
        partial["error"]
            .as_str()
            .is_some_and(|s| s.contains("subdivisions"))
    );
    assert!(session.dirty());
    invoke(CHANGE, json!({"session":input["session"],"controls":null}))?;
    assert!(invoke(CHANGE, input).is_err());
    let mut saved = invoke(OPEN, json!({}))?;
    assert_eq!(saved["controls"]["precision"], "2");
    assert_eq!(saved["controls"]["differentiationStep"], "0.01");
    assert_eq!(saved["controls"]["integrationSubdivisions"], "100");
    saved["controls"]["differentiationStep"] = json!("0.25");
    saved["controls"]["integrationSubdivisions"] = json!("24");
    let result = invoke(CHANGE, saved)?;
    assert!(result.get("error").is_none());
    let program = path.with_extension("ipr");
    let text = "x:=1/3; x=; 3*x; 1+j; D(sin(0))=";
    session.lock()?.save(&program, text)?;
    let reloaded = Document::open(program)?;
    let options = reloaded.options();
    assert_eq!(options.differentiation_step.to_bits(), 0.25_f64.to_bits());
    assert_eq!(options.integration_subdivisions, 24);
    let source = reloaded.program.source.clone();
    *session.lock()? = reloaded;
    let report = invoke(RUN, json!({"source":source,"evaluate":false}))?;
    assert_eq!(
        report["output"], "x = [0.33]\n1.00\n1.00+1.00i\nD(sin(0)) = [0.99]",
        "{report}"
    );
    design(invoke, workspace, path)?;
    permission(invoke, workspace)
}

fn design(invoke: &Invoke<'_>, workspace: &EditorState<'_>, path: &Path) -> Check {
    workspace.lock().map_err(|_| "lock")?.new_document(true);
    let owner = invoke("design_tool_open", json!({}))?["owner"].clone();
    let mut dialog = invoke(OPEN, json!({"owner":owner}))?;
    assert_eq!(dialog["controls"]["precision"], "4");
    assert_eq!(dialog["controls"]["allowComponentValues"], true);
    assert!(invoke(CHANGE, dialog.clone()).is_err());
    dialog["owner"] = owner.clone();
    dialog["controls"]["notation"] = json!(1);
    dialog["controls"]["precision"] = json!("3");
    invoke(CHANGE, dialog)?;
    let preview = invoke(
        "design_tool_preview",
        json!({
            "owner":owner,"procedure":{"title":"Value","inputs":[],"code":"R2:=1000/3\nR2="}
        }),
    )?;
    assert_eq!(preview["code"], "R2:=1000/3\nR2=[333.333]");
    assert_eq!(preview["changes"][0]["displayValue"], "333.333");
    assert_eq!(
        preview["changes"][0]["value"],
        (1000.0_f64 / 3.0).to_string()
    );
    let restarted = Session::with_design_path(path.to_owned());
    assert!(!restarted.allow_values.load(Ordering::Acquire));
    assert_eq!(restarted.design_format()?.real(2.5), "2.500");
    assert_eq!(invoke(OPEN, json!({}))?["controls"]["precision"], "2");
    let mut stale = invoke(OPEN, json!({"owner":owner}))?;
    stale["owner"] = owner;
    invoke("design_tool_open", json!({}))?;
    assert!(invoke(CHANGE, stale).is_err());
    Ok(())
}

fn permission(invoke: &Invoke<'_>, workspace: &EditorState<'_>) -> Check {
    let source = json!({"source":"R2:=1000/3; R2=","evaluate":false});
    let snapshot = || workspace.lock().map(|ws| ws.snapshot()).map_err(|_| "lock");
    let before = snapshot()?;
    let first = invoke(RUN, source.clone())?;
    assert_eq!(first["output"], "R2 = [333.33]");
    assert_eq!(
        first["proposal"]["changes"][0]["value"],
        (1000.0_f64 / 3.0).to_string()
    );
    assert_eq!(snapshot()?.parts, before.parts);
    let id = first["proposal"]["id"].clone();
    assert!(
        invoke(RUN, json!({"source":"R2", "evaluate":true}))?
            .get("proposal")
            .is_none()
    );
    assert!(invoke(APPLY, json!({"id":id})).is_err());
    let rejected = invoke(RUN, source.clone())?;
    let cancel = json!({"id":rejected["proposal"]["id"]});
    invoke("discard_interpreter_values", cancel.clone())?;
    assert!(invoke(APPLY, cancel.clone()).is_err());
    let next = invoke(RUN, source.clone())?;
    invoke("discard_interpreter_values", cancel)?;
    let apply = json!({"id": next["proposal"]["id"]});
    invoke(APPLY, apply.clone())?;
    assert!(invoke(APPLY, apply).is_err());
    assert_ne!(snapshot()?.parts, before.parts);
    let undo = workspace
        .lock()
        .map_err(|_| "lock")?
        .active_mut()
        .edit(crate::Edit::Undo {})?;
    assert_eq!(undo.parts, before.parts);
    let stale = invoke(RUN, source.clone())?;
    workspace.lock().map_err(|_| "lock")?.new_document(true);
    assert!(invoke(APPLY, json!({"id": stale["proposal"]["id"]})).is_err());
    let mut dialog = invoke(OPEN, json!({}))?;
    dialog["controls"]["allowComponentValues"] = json!(false);
    invoke(CHANGE, dialog)?;
    assert!(invoke(RUN, source)?.get("proposal").is_none());
    Ok(())
}
