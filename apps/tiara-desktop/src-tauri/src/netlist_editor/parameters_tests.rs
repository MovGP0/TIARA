use super::{
    tests::{change, open},
    *,
};
use serde_json::{Value, json};

fn begin(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
) -> Result<Option<NetlistEditorInfo>, String> {
    change(
        state,
        info,
        serde_json::from_value(json!({
            "type":"beginParameters", "source":{"text":info.text, "generation":info.generation,
                "selection":{"start":info.text.len(), "end":info.text.len()}}
        }))
        .unwrap(),
    )
}

fn submission(info: &NetlistEditorInfo) -> Value {
    let params = serde_json::to_value(&info.parameters).unwrap();
    let rows = params["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 45);
    assert_eq!(rows[0]["caption"], "TNOM · Nominal model temperature [°C]");
    assert_eq!(rows[4]["caption"], "RELTOL · Relative tolerance [fraction]");
    assert_eq!(rows[22]["caption"], ".TRAN · Maximum time step [s]");
    let values: Vec<_> = rows.iter().map(|row| &row["value"]).collect();
    json!({"type":"finishParameters","session":info.session,"revision":info.revision,
        "generation":info.generation,"request":params["session"],
        "action":{"type":"accept","values":values,"description":"draft","restoreDefaults":false}})
}

fn finish(
    state: &mut NetlistEditorState,
    action: Value,
) -> Result<Option<NetlistEditorInfo>, String> {
    state.handle(serde_json::from_value(action).unwrap(), None)
}

#[test]
fn edited_source_accepts_only_first_change_preserves_settings_and_undo() {
    let mut state = NetlistEditorState::default();
    let original = open(&mut state, "original");
    let draft = "test Ω\n.options reltol=1m gmin=1p ; keep\n.end\n";
    let edited = change(
        &mut state,
        &original,
        NetlistEditorCommand::Text {
            text: draft.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let opened = begin(&mut state, &edited).unwrap().unwrap();
    let mut reply = submission(&opened);
    reply["action"]["values"][4] = json!("0.002");
    reply["action"]["values"][5] = json!("0.5");
    let result = finish(&mut state, reply).unwrap().unwrap();
    assert_eq!(result.text, draft.replace("1m", "0.002"));
    assert_eq!(result.selection.start, result.text.len());
    assert!(result.parameters.is_none() && result.can_undo);
    let undo = change(&mut state, &result, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(undo.text, draft);
    let reopened = begin(&mut state, &undo).unwrap().unwrap();
    let params = serde_json::to_value(&reopened.parameters).unwrap();
    assert_eq!(params["description"], "draft");
    assert_eq!(params["rows"][5]["value"], "500m");
}

#[test]
fn inserting_a_maximum_step_preserves_the_adjacent_selected_comment_and_undo() {
    let mut state = NetlistEditorState::default();
    let text = "RC 😀\nV1 in 0 1\nR1 in 0 1k\r\n.TRAN 1u 20u; Ω step\n+ UIC\n.end";
    let initial = open(&mut state, text);
    let start = text.find(';').unwrap();
    let end = start + "; Ω step".len();
    let begin = serde_json::from_value(json!({
        "type":"beginParameters", "source":{"text":text, "generation":initial.generation,
            "selection":{"start":start, "end":end}}
    }))
    .unwrap();
    let opened = change(&mut state, &initial, begin).unwrap().unwrap();
    let mut reply = submission(&opened);
    reply["action"]["values"][22] = json!("100n");
    let result = finish(&mut state, reply).unwrap().unwrap();
    assert_eq!(result.text, text.replace("20u;", "20u 0 1e-7;"));
    assert_eq!(
        &result.text[result.selection.start..result.selection.end],
        "; Ω step"
    );
    let restored = change(&mut state, &result, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(restored.text, text);
    assert_eq!(restored.selection.start..restored.selection.end, start..end);
    assert!(!restored.modified && !restored.can_undo);
}

#[test]
fn invalid_or_outdated_submissions_cannot_release_or_write_a_different_session() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "test\n.tran 1u 1m UIC\n.end\n");
    let opened = begin(&mut state, &info).unwrap().unwrap();
    let mut submission = submission(&opened);
    submission["action"]["values"][22] = json!("100n");
    for (key, value) in [
        ("session", json!("old")),
        ("revision", json!(info.revision)),
        ("generation", json!(info.generation + 1)),
        ("request", json!("old")),
    ] {
        let mut outdated = submission.clone();
        outdated[key] = value;
        assert!(finish(&mut state, outdated).is_err());
    }
    assert!(
        state
            .handle(NetlistEditorAction::Open, Some("new circuit"))
            .is_err()
    );
    assert!(change(&mut state, &opened, NetlistEditorCommand::New).is_err());
    let mut invalid = submission.clone();
    invalid["action"]["values"][22] = json!("-1");
    assert!(finish(&mut state, invalid).is_err());
    assert_eq!(state.document.editor.text, info.text);
    assert!(!state.document.editor.can_undo());
    let result = finish(&mut state, submission.clone()).unwrap().unwrap();
    assert_eq!(result.text, info.text.replace(" UIC", " 0 1e-7 UIC"));
    assert!(finish(&mut state, submission).is_err());
}

#[test]
fn read_only_and_outdated_sources_are_refused_and_cancel_survives_writer_errors() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "test\n.options reltol={expr}\n.end\n");
    state.document.editor.read_only = true;
    assert!(begin(&mut state, &info).is_err());
    state.document.editor.read_only = false;
    let mut outdated = info.clone();
    outdated.text.push('x');
    assert!(begin(&mut state, &outdated).is_err());
    let opened = begin(&mut state, &info).unwrap().unwrap();
    let mut reply = submission(&opened);
    reply["action"]["values"][4] = json!("0.1");
    assert!(finish(&mut state, reply.clone()).is_err());
    reply["action"] = json!({"type":"cancel"});
    let cancelled = finish(&mut state, reply).unwrap().unwrap();
    assert!(cancelled.parameters.is_none() && !cancelled.modified && !cancelled.can_undo);
    assert_eq!(cancelled.text, info.text);
    assert!(begin(&mut state, &cancelled).is_ok());
}

fn transient(state: &mut NetlistEditorState, info: &NetlistEditorInfo) -> run::CompletedRun {
    let command = NetlistEditorCommand::Transient {
        text: info.text.clone(),
        generation: info.generation,
        settings: None,
    };
    state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve()
}

#[test]
fn transient_error_controls_refine_rc_results_and_undo_restores_the_original_grid() {
    let source = "RC\nV1 In 0 1\nR1 In Out 1k\nC1 Out 0 1u\n.options GMIN=0\n.tran 250u 5m 0 250u UIC\n.end\n";
    for (slot, key, value) in [(19_usize, "TRTOL", "1"), (21, "CHGTOL", "1e-18")] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, source);
        let old = transient(&mut state, &info);
        let opened = begin(&mut state, &info).unwrap().unwrap();
        let mut reply = submission(&opened);
        reply["action"]["values"][slot] = json!("0");
        assert!(finish(&mut state, reply.clone()).is_err());
        reply["action"]["values"][slot] = json!(value);
        let edited = finish(&mut state, reply).unwrap().unwrap();
        assert!(edited.text.contains(key), "{}", edited.text);
        assert!(state.finish_run(old).is_err());
        let run = transient(&mut state, &edited);
        let solved = state.finish_run(run).unwrap().unwrap();
        assert!(charging_error(&solved) < 0.001);
        let undo = change(&mut state, &solved, NetlistEditorCommand::Undo)
            .unwrap()
            .unwrap();
        assert_eq!(undo.text, source);
        let run = transient(&mut state, &undo);
        let original = state.finish_run(run).unwrap().unwrap();
        assert!(charging_error(&original) > 0.04);
    }
}

fn charging_error(info: &NetlistEditorInfo) -> f64 {
    let report = serde_json::to_value(info).unwrap();
    let data = &report["compilation"]["transfer"];
    assert_eq!(data["columns"][2], "V(Out)");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 21);
    let mut peak = 0_f64;
    for (i, row) in rows.iter().enumerate() {
        let time = f64::from(u32::try_from(i).unwrap()) * 250e-6;
        assert!((row[0].as_f64().unwrap() - time).abs() < 1e-17);
        let expected = -(-time / 0.001).exp_m1();
        peak = peak.max((row[2].as_f64().unwrap() - expected).abs());
    }
    peak
}

#[test]
fn maximum_step_change_invalidates_old_results_and_resolves_rc_charging() {
    let source = "RC charging from zero\nVrail In 0 5\nR1 In Out 1k\nC1 Out 0 10n IC=0\n.tran 1u 20u UIC\n.end\n";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let old = transient(&mut state, &info);
    let opened = begin(&mut state, &info).unwrap().unwrap();
    let mut reply = submission(&opened);
    reply["action"]["values"][22] = json!("100n");
    let edited = finish(&mut state, reply).unwrap().unwrap();
    assert_eq!(edited.text, source.replace(" UIC", " 0 1e-7 UIC"));
    assert!(state.finish_run(old).is_err());
    let run = transient(&mut state, &edited);
    let report = serde_json::to_value(state.finish_run(run).unwrap().unwrap()).unwrap();
    let data = &report["compilation"]["transfer"];
    assert_eq!(data["columns"][2], "V(Out)");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 21);
    for (i, row) in rows.iter().enumerate() {
        let time = f64::from(u32::try_from(i).unwrap()) * 1e-6;
        let expected = 5. * (1. - (-time / (1_000. * 10e-9)).exp());
        assert!((row[0].as_f64().unwrap() - time).abs() < 1e-15);
        // Backward Euler with step / RC = 0.01 stays within 10 mV of the exact curve.
        assert!((row[2].as_f64().unwrap() - expected).abs() < 0.01, "{row}");
    }
}

fn solve(state: &mut NetlistEditorState, info: &NetlistEditorInfo) -> run::CompletedRun {
    let command = NetlistEditorCommand::DcNodalVoltages {
        text: info.text.clone(),
        generation: info.generation,
    };
    state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve()
}

fn volts(info: &NetlistEditorInfo) -> f64 {
    info.compilation
        .as_ref()
        .unwrap()
        .voltages
        .as_ref()
        .unwrap()
        .iter()
        .find(|v| v.node == "out")
        .unwrap()
        .volts
}

#[test]
fn editor_tnom_rebinds_the_draft_and_unsupported_options_clear_voltages() {
    let source = "Thermal divider Ω\nV1 in 0 11\nR1 in out 1k TC1=4m\nR2 out 0 1k\n.options TEMP=77\n.op\n.end\n";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let initial = solve(&mut state, &info);
    let first = state.finish_run(initial).unwrap().unwrap();
    // 50 K above the default reference increases the upper resistor to 1.2 kΩ.
    assert!((volts(&first) - 5.).abs() < 1e-12);
    let late = solve(&mut state, &first);
    let opened = begin(&mut state, &first).unwrap().unwrap();
    let mut reply = submission(&opened);
    reply["action"]["values"][0] = json!("77");
    let edited = finish(&mut state, reply).unwrap().unwrap();
    assert_eq!(edited.text, source.replace("TEMP=77", "TEMP=77 TNOM=77"));
    assert!(edited.compilation.is_none() && state.finish_run(late).is_err());
    let run = solve(&mut state, &edited);
    let current = state.finish_run(run).unwrap().unwrap();
    assert!((volts(&current) - 5.5).abs() < 1e-12);
    let bad = change(
        &mut state,
        &current,
        NetlistEditorCommand::Text {
            text: current.text.replace("TNOM=77", "TNOM=77\n+ ITL3=50"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let run = solve(&mut state, &bad);
    let result = state.finish_run(run).unwrap().unwrap();
    let report = result.compilation.unwrap();
    assert!(!report.success && report.voltages.is_none());
    assert_eq!(
        &result.text[result.selection.start..result.selection.end],
        "ITL3"
    );
}

#[test]
fn editor_gmin_changes_intrinsic_leakage_and_undo_restores_the_original_bias() {
    let source = "Reverse bias\nV1 in 0 2\nR1 in out 900k\nD1 0 out rev\n.model rev D(IS=1p RS=100k)\n.options GMIN=0\n.op\n.end\n";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let initial = solve(&mut state, &info);
    let first = state.finish_run(initial).unwrap().unwrap();
    // Under deep reverse bias the transport current is -IS to machine precision.
    let original = 900e3_f64.mul_add(-1e-12, 2.);
    assert!((volts(&first) - original).abs() < 1e-11);
    let late = solve(&mut state, &first);
    let opened = begin(&mut state, &first).unwrap().unwrap();
    let mut reply = submission(&opened);
    reply["action"]["values"][5] = json!("1u");
    let edited = finish(&mut state, reply).unwrap().unwrap();
    assert!(edited.compilation.is_none() && state.finish_run(late).is_err());
    let run = solve(&mut state, &edited);
    let current = state.finish_run(run).unwrap().unwrap();
    // The total series resistance is 1 MΩ. The 1 µS shunt is behind RS.
    let junction = 1e6_f64.mul_add(-1e-12, 2.) / 2.;
    let expected = 0.9_f64.mul_add(junction, 0.2);
    assert!((volts(&current) - expected).abs() < 1e-11);
    let undone = change(&mut state, &current, NetlistEditorCommand::Undo)
        .unwrap()
        .unwrap();
    assert_eq!(undone.text, source);
    let run = solve(&mut state, &undone);
    assert!((volts(&state.finish_run(run).unwrap().unwrap()) - original).abs() < 1e-11);
}

#[test]
fn editor_validates_relative_tolerance_and_applies_voltage_limit_to_the_next_solve() {
    let source = "Diode bias\nI1 0 out 1u\nR1 out 0 1k\nD1 out 0 pn\n.model pn D(IS=1u)\n.options GMIN=0 ABSTOL=2n\n.op\n.end\n";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let initial = solve(&mut state, &info);
    let first = state.finish_run(initial).unwrap().unwrap();
    let thermal = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let residual = |v: f64| 1e-6_f64.mul_add((v / thermal).exp_m1(), v / 1000.) - 1e-6;
    assert!(residual(volts(&first)).abs() < 1e-15);
    let late = solve(&mut state, &first);
    let opened = begin(&mut state, &first).unwrap().unwrap();
    let mut reply = submission(&opened);
    reply["action"]["values"][4] = json!("1");
    assert!(finish(&mut state, reply).unwrap_err().contains("RELTOL"));
    assert_eq!(state.document.editor.text, source);
    let mut retry = submission(&opened);
    retry["action"]["values"][3] = json!("1m");
    let edited = finish(&mut state, retry).unwrap().unwrap();
    assert!(edited.text.contains("VNTOL="));
    assert!(edited.compilation.is_none() && state.finish_run(late).is_err());
    let run = solve(&mut state, &edited);
    let current = state.finish_run(run).unwrap().unwrap();
    // With both limits relaxed the linear tangent at zero meets both tests.
    let tangent = 1e-6 / (1e-3 + 1e-6 / thermal);
    assert!((volts(&current) - tangent).abs() < 1e-15);
    assert!(residual(volts(&current)).abs() < 2e-9);
    assert!((volts(&current) - volts(&first)).abs() > 1e-7);
}

#[test]
fn editor_iteration_limits_write_the_selected_card_and_invalidate_previous_bias() {
    let source =
        "Clamped µ\nV1 out 0 1m\nDload out 0 pn\n.model pn D(IS=1u)\n.options GMIN=0\n.op\n.end\n";
    for (slot, key) in [(10, "ITL1"), (11, "ITL2"), (15, "ITL4")] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, source);
        let initial = solve(&mut state, &info);
        let first = state.finish_run(initial).unwrap().unwrap();
        assert!((volts(&first) - 1e-3).abs() < 1e-15);
        let late = solve(&mut state, &first);
        let opened = begin(&mut state, &first).unwrap().unwrap();
        let mut invalid = submission(&opened);
        invalid["action"]["values"][slot] = json!("1.5");
        assert!(finish(&mut state, invalid).unwrap_err().contains(key));
        assert_eq!(state.document.editor.text, source);
        let mut retry = submission(&opened);
        retry["action"]["values"][slot] = json!("1");
        let edited = finish(&mut state, retry).unwrap().unwrap();
        assert!(edited.text.contains(&format!("GMIN=0 {key}=1")));
        assert!(edited.compilation.is_none() && state.finish_run(late).is_err());
        let run = solve(&mut state, &edited);
        let current = state.finish_run(run).unwrap().unwrap();
        if key == "ITL1" {
            let report = current.compilation.as_ref().unwrap();
            assert!(!report.success && report.voltages.is_none());
            assert_eq!(
                &current.text[current.selection.start..current.selection.end],
                "Dload"
            );
        } else {
            assert!((volts(&current) - 1e-3).abs() < 1e-15);
        }
        let undone = change(&mut state, &current, NetlistEditorCommand::Undo)
            .unwrap()
            .unwrap();
        assert_eq!(undone.text, source);
        let run = solve(&mut state, &undone);
        let restored = state.finish_run(run).unwrap().unwrap();
        assert!((volts(&restored) - 1e-3).abs() < 1e-15);
    }
}

#[test]
fn pivot_controls_apply_to_the_next_solve_and_rejection_selects_the_limit() {
    for (slot, key, initial, value) in [
        (6, "PIVREL", "PIVTOL=0.1 PIVREL=0.5", "1"),
        (7, "PIVTOL", "PIVREL=0.5", "0.2"),
    ] {
        let source = format!(
            "Rows µ\nR1 x 0 2\nG1 x 0 out 0 0.625\nR2 out 0 4\nG2 out 0 x 0 0.25\nI1 0 x 1.125\nI2 0 out 0.5\n.options {initial}\n.op\n.end\n"
        );
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, &source);
        let run = solve(&mut state, &info);
        let first = state.finish_run(run).unwrap().unwrap();
        assert!((volts(&first) - 1.).abs() < 1e-12);
        let late = solve(&mut state, &first);
        let opened = begin(&mut state, &first).unwrap().unwrap();
        let mut invalid = submission(&opened);
        invalid["action"]["values"][slot] = json!("0");
        assert!(finish(&mut state, invalid).unwrap_err().contains(key));
        let mut retry = submission(&opened);
        retry["action"]["values"][slot] = json!(value);
        let edited = finish(&mut state, retry).unwrap().unwrap();
        assert!(edited.text.contains(&format!("{key}={value}")));
        assert!(edited.compilation.is_none() && state.finish_run(late).is_err());
        let run = solve(&mut state, &edited);
        let failed = state.finish_run(run).unwrap().unwrap();
        let report = failed.compilation.as_ref().unwrap();
        assert!(!report.success && report.voltages.is_none());
        assert_eq!(
            &failed.text[failed.selection.start..failed.selection.end],
            "PIVTOL"
        );
        let undo = change(&mut state, &failed, NetlistEditorCommand::Undo)
            .unwrap()
            .unwrap();
        assert_eq!(undo.text, source);
        let run = solve(&mut state, &undo);
        assert!((volts(&state.finish_run(run).unwrap().unwrap()) - 1.).abs() < 1e-12);
    }
}
