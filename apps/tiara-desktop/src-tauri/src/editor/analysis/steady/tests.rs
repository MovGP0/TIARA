use crate::editor::{AnalysisRequest, Editor, editor_tests::test_file};
use crate::{
    Edit, SteadyStateDraft, Workspace,
    steady_state::{OptionsDraft, TransientControl},
};
use tiara_circuit::{
    schematic_document::Point, spice_netlist::node_at, symbol_library::SymbolLibrary,
};

fn settings() -> SteadyStateDraft {
    SteadyStateDraft {
        values: ["0", "1m", "1.2m", "0.1"].map(str::to_owned),
        transient_control: TransientControl::ZeroInitialValues,
        ..SteadyStateDraft::default()
    }
}

fn check_trace(editor: &mut Editor) -> Result<(), String> {
    let node =
        node_at(editor.sheet.document(), Point::new(25, 25)).ok_or("Missing capacitor node")?;
    let transient = editor.analysis_settings.transient.clone();
    let prepared = editor.prepare_analysis(AnalysisRequest::SteadyState {
        settings: settings(),
    })?;
    assert!(prepared.netlist.asking.is_none());
    let result = editor.finish_analysis(&prepared, prepared.execute()?)?;
    assert_eq!(result.engine, "Built-in solver");
    assert_eq!(result.domain, "time");
    assert_eq!(result.title, "Steady State Analysis");
    let col = result
        .table
        .columns
        .iter()
        .position(|name| name == &format!("V({node})"))
        .ok_or("No capacitor voltage")?;
    for row in &result.table.rows {
        let expected = 10. * (1. - (-row[0] / (1000. * 100e-9)).exp());
        assert!(
            (row[col] - expected).abs() < 0.0006,
            "{}: {} vs {expected}",
            row[0],
            row[col]
        );
    }
    assert_eq!(editor.analysis_settings.transient, transient);
    let mut limited = settings();
    limited.options = Some(Box::new(OptionsDraft {
        values: ["0", "0", "0", "0", "0", "0", "1"].map(str::to_owned),
    }));
    let attempt = editor.prepare_analysis(AnalysisRequest::SteadyState { settings: limited })?;
    assert!(attempt.execute().is_err_and(|e| e.contains("iterations")));
    assert_eq!(
        editor
            .analysis_status()
            .result
            .ok_or("Lost previous result")?
            .id,
        result.id
    );
    let repeated = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    assert_eq!(repeated.execute()?.table.rows, result.table.rows);
    Ok(())
}

#[test]
fn steady_state_native_capacitor_trace_converges_before_and_after_reopen() -> Result<(), String> {
    let path = test_file("steady-state-rc.tsc").map_err(|why| why.to_string())?;
    let mut workspace = Workspace::default();
    workspace.new_native_document(None)?;
    let editor = workspace.active_mut();
    editor.symbols = SymbolLibrary::at(None);
    for (kind, x, y) in [("V", 10, 10), ("R", 10, 25), ("C", 25, 25), ("GND", 40, 25)] {
        editor.edit(Edit::Place {
            kind: kind.into(),
            at: Point::new(x, y),
        })?;
    }
    for (x, y, u, v) in [
        (10, 10, 10, 25),
        (15, 25, 25, 25),
        (30, 25, 40, 25),
        (15, 10, 40, 10),
        (40, 10, 40, 25),
    ] {
        editor.edit(Edit::Wire {
            from: Point::new(x, y),
            to: Point::new(u, v),
        })?;
    }
    check_trace(editor)?;
    editor.save(&path)?;
    let mut reopened = Editor {
        symbols: SymbolLibrary::at(None),
        ..Editor::default()
    };
    reopened.open(&path)?;
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    check_trace(&mut reopened)
}
