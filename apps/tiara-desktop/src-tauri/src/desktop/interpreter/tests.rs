use super::*;
type Check = Result<(), Box<dyn std::error::Error>>;

#[test]
fn edit_keeps_line_endings_bom_and_original_configuration_but_never_overwrites_a_newer_file()
-> Check {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("divider.ipr");
    let source = "\u{feff}Vin := 10;\r\nVin =\r\n";
    let config = "@ Configuration begin\r\n; numerical format\r\n0\r\n1\r\n0\r\n1\r\n4\r\n; math\r\n 1E-0002\r\n10\r\n2e-5\r\n5\r\n; drawing\r\n0\r\ns\r\nV\r\nt\r\nU\r\n\r\n0\r\n1\r\n50\r\n.@ Configuration end\r\n";
    let initial = format!("{source}{config}");
    std::fs::write(&path, &initial)?;
    let mut doc = Document::open(path.clone())?;
    doc.save(&path, "Vin := 10;\nVin =\n")?;
    assert_eq!(std::fs::read_to_string(&path)?, initial);
    doc.save(&path, "Vin := 12;\nVin =\n")?;
    assert_eq!(
        std::fs::read_to_string(&path)?,
        initial.replace("Vin := 10", "Vin := 12")
    );
    let saved = doc.program.clone();
    std::fs::write(&path, b"remote edit")?;
    assert!(doc.save(&path, "U := 5;").is_err());
    assert_eq!(std::fs::read(&path)?, b"remote edit");
    assert_eq!(doc.program, saved);
    let next = dir.path().join("other.ipr");
    assert!(doc.save(&next, "@ Configuration begin").is_err());
    assert!(!next.exists());
    doc.save(&next, "U := 5;")?;
    assert!(std::fs::read_to_string(&next)?.ends_with(config));
    assert_eq!(doc.path, Some(next));
    Ok(())
}

#[test]
fn a_pending_operation_owns_the_interpreter_and_stop_resets_between_runs() -> Check {
    let session = Session::default();
    let exit = ExitPending::default();
    let guard = session.begin(&exit)?;
    assert!(session.busy());
    assert!(session.begin(&exit).is_err());
    session.cancelled.store(true, Ordering::Release);
    assert!(
        execute("1+2", true, &session.cancelled)
            .diagnostic
            .is_some()
    );
    drop(guard);
    assert!(!session.busy());
    exit.0.store(true, Ordering::Release);
    assert!(session.begin(&exit).is_err());
    assert!(!session.busy());
    exit.0.store(false, Ordering::Release);
    let _next = session.begin(&exit)?;
    assert_eq!(execute("1+2", true, &session.cancelled).output, "3");
    Ok(())
}

#[cfg(feature = "ipc-tests")]
#[test]
fn editor_translates_the_whole_equation_then_the_interpreter_runs_it_only_on_request() -> Check {
    use serde_json::{Value, json};
    use tauri::{
        Manager, WebviewWindowBuilder,
        ipc::{CallbackFn, InvokeBody},
        test,
        webview::InvokeRequest,
    };
    let app = test::mock_builder()
        .manage(Session::default())
        .manage(ExitPending::default())
        .invoke_handler(tauri::generate_handler![
            super::translate_equation,
            super::run_interpreter,
            super::stop_interpreter,
            super::new_interpreter,
            super::interpreter_dirty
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
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    let session = app.state::<Session>();
    let original = "R=3\nU=12\nI=\\f(U,R)\n@ Interpreter configuration\nignored";
    let source = invoke("translate_equation", json!({"source":original}))?;
    assert!(
        source
            .as_str()
            .is_some_and(|s| s.contains("12") && !s.contains("ignored"))
    );
    assert!(!session.busy() && !session.dirty());
    assert!(session.lock()?.program.source.is_empty());
    invoke("new_interpreter", json!({}))?;
    invoke("interpreter_dirty", json!({"dirty":true}))?;
    assert!(session.dirty());
    let result = invoke("run_interpreter", json!({"source":source,"evaluate":false}))?;
    assert_eq!(
        result["output"].as_str().map(str::trim),
        Some("I = [4]"),
        "{result}"
    );
    assert!(result.get("diagnostic").is_none());
    let bad = invoke(
        "run_interpreter",
        json!({"source":"R := 10;\nU := UndefinedName;","evaluate":false}),
    )?;
    assert_eq!(bad["diagnostic"]["line"], 2);
    assert_eq!(bad["output"], "");
    assert!(!session.busy() && session.dirty());
    Ok(())
}
