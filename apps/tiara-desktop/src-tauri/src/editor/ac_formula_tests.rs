//! Run actual sweeps through the editor, including preview, project persistence,
//! replay, and the same result-page transactions used by the desktop commands.
use super::{
    AcDiagram, AcTransferSettings, AnalysisRequest, AnalysisRun, Editor, Spacing, native_example,
    rlc_single_mode, run,
};
use crate::{
    Edit, ResultPageAction,
    editor::post_processor::{Request, Response},
};
use serde_json::{Value, json};
use std::f64::consts::TAU;

type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn request(editor: &Editor, id: &str, changes: &Value) -> Test<Request> {
    let source = editor.result_pages.by_id(id).ok_or("Missing source")?;
    let mut json = json!({
        "id":id, "name":editor.result_pages.name(id), "sampleRevision":source.sample_revision,
        "plot":0, "selected":[], "definitions":[], "preview":false
    });
    for (key, value) in changes.as_object().ok_or("Missing fields")? {
        json[key] = value.clone();
    }
    Ok(serde_json::from_value(json)?)
}

fn apply(editor: &mut Editor, id: &str, changes: &Value) -> Test<Response> {
    let prepared = request(editor, id, changes)?.capture(editor)?.calculate()?;
    Ok(prepared.apply(editor)?)
}

fn low_pass() -> Test<(Editor, AnalysisRun)> {
    let mut editor = Editor::default();
    editor.open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/ac/RC.tsm"))?;
    let settings = AcTransferSettings {
        start_frequency: "10".into(),
        end_frequency: "1k".into(),
        points: "31".into(),
        sweep_type: Spacing::Linear,
        // A Nyquist projection has no frequency axis. Formula references
        // must still resolve against the original phasors and Hz grid.
        diagrams: vec![AcDiagram::Nyquist],
        ..AcTransferSettings::default()
    };
    let page = run(&mut editor, AnalysisRequest::AcTransfer { settings })?;
    Ok((editor, page))
}

fn expression(name: &str, text: &str) -> Value {
    json!({"name":name, "expression":text})
}

fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() < 1e-9 * want.abs().max(1.0),
        "{got} vs {want}"
    );
}

fn check_rc(pages: &[AnalysisRun]) -> Test {
    let [transfer, magnitude, lag, source] = pages else {
        return Err(format!(
            "Missing functions {:?}",
            pages
                .iter()
                .map(|p| (&p.title, &p.processing.errors))
                .collect::<Vec<_>>()
        )
        .into());
    };
    assert_eq!(
        transfer.table.columns,
        ["frequency", "Real(Transfer)", "Imag(Transfer)"]
    );
    assert_eq!(magnitude.table.columns, ["frequency", "Amplitude [V]"]);
    assert_eq!(lag.table.columns, ["frequency", "Lag [deg]"]);
    let rows = &source.table.rows;
    assert_eq!(rows.len(), 31);
    for page in [transfer, magnitude, lag] {
        assert_eq!(page.table.rows.len(), rows.len());
        let plot = &page.plots.as_ref().ok_or("Missing plot")?[0];
        assert!(!plot.logarithmic);
        assert_eq!(plot.x_label, "Frequency [Hz]");
        assert_eq!(plot.curves.len(), page.table.columns.len() - 1);
        for (i, row) in page.table.rows.iter().enumerate() {
            assert_eq!(row[0].to_bits(), rows[i][0].to_bits());
            for (j, curve) in plot.curves.iter().enumerate() {
                assert_eq!(curve.points[i], Some([row[0], row[j + 1]]));
            }
        }
    }
    for (i, row) in rows.iter().enumerate() {
        let w = TAU * row[0] * 500.0 * 1e-6;
        let real = 0.5 / w.mul_add(w, 1.0);
        close(transfer.table.rows[i][1], real);
        close(transfer.table.rows[i][2], -w * real);
        close(magnitude.table.rows[i][1], 5.0 / w.hypot(1.0));
        close(lag.table.rows[i][1], -w.atan().to_degrees());
    }
    Ok(())
}

#[test]
fn ac_preview_is_atomic_and_rc_project_recomputes_complex_dependencies() -> Test {
    let (mut editor, source) = low_pass()?;
    let id = &source.id;
    let original = editor
        .result_pages
        .snapshot(id)
        .ok_or("Missing page")?
        .clone();
    let transfer = expression("Transfer", "V(2)/V(1)");
    let result = apply(
        &mut editor,
        id,
        &json!({"preview":true, "definitions":[transfer]}),
    )?;
    let Response::Preview {
        points,
        unit,
        imaginary: Some(imag),
        logarithmic: Some(false),
    } = result
    else {
        return Err("Missing complex preview".into());
    };
    assert_eq!(unit.as_deref(), Some(""));
    assert_eq!(points.len(), source.table.rows.len());
    for (i, [x, re]) in points.iter().enumerate() {
        let w = TAU * x * 500.0 * 1e-6;
        close(*re, 0.5 / w.mul_add(w, 1.0));
        close(imag[i], -w * re);
    }
    for invalid in ["V(2)/0", "V(1)+frequency", "exec(1)", "phase(V(2)-V(2))"] {
        let batch = json!({"definitions":[transfer,expression("Broken",invalid)]});
        assert!(apply(&mut editor, id, &batch).is_err());
    }
    assert!(std::sync::Arc::ptr_eq(
        &original,
        editor.result_pages.snapshot(id).ok_or("Missing page")?
    ));
    assert_eq!(editor.analysis_status().pages.len(), 1);
    let add = json!({"definitions":[transfer,expression("Amplitude","mag(Transfer*V(1))"),expression("Lag","phase(Transfer)")]});
    let stale = request(&editor, id, &add)?.capture(&editor)?.calculate()?;
    apply(&mut editor, id, &add)?;
    assert!(stale.apply(&mut editor).is_err());
    let updated = editor
        .result_pages
        .by_id(id)
        .ok_or("Missing updated source")?;
    assert_eq!(updated.table.rows, source.table.rows);
    assert_eq!(
        serde_json::to_value(&updated.plots)?,
        serde_json::to_value(&source.plots)?
    );
    let info = serde_json::to_value(updated)?;
    let labels = info["postProcessor"]["acSignals"]
        .as_array()
        .ok_or("Missing AC signals")?;
    assert!(labels.contains(&json!({"name":"Lag","unit":"deg","complex":false})));
    assert!(labels.contains(&json!({"name":"V(2)","unit":"V","complex":true})));
    editor.edit(Edit::Undo {})?;
    assert!(editor.sheet.document().saved_curves("frequency").is_empty());
    editor.edit(Edit::Redo {})?;
    let path = crate::editor::output_path_tests::TestFile::new("tsm");
    editor.save(&path.0)?;
    let mut reopened = Editor::default();
    reopened.open(&path.0)?;
    assert_eq!(reopened.sheet.document().saved_curves("frequency").len(), 3);
    let settings = AcTransferSettings {
        start_frequency: "10".into(),
        end_frequency: "1k".into(),
        sweep_type: Spacing::Linear,
        points: "31".into(),
        ..AcTransferSettings::default()
    };
    for command in [
        AnalysisRequest::AcTransfer { settings },
        AnalysisRequest::Repeat,
    ] {
        let prepared = reopened.prepare_analysis(command)?;
        let pages = prepared.execute_pages()?;
        check_rc(&pages)?;
        reopened.finish_analysis_pages(&prepared, pages)?;
        assert!(!reopened.is_modified());
    }
    Ok(())
}

#[test]
fn editing_ac_functions_replaces_only_their_own_children() -> Test {
    let (mut editor, source) = low_pass()?;
    let id = &source.id;
    let add = json!({"definitions":[expression("Out","V(2)"),expression("Gain","mag(Out)")]});
    apply(&mut editor, id, &add)?;
    let child = editor
        .result_pages
        .current()
        .ok_or("Missing child")?
        .clone();
    assert_eq!(child.title, "AC - Gain");
    editor.change_result_page(ResultPageAction::Activate { id: id.clone() })?;
    assert!(apply(&mut editor, id, &json!({"remove":"Out"})).is_err());
    let preview = apply(
        &mut editor,
        id,
        &json!({"preview":true, "definitions":[expression("Double","2*Gain")]}),
    )?;
    let Response::Preview {
        points,
        unit,
        imaginary: None,
        logarithmic: Some(false),
    } = preview
    else {
        return Err("Expected real preview".into());
    };
    assert_eq!(unit.as_deref(), Some("V"));
    let edit = json!({"edit":"Out", "definitions":[expression("Out","2*V(2)")]});
    apply(&mut editor, id, &edit)?;
    let replacement = editor
        .result_pages
        .by_id(&child.id)
        .ok_or("Missing replacement")?;
    for (point, row) in points.iter().zip(&replacement.table.rows) {
        close(point[1], row[1]);
    }
    editor.change_result_page(ResultPageAction::Activate { id: id.clone() })?;
    for name in ["Gain", "Out"] {
        apply(&mut editor, id, &json!({"remove":name}))?;
    }
    assert_eq!(editor.analysis_status().pages.len(), 1);
    assert!(editor.sheet.document().saved_curves("frequency").is_empty());
    Ok(())
}

#[test]
fn native_ac_mode_four_reopens_and_evaluates_the_output_alias() -> Test {
    let input = crate::editor::output_path_tests::TestFile::new("tsc");
    std::fs::write(
        &input.0,
        rlc_single_mode(&native_example("analog/rlc.tsc"))?,
    )?;
    let mut editor = Editor::default();
    editor.open(&input.0)?;
    let settings = AcTransferSettings {
        start_frequency: "10k".into(),
        end_frequency: "1meg".into(),
        points: "41".into(),
        ..AcTransferSettings::default()
    };
    let request = AnalysisRequest::AcTransfer { settings };
    let source = run(&mut editor, request.clone())?;
    let add = json!({"definitions":[expression("Response","Out(s)")]});
    apply(&mut editor, &source.id, &add)?;
    let saved = crate::editor::output_path_tests::TestFile::new("tsc");
    editor.save(&saved.0)?;
    let mut reopened = Editor::default();
    reopened.open(&saved.0)?;
    let pages = reopened.prepare_analysis(request)?.execute_pages()?;
    let [response, source] = pages.as_slice() else {
        return Err("Missing RLC response".into());
    };
    assert_eq!(response.table.rows.len(), 41);
    assert!(response.plots.as_ref().ok_or("Missing plot")?[0].logarithmic);
    for (row, original) in response.table.rows.iter().zip(&source.table.rows) {
        assert_eq!(row[0].to_bits(), original[0].to_bits());
        let omega = TAU * row[0];
        let a = (omega.powi(2) * 1e-3).mul_add(-1e-9, 1.0);
        let b = omega * 100.0 * 1e-9;
        let denominator = a.mul_add(a, b * b);
        close(row[1], a / denominator);
        close(row[2], -b / denominator);
    }
    Ok(())
}
