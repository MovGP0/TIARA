use crate::Workspace;
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_circuit::spice_netlist;
use tiara_core::macro_file;
use tiara_simulation::analysis_request::{AcTransferSettings, Spacing};

#[test]
fn check_and_failed_build_leave_the_original_untouched() -> Result<(), Box<dyn std::error::Error>> {
    for (family, mode, coils) in [
        ("butterworth", "passive", 2),
        ("elliptic", "passive", 3),
        ("inversechebyshev", "active", 0),
    ] {
        check_family(family, mode, coils)?;
    }
    Ok(())
}

fn check_family(family: &str, mode: &str, coils: usize) -> Result<(), Box<dyn std::error::Error>> {
    let mut workspace = Workspace::default();
    let before = workspace.new_document(true);
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::check_filter_design,
            super::export_filter_macro,
            super::import_filter_dtb,
            super::export_filter_dtb,
            super::create_filter_schematic
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let send = |cmd: &str, body: Value| -> Result<Value, String> {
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
    let invoke = |cmd: &str, spec: &Value| send(cmd, json!({"spec": spec}));
    let check = "check_filter_design";
    let build = "create_filter_schematic";
    let spec = json!({
        "selectivity":"lowpass","approximation":family,"realisation":mode,
        "seriesFirst":true,"passDb":3,"stopDb":50,"edges":[10_000,100_000],
        "resistance":1000,"capacitance":1e-9,"startHz":1000,"stopHz":1e6
    });
    let preview = invoke(check, &spec)?;
    assert_eq!(preview["order"], 3);
    if family == "butterworth" {
        verify_amplifiers(&invoke, spec.clone())?;
        verify_dtb(&send, &spec)?;
    }
    let mut invalid = spec.clone();
    invalid["edges"] = json!([10000, 1000]);
    assert!(invoke(check, &invalid).is_err_and(|e| e.contains("increase")));
    invalid = spec.clone();
    invalid["approximation"] = json!("inversechebyshev");
    invalid["realisation"] = json!("passive");
    assert!(invoke(build, &invalid).is_err_and(|e| e.contains("Inverse Chebyshev")));
    let state = app.state::<Mutex<Workspace>>();
    let unchanged = state.lock().map_err(|_| "workspace lock")?.snapshot();
    assert_eq!(unchanged.documents.len(), before.documents.len());
    assert_eq!(unchanged.document_id, before.document_id);

    let created = invoke(build, &spec)?;
    assert_eq!(created["modified"], true);
    assert_eq!(created["canUndo"], false);
    let mut work = state.lock().map_err(|_| "workspace lock")?;
    let active = work.snapshot();
    assert_eq!(active.documents.len(), before.documents.len() + 1);
    assert_ne!(active.document_id, before.document_id);
    assert_eq!(
        active.parts.iter().filter(|part| part.kind == "L").count(),
        coils
    );
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("Lowpass.tsm");
    work.active_mut().save(&path)?;
    let opened = work.active_mut().open(&path)?;
    assert_eq!(opened.parts, active.parts);
    let prepared =
        work.active_mut()
            .prepare_analysis(crate::editor::AnalysisRequest::AcTransfer {
                settings: AcTransferSettings {
                    start_frequency: "10k".into(),
                    end_frequency: "100k".into(),
                    points: "10".into(),
                    sweep_type: Spacing::Linear,
                    ..AcTransferSettings::default()
                },
            })?;
    let restored = work.activate(&before.document_id)?;
    drop(work);
    assert_eq!(restored.modified, before.modified);
    assert_eq!(restored.parts, before.parts);
    assert_eq!(restored.wires, before.wires);
    check_reopened_filter(&path, &prepared.execute()?, &preview)
}

fn verify_amplifiers(
    invoke: &impl Fn(&str, &Value) -> Result<Value, String>,
    mut spec: Value,
) -> Result<(), Box<dyn std::error::Error>> {
    spec["realisation"] = json!("active");
    for amplifier in [
        json!({"type":"ideal"}),
        json!({"type":"standard"}),
        json!({"type":"spice","source":".SUBCKT IC 3 2 1\nE1 3 0 1 2 100000\n.ENDS","model":"IC","positive":"1","negative":"2","output":"3"}),
    ] {
        spec["amplifier"] = amplifier;
        let response = invoke("check_filter_design", &spec)?;
        assert_eq!(
            response["targetEdges"].is_array(),
            spec["amplifier"]["type"] != "ideal"
        );
        let saved = invoke("export_filter_macro", &spec)?;
        let text = saved.as_str().ok_or("missing TSM")?;
        let file = macro_file::decode(text.as_bytes())?;
        let interface = file
            .circuit
            .macro_interface()
            .ok_or("missing filter macro")?;
        assert_eq!(interface.terminals, ["IN", "OUT"]);
        assert!(file.circuit.parts().iter().any(|p| p.kind == "Macro"));
    }
    spec["amplifier"]["output"] = json!("1");
    for command in [
        "check_filter_design",
        "export_filter_macro",
        "create_filter_schematic",
    ] {
        assert!(invoke(command, &spec).is_err_and(|e| e.contains("exactly once")));
    }
    Ok(())
}

fn check_reopened_filter(
    path: &std::path::Path,
    run: &crate::editor::AnalysisRun,
    preview: &Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let draft = macro_file::read(path)?;
    let deck = spice_netlist::of(&draft.circuit, "TIARA analog filter");
    assert!(deck.wanting.is_empty());
    let markers = spice_netlist::output_markers(&draft.circuit)?;
    assert_eq!(markers.len(), 1);
    let output = markers[0].expression();
    let index = run
        .table
        .columns
        .iter()
        .position(|name| *name == output)
        .ok_or("missing output voltage")?;
    assert!((run.table.rows[0][index] - 10_f64.powf(-3. / 20.)).abs() < 1e-8);
    let text = preview["netlist"]
        .as_str()
        .ok_or("missing preview netlist")?;
    assert!(
        deck.lines
            .iter()
            .all(|card| text.lines().any(|line| card == line))
    );
    Ok(())
}

fn verify_dtb(
    send: &impl Fn(&str, Value) -> Result<Value, String>,
    spec: &Value,
) -> Result<(), String> {
    let save = "export_filter_dtb";
    let load = "import_filter_dtb";
    let bytes = send(save, json!({"spec":spec,"original":null}))?;
    let file = send(load, json!({"bytes":bytes}))?;
    assert_eq!(file["encoding"], "ADFDc");
    assert_eq!(file["order"], 3);
    assert_eq!(file["sections"].as_array().map(Vec::len), Some(2));
    assert_eq!(file["edges"], json!([10_000., 100_000.]));
    assert!(file["points"].as_array().is_some_and(|p| p.len() > 2));
    assert_eq!(send(save, json!({"spec":spec,"original":bytes}))?, bytes);
    let mut changed = spec.clone();
    changed["selectivity"] = json!("bandstop");
    changed["edges"] = json!([5000., 20_000., 40_000., 160_000.]);
    changed["passDb2"] = json!(1.);
    changed["stopDb2"] = json!(60.);
    let edited = send(save, json!({"spec":changed,"original":bytes}))?;
    let reopened = send(load, json!({"bytes":edited}))?;
    assert_eq!(reopened["selectivity"], "bandstop");
    assert_eq!(reopened["passDb2"], 1.);
    assert_eq!(reopened["stopDb2"], 60.);
    assert_eq!(reopened["edges"], changed["edges"]);
    assert_ne!(reopened["sections"], file["sections"]);
    assert!(send(load, json!({"bytes":[65,68]})).is_err());
    assert!(send(save, json!({"spec":spec,"original":[65,68]})).is_err());
    Ok(())
}
