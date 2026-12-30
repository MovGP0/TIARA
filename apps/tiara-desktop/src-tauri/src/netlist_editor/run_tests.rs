use super::super::{
    NetlistEditorCommand as Command, NetlistEditorInfo, NetlistSelection, NetlistSelectionSource,
    tests::{change, open},
};
use super::*;

#[path = "run_tests/cpl.rs"]
mod cpl;
#[path = "run_tests/mos2.rs"]
mod mos2;
#[path = "run_tests/mos3.rs"]
mod mos3;

const SOURCE: &str = "Divider\nVref a 0 2\nR7 a 0 1k\n.END";

fn prepare(state: &mut NetlistEditorState, info: &NetlistEditorInfo) -> Result<RunTicket, String> {
    state.prepare_run(
        &info.session,
        info.revision,
        RunKind::Dc,
        info.generation,
        info.text.clone(),
    )
}

#[cfg(feature = "desktop")]
#[test]
fn netlist_matrix_route_matches_the_setting_and_preserves_divider_voltage() {
    for (compile, route) in [
        (true, "Compiled matrix operations."),
        (false, "Direct matrix operations."),
    ] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "Divider\nV1 a 0 6\nR1 a b 2k\nR2 b 0 1k\n.end");
        let completed = prepare(&mut state, &info)
            .unwrap()
            .solve_with_options(1, compile);
        let reply = state.finish_run(completed).unwrap().unwrap();
        let report = reply.compilation.unwrap();
        assert!(report.message.ends_with(route), "{}", report.message);
        let rows = report.voltages.unwrap();
        let out = rows.iter().find(|r| r.node == "b").unwrap();
        assert!((out.volts - 6. * 1000. / (2000. + 1000.)).abs() < 1e-12);
    }
}

#[test]
fn editor_requests_bind_exact_inputs_and_only_the_latest_can_publish_once() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, SOURCE);
    assert!(
        state
            .prepare_run(
                "wrong",
                info.revision,
                RunKind::Dc,
                info.generation,
                SOURCE.into()
            )
            .is_err()
    );
    assert!(
        state
            .prepare_run(
                &info.session,
                info.revision + 1,
                RunKind::Dc,
                info.generation,
                SOURCE.into()
            )
            .is_err()
    );
    assert!(
        state
            .prepare_run(
                &info.session,
                info.revision,
                RunKind::Dc,
                info.generation + 1,
                SOURCE.into()
            )
            .is_err()
    );
    assert!(
        state
            .prepare_run(
                &info.session,
                info.revision,
                RunKind::Dc,
                info.generation,
                "stale".into()
            )
            .is_err()
    );
    let first = prepare(&mut state, &info).unwrap();
    let second = prepare(&mut state, &info).unwrap();
    assert!(state.accept_run(&first).is_err());
    change(
        &mut state,
        &info,
        Command::SelectAll {
            text: SOURCE.into(),
            generation: info.generation,
        },
    )
    .unwrap();
    state.accept_run(&second).unwrap();
    assert!(state.accept_run(&second).is_err());
    assert_eq!(state.document.editor.selection, 0..SOURCE.len());
}

#[test]
fn replaced_session_rejects_pending_run_even_when_modified_text_is_adopted_unchanged() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "Generated\n.end");
    let draft = change(
        &mut state,
        &info,
        Command::Text {
            text: SOURCE.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let ticket = prepare(&mut state, &draft).unwrap();
    let other = open(&mut state, "Different\n.end");
    assert_ne!(other.session, draft.session);
    assert_eq!(other.text, draft.text);
    assert_eq!(other.generation, draft.generation);
    assert!(state.accept_run(&ticket).is_err());
    assert_eq!(state.info().unwrap().revision, other.revision);
}

#[test]
fn modal_file_and_question_transitions_prevent_publication() {
    for command in [
        Command::New,
        Command::BeginOptions,
        Command::OpenFile,
        Command::RequestClose,
    ] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, SOURCE);
        let ticket = prepare(&mut state, &info).unwrap();
        change(&mut state, &info, command).unwrap();
        assert!(state.accept_run(&ticket).is_err());
    }
    let mut state = NetlistEditorState::default();
    open(&mut state, SOURCE);
    state.document.editor.record_editor_text("Changed".into());
    let info = state.info().unwrap();
    let ticket = prepare(&mut state, &info).unwrap();
    let pending = change(&mut state, &info, Command::RequestClose)
        .unwrap()
        .unwrap();
    assert!(state.accept_run(&ticket).is_err());
    assert!(prepare(&mut state, &pending).is_err());
}

#[test]
fn clipboard_and_delete_followed_by_undo_cannot_publish_the_old_run() {
    for action in ["cut", "paste", "delete"] {
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, SOURCE);
        let ticket = prepare(&mut state, &info).unwrap();
        let source = NetlistSelectionSource {
            text: SOURCE.into(),
            generation: info.generation,
            selection: NetlistSelection { start: 0, end: 3 },
        };
        match action {
            "cut" => {
                let prepared = state
                    .prepare_clipboard_command(
                        &info.session,
                        info.revision,
                        Command::Cut { source },
                    )
                    .unwrap()
                    .unwrap();
                state.finish_clipboard_write(prepared, |_| Ok(())).unwrap();
            }
            "paste" => {
                let prepared = state
                    .prepare_paste(&info.session, info.revision, source)
                    .unwrap();
                state
                    .finish_paste(prepared, || Ok(Some("New".into())))
                    .unwrap();
            }
            _ => {
                change(&mut state, &info, Command::Delete { source }).unwrap();
            }
        }
        let updated = state.info().unwrap();
        let restored = change(&mut state, &updated, Command::Undo)
            .unwrap()
            .unwrap();
        assert_eq!(restored.text, SOURCE);
        assert!(state.accept_run(&ticket).is_err());
    }
}

fn dispatch(state: &mut NetlistEditorState, info: &NetlistEditorInfo) -> CompletedRun {
    let command = serde_json::from_value(
        serde_json::json!({"type":"dcNodalVoltages","text":info.text,"generation":info.generation}),
    )
    .unwrap();
    state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve()
}

#[test]
fn dc_command_returns_only_the_edited_node_voltages_and_keeps_the_dirty_draft() {
    let mut state = NetlistEditorState::default();
    let original = open(&mut state, "Generated\nV1 x 0 42\n.end");
    let draft = change(
        &mut state,
        &original,
        Command::Text {
            text: "Edited\nVref In 0 -12m\nR1 IN 007 1k\nR2 007 0 3k\n.END".into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let before = state.document.clone();
    let done = dispatch(&mut state, &draft);
    let response = state.finish_run(done).unwrap().unwrap();
    assert_eq!(response.session, draft.session);
    assert_eq!(response.generation, draft.generation);
    assert_eq!(response.revision, draft.revision + 1);
    assert_eq!(before, state.document);
    assert!(response.modified && response.can_undo);
    let json = serde_json::to_value(response).unwrap();
    let rows = json["compilation"]["voltages"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let row = rows.iter().find(|r| r["node"] == "007").unwrap();
    assert!((row["volts"].as_f64().unwrap() + 12e-3 * 3. / 4.).abs() < 1e-14);
    assert!(state.info().unwrap().compilation.is_none());
}

#[test]
fn dc_command_applies_the_edited_series_resistance_to_a_named_diode() {
    let mut state = NetlistEditorState::default();
    let source = "Diode bias\nI1 0 Test 1m\nD1 test 0 local\n.model Local D(IS=2p RS=3)\n.end";
    let info = open(&mut state, source);
    let read = |state: &mut NetlistEditorState, info: &NetlistEditorInfo| {
        let done = dispatch(state, info);
        let reply = state.finish_run(done).unwrap().unwrap();
        let data = serde_json::to_value(&reply).unwrap();
        let rows = data["compilation"]["voltages"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["node"], "Test");
        (reply, rows[0]["volts"].as_f64().unwrap())
    };
    let (first, before) = read(&mut state, &info);
    let draft = change(
        &mut state,
        &first,
        Command::Text {
            text: source.replace("RS=3", "RS=103"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let (reply, after) = read(&mut state, &draft);
    assert!(reply.modified && reply.can_undo);
    // Both junctions see the same current. Only the ohmic drop changes.
    assert!((after - before - 0.1).abs() < 1e-10);
}

#[test]
fn dc_failures_and_late_diagnostics_cannot_replace_the_current_document_or_its_selection() {
    let mut state = NetlistEditorState::default();
    for (text, token) in [
        ("Draft \u{1f600}\r\nR1 a 0\r+ 1e3k2\n.end", "1e3k2"),
        ("Draft\nD1 a 0 Local\n.model Local D\n+ Ibv=2m\n.end", "Ibv"),
        ("Draft\nD1 a 0 Local\n.end", "Local"),
        ("Floating\nR1 a b 1k\n.end", ""),
    ] {
        let info = open(&mut state, text);
        let done = dispatch(&mut state, &info);
        let reply = state.finish_run(done).unwrap().unwrap();
        let report = reply.compilation.as_ref().unwrap();
        assert!(!report.success && report.voltages.is_none());
        assert_eq!(&text[reply.selection.start..reply.selection.end], token);
        let delayed = dispatch(&mut state, &reply);
        let next = open(&mut state, SOURCE);
        assert!(state.finish_run(delayed).is_err());
        assert_eq!(state.info().unwrap().revision, next.revision);
        assert_eq!(state.document.editor.selection, 0..0);
    }
    let info = state.info().unwrap();
    let done = dispatch(&mut state, &info);
    change(
        &mut state,
        &info,
        Command::Text {
            text: "Edited again".into(),
            selection: None,
        },
    )
    .unwrap();
    assert!(state.finish_run(done).is_err());
    assert!(state.info().unwrap().compilation.is_none());
}

fn prepare_ac(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    frequency: &str,
) -> Result<RunTicket, String> {
    let command=serde_json::from_value(serde_json::json!({"type":"acNodalVoltages","text":info.text,"generation":info.generation,"frequency":frequency})).unwrap();
    state.prepare_analysis_command(&info.session, info.revision, command, None)
}

#[test]
fn ac_frequency_and_phasors_belong_to_the_exact_edited_draft() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, SOURCE);
    let text = "Edited\nV1 a 0 AC 1 90\nR1 a Out 1k\nC1 out 0 159.15494309189535n\n.end";
    let draft = change(
        &mut state,
        &info,
        Command::Text {
            text: text.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    for invalid in ["", "0", "-2", "notHz", "1e999"] {
        assert!(prepare_ac(&mut state, &draft, invalid).is_err());
    }
    let old = prepare_ac(&mut state, &draft, "200").unwrap().solve();
    let current = prepare_ac(&mut state, &draft, "1k").unwrap().solve();
    assert!(state.finish_run(old).is_err());
    let reply = state.finish_run(current).unwrap().unwrap();
    assert!(reply.modified && reply.can_undo);
    assert_eq!(reply.text, text);
    let report = serde_json::to_value(reply.compilation.unwrap()).unwrap();
    assert_eq!(report["ac"]["input"], "1k");
    assert_eq!(report["ac"]["hertz"], 1000.);
    let rows = report["voltages"].as_array().unwrap();
    let out = rows.iter().find(|r| r["node"] == "Out").unwrap();
    assert!((out["volts"].as_f64().unwrap() - 0.5_f64.sqrt()).abs() < 1e-12);
    assert!((out["phaseDegrees"].as_f64().unwrap() - 45.).abs() < 1e-10);
}

#[test]
fn stale_ac_success_and_failure_cannot_overwrite_dc_or_another_session() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, SOURCE);
    let old = prepare_ac(&mut state, &info, "1k").unwrap().solve();
    let dc = dispatch(&mut state, &info);
    assert!(state.finish_run(old).is_err());
    let reply = state.finish_run(dc).unwrap().unwrap();
    assert!(reply.compilation.unwrap().ac.is_none());
    let bad = open(&mut state, "Broken\nD1 a 0 absent\n.end");
    let done = prepare_ac(&mut state, &bad, "1k").unwrap().solve();
    let reply = state.finish_run(done).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.ac.is_none() && report.voltages.is_none());
    assert_eq!(
        &bad.text[reply.selection.start..reply.selection.end],
        "absent"
    );
    let late = prepare_ac(&mut state, &reply, "1k").unwrap().solve();
    let next = open(&mut state, SOURCE);
    assert!(state.finish_run(late).is_err());
    assert_eq!(state.info().unwrap().revision, next.revision);
    assert_eq!(state.document.editor.selection, 0..0);
}

fn temperature(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    settings: Option<&TemperatureSettings>,
) -> CompletedRun {
    let command=serde_json::from_value(serde_json::json!({"type":"temperature","text":info.text,"generation":info.generation,"settings":settings})).unwrap();
    state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve()
}

#[test]
fn temperature_dialog_retries_the_exact_draft_and_rejects_an_old_session() {
    let mut state = NetlistEditorState::default();
    let original = open(&mut state, SOURCE);
    let text = "Temperature-sensitive divider
V1 In 0 6
Rfilm In Out 1k TC1=10m DTEMP=7
Rload Out 0 1k
.end";
    let draft = change(
        &mut state,
        &original,
        Command::Text {
            text: text.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let cmd = temperature(&mut state, &draft, None);
    let setup = state.finish_run(cmd).unwrap().unwrap();
    assert_eq!(
        serde_json::to_value(&setup).unwrap()["compilation"]["transfer"]["type"],
        "temperatureSettings"
    );
    let mut args = TemperatureSettings {
        start: "-30".into(),
        end: "70".into(),
        points: "1".into(),
    };
    let invalid = temperature(&mut state, &setup, Some(&args));
    let failed = state.finish_run(invalid).unwrap().unwrap();
    assert!(failed.compilation.as_ref().unwrap().transfer.is_none());
    assert_eq!(failed.selection.start, setup.selection.start);
    assert_eq!(failed.selection.end, setup.selection.end);
    args.points = "3".into();
    let cmd = temperature(&mut state, &failed, Some(&args));
    let solved = state.finish_run(cmd).unwrap().unwrap();
    assert!(solved.modified && solved.can_undo);
    assert_eq!(solved.text, text);
    let json = serde_json::to_value(&solved).unwrap();
    let data = &json["compilation"]["transfer"];
    assert_eq!(data["type"], "temperatureResults");
    assert_eq!(data["columns"][0], "TEMP");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (t, row) in [-30_f64, 20., 70.].into_iter().zip(rows) {
        assert_eq!(row[0], t);
        let v = 6000. / 10_f64.mul_add(t - 20., 2000.);
        assert!((row[2].as_f64().unwrap() - v).abs() < 1e-12);
    }
    let late = temperature(&mut state, &solved, Some(&args));
    let replacement = open(&mut state, text);
    assert!(state.finish_run(late).is_err());
    assert_eq!(state.info().unwrap().revision, replacement.revision);
}

#[test]
fn temperature_command_selects_conflicting_dc_and_discards_obsolete_results() {
    let mut state = NetlistEditorState::default();
    let text = SOURCE.replace(".END", ".dc Vref 0 3 1\n.END");
    let draft = open(&mut state, &text);
    let cmd = temperature(&mut state, &draft, None);
    let reply = state.finish_run(cmd).unwrap().unwrap();
    assert!(text[reply.selection.start..reply.selection.end].starts_with(".dc Vref"));
    let failure = reply.compilation.as_ref().unwrap();
    assert!(!failure.success && failure.transfer.is_none());
    let updated = change(
        &mut state,
        &reply,
        Command::Text {
            text: text.replace("Vref 0 3 1", "TEMP 0 20 10"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let old = temperature(&mut state, &updated, None);
    let fresh = temperature(&mut state, &updated, None);
    assert!(state.finish_run(old).is_err());
    let result = state.finish_run(fresh).unwrap().unwrap();
    assert!(matches!(
        result.compilation.unwrap().transfer,
        Some(Transfer::TemperatureResults { .. })
    ));
}

fn transfer(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    settings: Option<&DcTransferSettings>,
) -> CompletedRun {
    let command=serde_json::from_value(serde_json::json!({"type":"dcTransfer","text":info.text,"generation":info.generation,"settings":settings})).unwrap();
    state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve()
}

#[test]
fn authored_transfer_runs_the_dirty_draft_and_rejects_late_replies() {
    let mut state = NetlistEditorState::default();
    let original = open(&mut state, SOURCE);
    let text = "Edited\nVrail In 0 42\nR1 In Out 1k\nR2 Out 0 3k\n.dc VRAIL -1 1 1\n.end";
    let draft = change(
        &mut state,
        &original,
        Command::Text {
            text: text.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let old = transfer(&mut state, &draft, None);
    let current = transfer(&mut state, &draft, None);
    assert!(state.finish_run(old).is_err());
    let reply = state.finish_run(current).unwrap().unwrap();
    assert!(reply.modified && reply.can_undo);
    assert_eq!(reply.text, text);
    let json = serde_json::to_value(&reply).unwrap();
    let data = &json["compilation"]["transfer"];
    assert_eq!(data["type"], "results");
    assert_eq!(
        data["columns"],
        serde_json::json!(["Vrail", "V(In)", "V(Out)", "I(Vrail)"])
    );
    assert!((data["rows"][2][2].as_f64().unwrap() - 0.75).abs() < 1e-12);
    let late = transfer(&mut state, &reply, None);
    change(&mut state, &reply, Command::Undo).unwrap();
    assert!(state.finish_run(late).is_err());
}

#[test]
fn mos1_temperature_sweep_rebuilds_both_devices_and_rejects_bad_endpoints() {
    let mut state = NetlistEditorState::default();
    let text = "Level 1 MOSFET temperature
VD d 0 2
VG g 0 1.8
VS s 0 0
VB b 0 -.5
M1 d g s b pair W=20u L=5u M=2 AD=2p AS=1p DTEMP=10
M2 d g s b pair W=20u L=5u M=2 AD=2p AS=1p TEMP=27 DTEMP=100
.model pair NMOS(LEVEL=1 VTO=.8 KP=50u GAMMA=.5 PHI=.64 LAMBDA=.02
+ TNOM=27 JS=100u IS=10f)
.dc TEMP -33 67 50 NMOS pair(KP) LIST 50u 100u 50u
.end";
    let info = open(&mut state, text);
    let command = transfer(&mut state, &info, None);
    let reply = state.finish_run(command).unwrap().unwrap();
    assert_eq!(reply.text, text);
    let data = &serde_json::to_value(&reply).unwrap()["compilation"]["transfer"];
    assert_eq!(data["columns"][0], "TEMP");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for row in rows {
        assert_eq!(row[5], row[21]);
        for start in [5_usize, 13, 21] {
            let sum: f64 = (start..start + 4).map(|i| row[i].as_f64().unwrap()).sum();
            assert!(sum.abs() < 1e-17 && row[start + 3].as_f64().unwrap() > 0.);
        }
    }
    // Both channels are nominal on the middle row. Differencing KP
    // removes the body currents, including the numerical shunts.
    let u = 0.5_f64.mul_add(-1.14_f64.sqrt(), 1.4);
    let delta = rows[1][5].as_f64().unwrap() - rows[1][13].as_f64().unwrap();
    assert!((8. * 50e-6 * 1.04 * u).mul_add(-u, delta).abs() < 1e-16);
    let draft = change(
        &mut state,
        &reply,
        Command::Text {
            text: text.replace("67 50 NMOS", "367 50 NMOS"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let cmd = transfer(&mut state, &draft, None);
    let err = state.finish_run(cmd).unwrap().unwrap();
    let report = err.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert!(draft.text[err.selection.start..err.selection.end].starts_with(".dc"));
}

#[test]
fn jfet_temperature_sweep_keeps_local_bias_and_invalidates_a_failed_run() {
    let mut state = NetlistEditorState::default();
    let text = "JFET temperature
VD d 0 2.5
VG g 0 -1
VS s 0 0
J1 d g s pair DTEMP=10
J2 d g s pair TEMP=27 DTEMP=80
.model pair NJF(VTO=-2 BETA=100u BEX=-1.5 VTOTC=2m LAMBDA=.02
+ TNOM=27 IS=10f EG=1.11 XTI=2)
.dc TEMP -33 67 50 NJF pair(VTOTC) LIST 2m -2m 2m
.end";
    let info = open(&mut state, text);
    let command = transfer(&mut state, &info, None);
    let reply = state.finish_run(command).unwrap().unwrap();
    assert_eq!(reply.text, text);
    let data = &serde_json::to_value(&reply).unwrap()["compilation"]["transfer"];
    assert_eq!(data["columns"][0], "TEMP");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (row, t) in rows.iter().zip([250.15_f64, 300.15, 350.15]) {
        for (start, slope) in [(4_usize, 0.002_f64), (10, -0.002), (16, 0.002)] {
            let id = -row[start].as_f64().unwrap();
            let ig = -row[start + 1].as_f64().unwrap();
            let source = -row[start + 2].as_f64().unwrap();
            assert!(id > 0. && ig < 0. && (id + ig + source).abs() < 1e-17);
            let u = slope.mul_add(300.15 - t, 1.);
            let channel = 105e-6 * (u * u).mul_add((300.15 / t).powf(1.5), 1.);
            // In deep reverse bias the leakage is the same at each junction.
            // Subtract the unequal voltage drops across the two pairs of shunts.
            assert!((0.5_f64.mul_add(ig, id) - 2.5e-12 - channel).abs() < 1e-16);
        }
    }
    let draft = change(
        &mut state,
        &reply,
        Command::Text {
            text: text.replace("DTEMP=10\n", "DTEMP=-250\n"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let cmd = transfer(&mut state, &draft, None);
    let err = state.finish_run(cmd).unwrap().unwrap();
    let report = err.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert!(draft.text[err.selection.start..err.selection.end].starts_with(".dc"));
}

#[test]
fn bipolar_temperature_sweeps_check_gain_and_signed_terminal_currents() {
    let mut state = NetlistEditorState::default();
    let text = "Thermal gain
VC c 0 .45
VB b 0 .45
VE e 0 0
Q1 c b e amp DTEMP=10
Q2 c b e amp TEMP=27 DTEMP=100
.model amp NPN(IS=2p TNOM=27 BF=100 XTB=1 XTI=2 EG=.9)
.dc TEMP -33 67 50 NPN amp(XTB) LIST 1 2 1
.end";
    let info = open(&mut state, text);
    let command = transfer(&mut state, &info, None);
    let reply = state.finish_run(command).unwrap().unwrap();
    assert_eq!(reply.text, text);
    let data = &serde_json::to_value(&reply).unwrap()["compilation"]["transfer"];
    assert_eq!(data["columns"][0], "TEMP");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (row, t) in rows.iter().zip([250.15_f64, 300.15, 350.15]) {
        for (start, exp) in [(4_usize, 1), (10, 2), (16, 1)] {
            let ic = -row[start].as_f64().unwrap();
            let ib = -row[start + 1].as_f64().unwrap();
            let ie = -row[start + 2].as_f64().unwrap();
            assert!(ic > 0. && ib > 0. && (ic + ib + ie).abs() < 1e-12);
            let fixed = 2e-12 * (0.45 * 1.602_176_634e-19 / (1.380_649e-23 * 300.15_f64)).exp_m1();
            // The two parallel BE shunts draw base current independently of beta.
            let beta = (ic - fixed) / (ib - fixed / 100. - 0.9e-12);
            assert!((beta / 100. - (t / 300.15).powi(exp)).abs() < 1e-8);
        }
    }
    let draft = change(
        &mut state,
        &reply,
        Command::Text {
            text: text.replace("DTEMP=10\n", "DTEMP=-250\n"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let cmd = transfer(&mut state, &draft, None);
    let err = state.finish_run(cmd).unwrap().unwrap();
    let report = err.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert!(draft.text[err.selection.start..err.selection.end].starts_with(".dc"));
}

#[test]
fn diode_bias_uses_each_ambient_and_preserves_local_overrides() {
    let mut state = NetlistEditorState::default();
    let text = "Matched diodes
I1 0 out 1m
D1 out 0 pair
I2 0 fixed 1m
D2 fixed 0 pair TEMP=27
.model pair D(IS=1p N=2 XTI=0 EG=0)
.dc TEMP 27 127 50
.end";
    let info = open(&mut state, text);
    let command = transfer(&mut state, &info, None);
    let reply = state.finish_run(command).unwrap().unwrap();
    assert_eq!(reply.text, text);
    let data = &serde_json::to_value(&reply).unwrap()["compilation"]["transfer"];
    assert_eq!(
        data["columns"],
        serde_json::json!(["TEMP", "V(out)", "V(fixed)"])
    );
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (row, t) in rows.iter().zip([300.15, 350.15, 400.15]) {
        for (i, kelvin) in [(1, t), (2, 300.15)] {
            let v = row[i].as_f64().unwrap();
            let scale = 2. * 1.380_649e-23 * kelvin / 1.602_176_634e-19;
            let current = 1e-12 * (v + (v / scale).exp_m1());
            assert!((current - 1e-3).abs() < 1e-12);
        }
    }
}

#[test]
fn shared_model_axes_preserve_the_draft_and_reject_invalid_trials() {
    let mut state = NetlistEditorState::default();
    let text = "Film parameters
I1 0 out 1m
R1 out 0 sheet NRS=10 M=2 SCALE=1.5
.model sheet R(RSH=100 TC1=2m TNOM=17)
.dc R sheet(RSH) 50 150 50 TEMP LIST -33 17 67
.end";
    let info = open(&mut state, text);
    let command = transfer(&mut state, &info, None);
    let reply = state.finish_run(command).unwrap().unwrap();
    assert_eq!(reply.text, text);
    let data = &serde_json::to_value(&reply).unwrap()["compilation"]["transfer"];
    assert_eq!(data["columns"][0], "R sheet(RSH)");
    assert_eq!(data["columns"][3], "V(out) [TEMP=67]");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (row, r) in rows.iter().zip([50., 100., 150.]) {
        assert!((row[0].as_f64().unwrap() - r).abs() < 1e-10);
        for (i, f) in [0.9, 1., 1.1].into_iter().enumerate() {
            let v = row[1 + i].as_f64().unwrap();
            assert!(f64::mul_add(0.0075 * r, f, -v).abs() < 1e-10);
        }
    }
    let draft = change(
        &mut state,
        &reply,
        Command::Text {
            text: text.replace("50 150 50", "100 0 -50"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let command = transfer(&mut state, &draft, None);
    let error = state.finish_run(command).unwrap().unwrap();
    let report = error.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert!(draft.text[error.selection.start..error.selection.end].starts_with(".dc"));
}

#[test]
fn ambient_sweeps_update_effective_sheet_resistance_at_every_sample() {
    let mut state = NetlistEditorState::default();
    let text = "Ambient resistance
V1 in 0 6
Rfilm in out sheet NRS=10 SCALE=1.5 M=2 DTEMP=10
Rload out 0 1k
.model sheet R(RSH=100 TC1=2m TC2=10u TNOM=17)
.dc TEMP -43 57 50 Rfilm LIST 1k 2k
.end";
    let info = open(&mut state, text);
    let command = transfer(&mut state, &info, None);
    let reply = state.finish_run(command).unwrap().unwrap();
    let data = &serde_json::to_value(&reply).unwrap()["compilation"]["transfer"];
    assert_eq!(data["columns"][0], "TEMP");
    assert_eq!(data["columns"][5], "V(out) [Rfilm=2000]");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (row, t) in rows.iter().zip([-43., 7., 57.]) {
        assert!((row[0].as_f64().unwrap() - t).abs() < 1e-10);
        let dt = t - 7.;
        let f = 1e-5_f64.mul_add(dt, 2e-3).mul_add(dt, 1.);
        for (start, nominal) in [(1_usize, 1000.), (4, 2000.)] {
            let v = row[start + 1].as_f64().unwrap();
            let current = -row[start + 2].as_f64().unwrap();
            assert!(current.mul_add(-1000., v).abs() < 1e-10);
            assert!(current.mul_add(0.75 * nominal * f, v - 6.).abs() < 1e-10);
        }
    }
}

#[test]
fn resistor_sweeps_publish_the_nominal_grid_and_clear_results_on_failure() {
    let mut state = NetlistEditorState::default();
    let text = "Resistance and supply sweep
V1 in 0 6
R1 in out 2k film M=2 SCALE=1.5 TEMP=77
R2 out 0 1k
.model film R(TC1=1m TNOM=27)
.dc r1 1k 3k 1k V1 LIST 6 3 6
.end";
    let info = open(&mut state, text);
    let command = transfer(&mut state, &info, None);
    let reply = state.finish_run(command).unwrap().unwrap();
    let data = &serde_json::to_value(&reply).unwrap()["compilation"]["transfer"];
    assert_eq!(data["columns"][0], "R1");
    assert_eq!(data["columns"][9], "I(V1) [V1=6 #2]");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (row, r) in rows.iter().zip([1000., 2000., 3000.]) {
        assert!((row[0].as_f64().unwrap() - r).abs() < 1e-10);
        let current = 6. / (1000. + r * 1.5 * 1.05 / 2.);
        assert!(f64::mul_add(current, -1000., row[2].as_f64().unwrap()).abs() < 1e-10);
        assert!((row[6].as_f64().unwrap() + current / 2.).abs() < 1e-14);
        assert!((row[9].as_f64().unwrap() + current).abs() < 1e-14);
    }
    let draft = change(
        &mut state,
        &reply,
        Command::Text {
            text: text.replace("1k 3k 1k", "2k 0 -1k"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let bad = transfer(&mut state, &draft, None);
    let failure = state.finish_run(bad).unwrap().unwrap();
    let report = failure.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert!(draft.text[failure.selection.start..failure.selection.end].starts_with(".dc"));
}

#[test]
fn transfer_settings_use_only_draft_sources_and_never_publish_partial_results() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, SOURCE);
    let first = transfer(&mut state, &info, None);
    let setup = state.finish_run(first).unwrap().unwrap();
    let json = serde_json::to_value(&setup).unwrap();
    assert_eq!(
        json["compilation"]["transfer"],
        serde_json::json!({"type":"settings","sources":["Vref","R7","TEMP"]})
    );
    let mut settings = DcTransferSettings::default();
    settings.main.input = "Vref".into();
    settings.main.points = "5".into();
    let done = transfer(&mut state, &setup, Some(&settings));
    let reply = state.finish_run(done).unwrap().unwrap();
    let json = serde_json::to_value(&reply).unwrap();
    assert_eq!(
        json["compilation"]["transfer"]["rows"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    let late = transfer(&mut state, &reply, Some(&settings));
    let bad = open(&mut state, "Bad\nVx a 0 1\n.dc Vx 0 1 2\n.end");
    assert!(state.finish_run(late).is_err());
    let done = transfer(&mut state, &bad, None);
    let failure = state.finish_run(done).unwrap().unwrap();
    let report = failure.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert!(bad.text[failure.selection.start..failure.selection.end].starts_with(".dc"));
}

fn sweep(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    settings: Option<&AcTransferSettings>,
) -> CompletedRun {
    let command = serde_json::from_value(serde_json::json!({
        "type":"acTransfer","text":info.text,"generation":info.generation,"settings":settings
    }))
    .unwrap();
    state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve()
}

#[test]
fn ac_sweep_reports_the_edited_source_and_rejects_late_results() {
    let mut state = NetlistEditorState::default();
    let original = open(&mut state, SOURCE);
    let text = "Edited\nVrail In 0 AC 2 45\nR1 In Out 1k\nR2 Out 0 3k\n.ac DEC 2 10 1k\n.end";
    let draft = change(
        &mut state,
        &original,
        Command::Text {
            text: text.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let old = sweep(&mut state, &draft, None);
    let fresh = sweep(&mut state, &draft, None);
    assert!(state.finish_run(old).is_err());
    let done = state.finish_run(fresh).unwrap().unwrap();
    assert!(done.modified && done.can_undo);
    assert_eq!(done.text, text);
    let json = serde_json::to_value(&done).unwrap();
    let result = &json["compilation"]["transfer"];
    assert_eq!(result["type"], "acResults");
    let row = &result["voltage"]["rows"][1];
    assert!((row[0].as_f64().unwrap() - 100.).abs() < 1e-10);
    assert!((row[3].as_f64().unwrap() - 1.5).abs() < 1e-12);
    assert!((row[4].as_f64().unwrap() - 45.).abs() < 1e-12);
    assert_eq!(
        result["current"]["plots"][1]["curves"][0]["name"],
        "I(Vrail)"
    );
    let late = sweep(&mut state, &done, None);
    change(&mut state, &done, Command::Undo).unwrap();
    assert!(state.finish_run(late).is_err());
}

#[test]
fn ac_sweep_dialog_retries_and_diagnostics_are_bound_to_the_source() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, SOURCE);
    let ask = sweep(&mut state, &info, None);
    let setup = state.finish_run(ask).unwrap().unwrap();
    assert_eq!(
        serde_json::to_value(&setup).unwrap()["compilation"]["transfer"]["type"],
        "acSettings"
    );
    let mut fields = AcTransferSettings {
        points: "0".into(),
        ..Default::default()
    };
    let failed = sweep(&mut state, &setup, Some(&fields));
    let retry = state.finish_run(failed).unwrap().unwrap();
    assert!(!retry.compilation.as_ref().unwrap().success);
    fields.points = "7".into();
    let done = sweep(&mut state, &retry, Some(&fields));
    let reply = state.finish_run(done).unwrap().unwrap();
    assert_eq!(
        serde_json::to_value(&reply).unwrap()["compilation"]["transfer"]["voltage"]["rows"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    let late = sweep(&mut state, &reply, Some(&fields));
    let bad = open(&mut state, "Bad\nVx a 0 1\n.ac LIN 65536 1 4\n.end");
    assert!(state.finish_run(late).is_err());
    let done = sweep(&mut state, &bad, None);
    let failure = state.finish_run(done).unwrap().unwrap();
    let report = failure.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert!(bad.text[failure.selection.start..failure.selection.end].starts_with(".ac"));
}

fn transient(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    settings: Option<&TransientSettings>,
) -> CompletedRun {
    let command = serde_json::from_value(serde_json::json!({
        "type":"transient","text":info.text,"generation":info.generation,"settings":settings
    }))
    .unwrap();
    state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve()
}

#[test]
fn transient_binds_an_unsaved_initial_condition_and_rejects_replaced_runs() {
    let mut state = NetlistEditorState::default();
    let original = open(&mut state, SOURCE);
    let text = "Edited\nVrail In 0 5\nR1 In Out 1k\nC1 Out 0 1u IC=2\n.tran 10u 100u UIC\n.end";
    let draft = change(
        &mut state,
        &original,
        Command::Text {
            text: text.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let old = transient(&mut state, &draft, None);
    let new = transient(&mut state, &draft, None);
    assert!(state.finish_run(old).is_err());
    let done = state.finish_run(new).unwrap().unwrap();
    assert!(done.can_undo && done.modified);
    assert_eq!(done.text, text);
    let json = serde_json::to_value(&done).unwrap();
    let data = &json["compilation"]["transfer"];
    assert_eq!(data["type"], "transientResults");
    assert_eq!(
        data["columns"],
        serde_json::json!(["time", "V(In)", "V(Out)", "I(Vrail)"])
    );
    assert_eq!(data["rows"].as_array().unwrap().len(), 11);
    assert!((data["rows"][0][2].as_f64().unwrap() - 2.).abs() < 1e-12);
    let late = transient(&mut state, &done, None);
    change(&mut state, &done, Command::Undo).unwrap();
    assert!(state.finish_run(late).is_err());
}

#[test]
fn transient_settings_retry_and_old_diagnostics_cannot_cross_sessions() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, SOURCE);
    let ask = transient(&mut state, &info, None);
    let setup = state.finish_run(ask).unwrap().unwrap();
    assert_eq!(
        serde_json::to_value(&setup).unwrap()["compilation"]["transfer"]["type"],
        "transientSettings"
    );
    let mut fields = TransientSettings {
        end_display: "0".into(),
        ..Default::default()
    };
    let failed = transient(&mut state, &setup, Some(&fields));
    let retry = state.finish_run(failed).unwrap().unwrap();
    assert!(!retry.compilation.as_ref().unwrap().success);
    fields.end_display = "10u".into();
    let done = transient(&mut state, &retry, Some(&fields));
    let reply = state.finish_run(done).unwrap().unwrap();
    assert_eq!(
        serde_json::to_value(&reply).unwrap()["compilation"]["transfer"]["rows"]
            .as_array()
            .unwrap()
            .len(),
        1001
    );
    let late = transient(&mut state, &reply, Some(&fields));
    let bad = open(&mut state, "Bad\nVx a 0 1\n.tran 1p 5\n.end");
    assert!(state.finish_run(late).is_err());
    let done = transient(&mut state, &bad, None);
    let failure = state.finish_run(done).unwrap().unwrap();
    let report = failure.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert!(bad.text[failure.selection.start..failure.selection.end].starts_with(".tran"));
    let old = transient(&mut state, &failure, None);
    let other = open(&mut state, SOURCE);
    assert!(state.finish_run(old).is_err());
    assert_eq!(state.info().unwrap().revision, other.revision);
    assert_eq!(state.document.editor.selection, 0..0);
}

fn erc(info: &NetlistEditorInfo) -> Command {
    serde_json::from_value(serde_json::json!({
        "type":"erc", "generation":info.generation, "text":info.text
    }))
    .unwrap()
}

#[test]
fn erc_uses_committed_matrix_and_the_exact_edited_draft() {
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "Generated\nR1 loose 0 1k\n.end");
    let draft = change(
        &mut state,
        &info,
        Command::Text {
            text: SOURCE.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let mut rules = ErcOptions::default();
    rules
        .matrix
        .set_symmetric(4, 4, tiara_core::analysis_options::ErcRule::Error);
    assert!(
        state
            .prepare_analysis_command(
                &draft.session,
                draft.revision,
                erc(&info),
                Some(rules.clone())
            )
            .is_err()
    );
    assert!(
        state
            .prepare_analysis_command(&draft.session, draft.revision, erc(&draft), None)
            .is_err()
    );
    let before = state.document.clone();
    let ticket = state
        .prepare_analysis_command(&draft.session, draft.revision, erc(&draft), Some(rules))
        .unwrap();
    let reply = state.finish_run(ticket.solve()).unwrap().unwrap();
    assert_eq!(before, state.document);
    let result = serde_json::to_value(reply.compilation.unwrap()).unwrap();
    assert_eq!(result["findings"][0]["severity"], "error");
    let start = SOURCE.find("a 0").unwrap();
    assert_eq!(
        result["findings"][0]["targets"][0],
        serde_json::json!({"start":start, "end":start + 1})
    );
    assert!(state.info().unwrap().compilation.is_none());
}

#[test]
fn erc_rejects_replaced_sessions_and_superseding_commands() {
    let mut state = NetlistEditorState::default();
    let mut info = open(&mut state, SOURCE);
    for transition in 0..3 {
        let ticket = state
            .prepare_analysis_command(
                &info.session,
                info.revision,
                erc(&info),
                Some(ErcOptions::default()),
            )
            .unwrap();
        match transition {
            0 => {
                prepare(&mut state, &info).unwrap();
            }
            1 => {
                info = open(&mut state, SOURCE);
            }
            _ => {
                state.document.editor.record_editor_text("Changed".into());
                assert!(state.document.editor.undo());
            }
        }
        assert!(state.finish_run(ticket.solve()).is_err());
        assert!(state.info().unwrap().compilation.is_none());
    }
}

#[test]
fn erc_compile_errors_select_source_without_partial_findings() {
    let mut state = NetlistEditorState::default();
    let info = open(
        &mut state,
        "Draft \u{1f600}\r\nR1 loose 0 1k\nX1 a 0 foo\n.end",
    );
    let ticket = state
        .prepare_analysis_command(
            &info.session,
            info.revision,
            erc(&info),
            Some(ErcOptions::default()),
        )
        .unwrap();
    let result = state.finish_run(ticket.solve()).unwrap().unwrap();
    let report = result.compilation.unwrap();
    assert!(!report.success && report.findings.is_none());
    assert_eq!(
        &info.text[result.selection.start..result.selection.end],
        "X1"
    );
}

#[test]
fn jfet_geometry_edits_preserve_charge_and_distinguish_parallel_flicker() {
    let source = r"JFET gate geometry and flicker noise
Vdd rail 0 5
Vg gate 0 -1
Rload rail out 1k
J1 out gate 0 amp W=10u L=5u NF=3 M=2
+ IC=3,-1
.model amp NJF(VTO=-2 BETA=100u IS=100p PB=1 CGS=2p CGD=1p KF=1e-15 AF=1.5)
.options GMIN=0
.op
.noise V(out) Vg DEC 1 1 100Meg
.tran 1n 20n UIC
.end";
    let mut state = NetlistEditorState::default();
    let mut info = open(&mut state, SOURCE);
    for (fields, area, copies) in [
        ("NF=3 M=2", 6_f64, 2_f64),
        ("NF=1 M=6", 2., 6.),
        ("AREA=4 NF=3 M=2", 4., 2.),
    ] {
        let text = source.replace("NF=3 M=2", fields);
        let draft = change(
            &mut state,
            &info,
            Command::Text {
                text: text.clone(),
                selection: None,
            },
        )
        .unwrap()
        .unwrap();
        let dc = dispatch(&mut state, &draft);
        let bias = state.finish_run(dc).unwrap().unwrap();
        let json = serde_json::to_value(&bias).unwrap();
        let voltages = json["compilation"]["voltages"].as_array().unwrap();
        let drain = voltages.iter().find(|r| r["node"] == "out").unwrap();
        let target = (area * copies).mul_add(-1e3 * (1e-4 + 1e-10), 5.);
        assert!((drain["volts"].as_f64().unwrap() - target).abs() < 1e-10);
        let timed = transient(&mut state, &bias, None);
        let result = state.finish_run(timed).unwrap().unwrap();
        let json = serde_json::to_value(&result).unwrap();
        let table = &json["compilation"]["transfer"];
        let col = table["columns"]
            .as_array()
            .unwrap()
            .iter()
            .position(|v| v == "V(out)")
            .unwrap();
        let first = table["rows"][0][col].as_f64().unwrap();
        let next = table["rows"][1][col].as_f64().unwrap();
        assert!((first - 3.).abs() < 1e-12 && next > first && next < target);
        // Change in drain-side depletion charge equals the net charging
        // current at the backward Euler endpoint times one nanosecond.
        let dq = 2e-12 * area * copies * ((2. + next).sqrt() - (2. + first).sqrt());
        assert!((target - next).mul_add(-1e-12, dq).abs() < 1e-20);
        let command = Command::Noise {
            text: text.clone(),
            generation: result.generation,
        };
        let run = state
            .prepare_analysis_command(&result.session, result.revision, command, None)
            .unwrap()
            .solve();
        info = state.finish_run(run).unwrap().unwrap();
        assert_eq!(info.text, text);
        let report = info.compilation.as_ref().unwrap();
        let Some(Transfer::NoiseResults { columns, rows, .. }) = &report.transfer else {
            panic!("{}", report.message)
        };
        let flicker = columns
            .iter()
            .position(|name| name == "J1 flicker [V/√Hz]")
            .unwrap();
        // At 1 Hz the output conductance dominates the gate-drain admittance.
        let power = (rows[0][flicker].unwrap() / 1e3).powi(2);
        let expected = copies * 1e-15 * (area * 1e-4).powf(1.5);
        assert!((power / expected - 1.).abs() < 1e-10);
    }
    let text = source.replace("NF=3", "NF=1.5");
    let draft = change(
        &mut state,
        &info,
        Command::Text {
            text,
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let run = dispatch(&mut state, &draft);
    let failed = state.finish_run(run).unwrap().unwrap();
    let report = failed.compilation.unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &failed.text[failed.selection.start..failed.selection.end],
        "1.5"
    );
}

#[test]
fn jfet_initial_voltage_edits_change_only_saved_startup_and_select_errors() {
    let source = r"JFET gate discharge
V1 bias 0 -1
Rg bias gate 1k
J1 0 gate 0 amp IC=0,-3
.model amp NJF(CGS=1p IS=1e-24 PB=1)
.options GMIN=0 CHGTOL=1e-17 TRTOL=1
.tran 250p 5n 0 250p UIC
.end";
    let mut state = NetlistEditorState::default();
    let mut info = open(&mut state, SOURCE);
    for (text, start) in [
        (source.to_owned(), -3.),
        (source.replace(",-3", ",-2"), -2.),
        (source.replace(" UIC", ""), -1.),
    ] {
        let draft = change(
            &mut state,
            &info,
            Command::Text {
                text,
                selection: None,
            },
        )
        .unwrap()
        .unwrap();
        let run = transient(&mut state, &draft, None);
        info = state.finish_run(run).unwrap().unwrap();
        let json = serde_json::to_value(&info).unwrap();
        let result = &json["compilation"]["transfer"];
        assert_eq!(result["columns"][2], "V(gate)");
        let rows = result["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 21);
        assert!((rows[0][2].as_f64().unwrap() - start).abs() < 1e-12);
        assert!((rows[20][2].as_f64().unwrap() + 1.).abs() < 0.002);
    }
    for (text, token) in [
        (source.replace(",-3", ",\n+ invalid"), "invalid"),
        (source.replace("Rg bias gate 1k", "Vg gate 0 -1"), "J1"),
    ] {
        let draft = change(
            &mut state,
            &info,
            Command::Text {
                text,
                selection: None,
            },
        )
        .unwrap()
        .unwrap();
        let run = transient(&mut state, &draft, None);
        info = state.finish_run(run).unwrap().unwrap();
        let result = info.compilation.as_ref().unwrap();
        assert!(!result.success && result.transfer.is_none());
        assert_eq!(&info.text[info.selection.start..info.selection.end], token);
    }
}

#[test]
fn jfet_editor_commands_follow_the_unsaved_model_and_select_invalid_fields() {
    let mut state = NetlistEditorState::default();
    let source = r"JFET common source
Vdd Supply 0 DC 5 AC 0
Rd Supply Out 10k
J1 Out Gate 0 Amp
Vg Gate 0 DC -1 AC 1 PWL(0 -1 1n -0.5 100n -0.5)
.model Amp NJF(VTO=-2 BETA=100u CGS=2p CGD=1p PB=1)
.op
.dc Vg -2 -0.5 0.5
.ac LIN 2 1meg 3meg
.tran 1n 100n 0 10p
.end";
    let info = open(&mut state, source);
    let dc = dispatch(&mut state, &info);
    let bias = state.finish_run(dc).unwrap().unwrap();
    let json = serde_json::to_value(&bias).unwrap();
    let rows = json["compilation"]["voltages"].as_array().unwrap();
    let drain = rows.iter().find(|row| row["node"] == "Out").unwrap();
    assert!((drain["volts"].as_f64().unwrap() - 4.).abs() < 1e-7);

    let grid = transfer(&mut state, &bias, None);
    let swept = state.finish_run(grid).unwrap().unwrap();
    let json = serde_json::to_value(&swept).unwrap();
    let table = &json["compilation"]["transfer"];
    assert_eq!(table["columns"][2], "V(Out)");
    assert!((table["rows"][3][2].as_f64().unwrap() - 2.75).abs() < 1e-7);

    let ac = sweep(&mut state, &swept, None);
    let frequency = state.finish_run(ac).unwrap().unwrap();
    let json = serde_json::to_value(&frequency).unwrap();
    let response = &json["compilation"]["transfer"];
    assert_eq!(response["current"]["columns"][3], "I(Vg)");
    let volts = &response["voltage"];
    let col = volts["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(Out)")
        .unwrap();
    let gain = volts["rows"][0][col].as_f64().unwrap();
    assert!((1.99..2.).contains(&gain));

    let timed = transient(&mut state, &frequency, None);
    let trace = state.finish_run(timed).unwrap().unwrap();
    let json = serde_json::to_value(&trace).unwrap();
    let tr = &json["compilation"]["transfer"];
    assert_eq!(tr["columns"][2], "V(Out)");
    let samples = tr["rows"].as_array().unwrap();
    assert_eq!(samples.len(), 101);
    // The finer internal grid resolves gate-drain feedthrough before settling.
    assert!((4.30..4.32).contains(&samples[1][2].as_f64().unwrap()));
    assert!((samples[100][2].as_f64().unwrap() - 2.75).abs() < 1e-6);
    let draft = change(
        &mut state,
        &trace,
        Command::Text {
            text: source.replace("100u", "50u"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let changed = dispatch(&mut state, &draft);
    let done = state.finish_run(changed).unwrap().unwrap();
    let json = serde_json::to_value(&done).unwrap();
    let drain = json["compilation"]["voltages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["node"] == "Out")
        .unwrap();
    assert!((drain["volts"].as_f64().unwrap() - 4.5).abs() < 1e-7);
    let invalid = change(
        &mut state,
        &done,
        Command::Text {
            text: source.replace("CGS=2p", "CGS=-2p"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let failed = transient(&mut state, &invalid, None);
    let reply = state.finish_run(failed).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &reply.text[reply.selection.start..reply.selection.end],
        "-2p"
    );
}

#[test]
fn mosfet_draft_runs_dc_ac_and_transient_and_selects_unsupported_level() {
    let mut state = NetlistEditorState::default();
    let source = r"MOS common source
Vdd Supply 0 DC 5
Rd Supply Out 1k
Cload Out 0 10p
M1 out Gate 0 0 Amp W=100u L=100u
Vg gate 0 DC 2 AC 1
.model amp NMOS(VTO=1
+ LEVEL=1 KP=1m)
.op
.dc Vg 1 3 1
.ac LIN 2 10meg 20meg
.tran 1n 51n 0 10p
.end";
    let info = open(&mut state, source);
    let task = dispatch(&mut state, &info);
    let bias = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&bias).unwrap();
    let out = json["compilation"]["voltages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["node"] == "Out")
        .unwrap();
    assert!((out["volts"].as_f64().unwrap() - 4.5).abs() < 1e-8);
    let task = transfer(&mut state, &bias, None);
    let swept = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&swept).unwrap();
    let t = &json["compilation"]["transfer"];
    assert_eq!(t["columns"][2], "V(Out)");
    assert!((t["rows"][2][2].as_f64().unwrap() - 3.).abs() < 1e-8);
    let task = sweep(&mut state, &swept, None);
    let ac = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&ac).unwrap();
    let table = &json["compilation"]["transfer"]["voltage"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(Out)")
        .unwrap();
    let gain = 1e-3 / (1e-3_f64 + 1e-12).hypot(std::f64::consts::TAU * 1e7 * 1e-11);
    assert!((table["rows"][0][col].as_f64().unwrap() - gain).abs() < 1e-10);
    let draft = change(
        &mut state,
        &ac,
        Command::Text {
            text: source.replace("DC 2 AC 1", "DC 1 PWL(0 1 1n 2 51n 2)"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = transient(&mut state, &draft, None);
    let tr = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&tr).unwrap();
    let t = &json["compilation"]["transfer"];
    assert_eq!(t["columns"][2], "V(Out)");
    let rows = t["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 52);
    let final_v = rows[51][2].as_f64().unwrap();
    assert!((4.503..4.504).contains(&final_v));
    let bad = change(
        &mut state,
        &tr,
        Command::Text {
            text: source.replace("LEVEL=1", "LEVEL=49"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = dispatch(&mut state, &bad);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &reply.text[reply.selection.start..reply.selection.end],
        "49"
    );
}

#[test]
fn pmos_draft_reports_current_into_the_drain_voltage_source() {
    let source = r"PMOS
M1 d g s s PM W=10u L=1u
VS s 0 3
VG g 0 1
VD d 0 0
.model PM PMOS(VTO=-0.8 KP=40u)
.dc VD 0 2.5 2.5
.end";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let task = transfer(&mut state, &info, None);
    let reply = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&reply).unwrap();
    let table = &json["compilation"]["transfer"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "I(VD)")
        .unwrap();
    let rows = table["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    // VSG=2 V gives 1.2 V overdrive. Both the saturated and linear
    // drain currents enter the positive terminal of the sensing source.
    let beta = 40e-6 * 10.;
    for (row, drop) in rows.iter().zip([1.2, 0.5]) {
        let expected = beta * drop * (-0.5_f64).mul_add(drop, 1.2);
        assert!((row[col].as_f64().unwrap() - expected).abs() < 4e-12);
    }
}

#[test]
fn bipolar_draft_publishes_bias_sweeps_and_clears_stale_results() {
    let mut state = NetlistEditorState::default();
    let source = r"Common emitter with substrate capacitance
Vcc rail 0 DC 10
Rc rail Out 4.7k
Ib 0 Base DC 10u AC 1u
Q1 Out Base 0 Sub Amp
Vs Sub 0 0
.model Amp NPN(IS=1e-16 BF=100 CJS=10p VJS=.75 MJS=.5)
.op
.dc Ib 5u 15u 5u
.ac lin 3 1meg 3meg
.end";
    let info = open(&mut state, source);
    let task = dispatch(&mut state, &info);
    let bias = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&bias).unwrap();
    let out = json["compilation"]["voltages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["node"] == "Out")
        .unwrap();
    assert!((out["volts"].as_f64().unwrap() - 5.3).abs() < 3e-6);
    let task = transfer(&mut state, &bias, None);
    let swept = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&swept).unwrap();
    let table = &json["compilation"]["transfer"];
    assert_eq!(table["columns"][2], "V(Out)");
    assert!((table["rows"][2][2].as_f64().unwrap() - 2.95).abs() < 3e-6);
    let task = sweep(&mut state, &swept, None);
    let ac = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&ac).unwrap();
    let table = &json["compilation"]["transfer"]["voltage"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(Out)")
        .unwrap();
    let cap = 10e-12 / (1_f64 + 5.3 / 0.75).sqrt();
    let want = 1e-4 / (1_f64 / 4700.).hypot(std::f64::consts::TAU * 1e6 * cap);
    assert!((table["rows"][0][col].as_f64().unwrap() - want).abs() < 1e-6);
    let draft = change(
        &mut state,
        &ac,
        Command::Text {
            text: r"PNP substrate charging through a 10k resistor
Vin in 0 DC 0 PWL(0 0 1p -5 500n -5)
Rc in Out 10k
Q1 Out 0 0 0 Amp
.model Amp PNP(SUBS=1 CJS=10p MJS=0)
.tran 10n 500n 0 50p
.end"
                .into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = transient(&mut state, &draft, None);
    let tr = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&tr).unwrap();
    let t = &json["compilation"]["transfer"];
    assert_eq!(t["columns"][2], "V(Out)");
    assert!((5_f64.mul_add(1. - (-1_f64).exp(), t["rows"][10][2].as_f64().unwrap())).abs() < 5e-4);
    let bad = change(
        &mut state,
        &tr,
        Command::Text {
            text: source.replace("BF=100", "BF=100\n+ DTEMP=15"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = dispatch(&mut state, &bad);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &reply.text[reply.selection.start..reply.selection.end],
        "DTEMP"
    );
}

#[test]
fn switch_draft_preserves_memory_and_selects_missing_sensor() {
    let mut state = NetlistEditorState::default();
    let source = r"Voltage switch with memory
Vdd rail 0 DC 10 AC 1
Rload rail Out 999
S1 Out 0 control 0 Gate ON
Vctrl control 0 DC 2.5
.model Gate SW(VT=2.5 VH=.5 RON=1 ROFF=1meg)
.op
.dc Vctrl 4 1 -0.5
.ac lin 2 1k 3k
.end";
    let info = open(&mut state, source);
    let task = dispatch(&mut state, &info);
    let bias = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&bias).unwrap();
    let out = json["compilation"]["voltages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["node"] == "Out")
        .unwrap();
    let on = 10. / (999. + 1.);
    let off = 10. * 1e6 / (999. + 1e6);
    assert!((out["volts"].as_f64().unwrap() - on).abs() < 1e-12);
    let task = transfer(&mut state, &bias, None);
    let swept = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&swept).unwrap();
    let table = &json["compilation"]["transfer"];
    assert_eq!(table["columns"][2], "V(Out)");
    let rows = table["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 7);
    for (row, want) in rows.iter().zip([on, on, on, on, on, off, off]) {
        assert!((row[2].as_f64().unwrap() - want).abs() < 1e-10);
    }
    let task = sweep(&mut state, &swept, None);
    let ac = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&ac).unwrap();
    let table = &json["compilation"]["transfer"]["voltage"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(Out)")
        .unwrap();
    assert!((table["rows"][0][col].as_f64().unwrap() - on / 10.).abs() < 1e-12);
    let current = r"Current switch with signed sensor
Vdd rail 0 10
Rload rail Out 999
W1 Out 0 Vsense Gate OFF
Ictrl 0 drive PWL(0 -2m 1u 0 2u 2m 3u 1m 4u 0 5u -2m)
Vsense drive 0 0
.model Gate CSW(IT=1m IH=.2m RON=1 ROFF=1meg)
.tran 1u 5u 0 100n
.end";
    let draft = change(
        &mut state,
        &ac,
        Command::Text {
            text: current.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = transient(&mut state, &draft, None);
    let tr = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&tr).unwrap();
    let t = &json["compilation"]["transfer"];
    assert_eq!(t["columns"][2], "V(Out)");
    let rows = t["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 6);
    for (row, want) in rows.iter().zip([off, off, on, on, off, off]) {
        assert!((row[2].as_f64().unwrap() - want).abs() < 1e-10);
    }
    let bad = change(
        &mut state,
        &tr,
        Command::Text {
            text: current.replacen("Vsense", "Vmissing", 1),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = dispatch(&mut state, &bad);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &reply.text[reply.selection.start..reply.selection.end],
        "Vmissing"
    );
}

#[test]
fn parallel_passives_report_total_current_and_select_invalid_multiplier() {
    let mut state = NetlistEditorState::default();
    let source = r"Parallel passive components
Iprobe 0 rc DC 1m AC 1
Rbank rc 0 1k M=4
Cbank rc 0 1u IC=1
+ M = 4
Icoil 0 out DC 0 AC 1
Rload out 0 1
Vsense out coil 0
Lbank coil 0 1m m=4 IC=1
.op
.dc Iprobe 0 2m 1m
.ac lin 2 159.154943091895 318.30988618379
.noise V(rc) Iprobe DEC 10 1 1Meg
.tran 1u 2.5m 0 1u UIC
.end";
    let info = open(&mut state, source);
    let task = transient(&mut state, &info, None);
    let result = state.finish_run(task).unwrap().unwrap();
    let report = result.compilation.as_ref().unwrap();
    let Some(Transfer::TransientResults { columns, rows, .. }) = &report.transfer else {
        panic!("{}", report.message)
    };
    let sense = columns.iter().position(|v| v == "I(Vsense)").unwrap();
    assert_eq!(rows.len(), 2501);
    assert!((rows[0][sense] - 1.).abs() < 1e-12);
    assert!((rows[250][sense] - (-1.0_f64).exp()).abs() < 8e-4);
    let bad = change(
        &mut state,
        &result,
        Command::Text {
            text: source.replace("+ M = 4", "+ M = -4"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = transient(&mut state, &bad, None);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &reply.text[reply.selection.start..reply.selection.end],
        "-4"
    );
}

#[test]
fn current_driven_uic_uses_the_right_limit_and_rejects_an_incompatible_edit() {
    let source = r"Current-driven windings at startup
Ip 0 p PWL(0 0 1m 1)
Is 0 s PWL(0 0 1m 2)
Lp p 0 iron TEMP=67
Ls s 0 1m
K1 Lp Ls 0.25
.model iron L(IND=1.25663706127m TNOM=17 TC1=-2m)
.tran 10u 1m 0 1u UIC
.end";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let task = transient(&mut state, &info, None);
    let result = state.finish_run(task).unwrap().unwrap();
    let report = result.compilation.as_ref().unwrap();
    let Some(Transfer::TransientResults { columns, rows, .. }) = &report.transfer else {
        panic!("{}", report.message)
    };
    let primary = 1.256_637_061_27e-3 * 0.9;
    let mutual = 0.25 * (primary * 1e-3_f64).sqrt();
    for (name, expected) in [
        ("V(p)", primary.mul_add(1000., 2000. * mutual)),
        ("V(s)", mutual.mul_add(1000., 2.)),
    ] {
        let col = columns.iter().position(|v| v == name).unwrap();
        assert!((rows[0][col] - expected).abs() < 1e-10);
        assert!((rows[100][col] - expected).abs() < 1e-10);
    }
    let bad = change(
        &mut state,
        &result,
        Command::Text {
            text: source.replace("TEMP=67", "TEMP=67 IC=1m"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = transient(&mut state, &bad, None);
    let response = state.finish_run(task).unwrap().unwrap();
    let rejection = response.compilation.unwrap();
    assert!(!rejection.success && rejection.transfer.is_none());
    assert!(rejection.message.contains("Inconsistent held currents"));
}

#[test]
fn scaled_windings_check_energy_before_publishing_a_sweep() {
    let source = r"Parallel windings with a resistive load
Ip 0 primary DC 0 AC 1 PWL(0 0 10m 10)
Lp primary 0 1m M=4
Ls secondary 0 4m M=2
K1 Lp Ls 0.125
Rload secondary 0 2
.ac lin 2 159.154943091895 318.30988618379
.tran 10u 5m 0 1u
.end";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let task = sweep(&mut state, &info, None);
    let ac = state.finish_run(task).unwrap().unwrap();
    let report = ac.compilation.as_ref().unwrap();
    let Some(Transfer::AcResults { voltage, .. }) = &report.transfer else {
        panic!("{}", report.message)
    };
    let col = voltage
        .columns
        .iter()
        .position(|v| v == "V(secondary)")
        .unwrap();
    assert!((0.125_f64.mul_add(-2_f64.sqrt(), voltage.rows[0][col])).abs() < 1e-10);
    let bad = change(
        &mut state,
        &ac,
        Command::Text {
            text: source.replace("0.125", "0.4"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = sweep(&mut state, &bad, None);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &reply.text[reply.selection.start..reply.selection.end],
        "0.4"
    );
}

#[test]
fn coupling_draft_solves_sweeps_and_current_ramps_and_selects_missing_winding() {
    let source = r"Mutual inductance
Ip 0 primary DC 0 AC 1 PWL(0 0 10m 10)
Lp primary 0 1m
Ls secondary 0 4m
K1 Lp Ls -.5
.op
.ac lin 2 100 300
.tran 1m 5m 0 100u
.end";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let task = dispatch(&mut state, &info);
    let bias = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&bias).unwrap();
    let nodes = json["compilation"]["voltages"].as_array().unwrap();
    assert_eq!(nodes.len(), 2);
    assert!(
        nodes
            .iter()
            .all(|n| n["volts"].as_f64().unwrap().abs() < 1e-12)
    );
    let task = sweep(&mut state, &bias, None);
    let ac = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&ac).unwrap();
    let table = &json["compilation"]["transfer"]["voltage"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(secondary)")
        .unwrap();
    let value = table["rows"][0][col].as_f64().unwrap();
    assert!(std::f64::consts::TAU.mul_add(-0.1, value).abs() < 1e-10);
    let task = transient(&mut state, &ac, None);
    let tr = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&tr).unwrap();
    let table = &json["compilation"]["transfer"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(secondary)")
        .unwrap();
    let rows = table["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 6);
    for row in rows.iter().skip(1) {
        assert!((row[col].as_f64().unwrap() + 1.).abs() < 1e-10);
    }
    let bad = change(
        &mut state,
        &tr,
        Command::Text {
            text: source.replace("Lp Ls", "Lp Lmissing"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = dispatch(&mut state, &bad);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &reply.text[reply.selection.start..reply.selection.end],
        "Lmissing"
    );
}

#[test]
fn dispersive_cable_returns_the_front_and_clears_the_trace_after_invalid_edit() {
    let source = r"Dispersive cable
Vin in 0 DC 1 PULSE(1 2 1n 0 0 10n 20n)
Rs in a 50
O1 a 0 b ref copper
Vref ref 0 3
Rl b ref 50
.model copper LTRA(R=10 L=250n C=100p LEN=1)
.tran .5n 8n 0 .25n
.end";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let task = transient(&mut state, &info, None);
    let tr = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&tr).unwrap();
    let table = &json["compilation"]["transfer"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(b)")
        .unwrap();
    let rows = table["rows"].as_array().unwrap();
    let initial = 3. + 50. / 110.;
    let after = 0.5_f64.mul_add((-0.1_f64).exp(), initial);
    assert_eq!(rows.len(), 17);
    for (index, want) in [(11, initial), (12, after)] {
        assert!((rows[index][col].as_f64().unwrap() - want).abs() < 1e-10);
    }

    let bad = change(
        &mut state,
        &tr,
        Command::Text {
            text: source.replace("R=10 L=250n C=100p", "R=1e-200 C=1e-200"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = transient(&mut state, &bad, None);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &reply.text[reply.selection.start..reply.selection.end],
        "O1"
    );
}

#[test]
fn distributed_line_sweep_and_model_diagnostic_use_the_current_draft() {
    let source = r"Matched cable
Vin in 0 DC 1 AC 1 PWL(0 1 1n 2 12n 2)
Rs in a 50
O1 a 0 b ref copper
Vref ref 0 3
Rl b ref 50
.model Copper LTRA(r=5 l=250n g=2m c=100p len=1)
.op
.ac lin 2 50Meg 150Meg
.tran .5n 8n 0 .4n
.end";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let task = dispatch(&mut state, &info);
    let bias = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&bias).unwrap();
    let nodes = json["compilation"]["voltages"].as_array().unwrap();
    let out = nodes.iter().find(|r| r["node"] == "b").unwrap();
    let gain = 0.5 * (-0.1_f64).exp();
    assert!((out["volts"].as_f64().unwrap() - (3. + gain)).abs() < 1e-10);
    let task = sweep(&mut state, &bias, None);
    let ac = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&ac).unwrap();
    let table = &json["compilation"]["transfer"]["voltage"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(b)")
        .unwrap();
    let rows = table["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for row in rows {
        assert!((row[col].as_f64().unwrap() - gain).abs() < 1e-10);
    }

    let task = transient(&mut state, &ac, None);
    let tr = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&tr).unwrap();
    let table = &json["compilation"]["transfer"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(b)")
        .unwrap();
    let rows = table["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 17);
    for (row, k) in rows.iter().zip(0..=16) {
        let factor = 0.5_f64.mul_add(f64::from((k - 10).clamp(0, 2)), 1.);
        assert!((row[col].as_f64().unwrap() - factor.mul_add(gain, 3.)).abs() < 1e-10);
    }

    let bad = change(
        &mut state,
        &tr,
        Command::Text {
            text: source.replace("g=2m", "g=-2m"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = dispatch(&mut state, &bad);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &reply.text[reply.selection.start..reply.selection.end],
        "-2m"
    );
}

#[test]
fn current_driven_line_starts_from_the_ramp_and_rejects_nonzero_initial_current() {
    let source = r"Current ramp into a series RL line
I1 0 a PWL(0 0 1u 1 4u 1)
O1 a 0 b ref cable
Vref ref 0 3
Rload b ref 4
.model cable LTRA(R=2 L=1u LEN=1)
.tran 10n 4u UIC
.end";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let task = transient(&mut state, &info, None);
    let result = state.finish_run(task).unwrap().unwrap();
    let report = result.compilation.as_ref().unwrap();
    let Some(Transfer::TransientResults { columns, rows, .. }) = &report.transfer else {
        panic!("{}", report.message)
    };
    let column = |name: &str| columns.iter().position(|v| v == name).unwrap();
    assert_eq!(rows.len(), 401);
    for (i, row) in rows.iter().enumerate() {
        let amps = (row[0] / 1e-6).min(1.);
        let inductive = if i <= 100 { 1. } else { 0. };
        assert!((row[column("V(a)")] - amps.mul_add(6., inductive)).abs() < 1e-10);
        assert!((row[column("V(b)")] - amps.mul_add(4., 3.)).abs() < 1e-10);
        assert!(row[column("I(Vref)")].abs() < 1e-10);
    }

    let bad = change(
        &mut state,
        &result,
        Command::Text {
            text: source.replace("PWL(0 0", "PWL(0 1"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = transient(&mut state, &bad, None);
    let result = state
        .finish_run(task)
        .unwrap()
        .unwrap()
        .compilation
        .unwrap();
    assert!(!result.success && result.transfer.is_none());
    assert!(result.message.contains("Inconsistent held currents"));
}

#[test]
fn editor_transient_solves_lumped_line_paths_with_independent_returns() {
    let source = r"Two paths with a 1 us time constant
Vin in 0 1
Vref ref 0 3
Oseries in 0 vrl ref series
Rload vrl ref 40
Rfeed in tap 10
Yshunt tap 0 vgc 0 shunt LEN=2
Rout vgc 0 50
.model series LTRA(R=5 L=25u LEN=2)
.model shunt TXL(G=2.5m C=62.5n LENGTH=1)
.tran 10n 4u 0 1n UIC
.end";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let task = transient(&mut state, &info, None);
    let result = state.finish_run(task).unwrap().unwrap();
    let report = result.compilation.as_ref().unwrap();
    let Some(Transfer::TransientResults { columns, rows, .. }) = &report.transfer else {
        panic!("{}", report.message)
    };
    assert_eq!(rows.len(), 401);
    for (column, reference) in [("V(vrl)", 3.), ("V(vgc)", 0.)] {
        let index = columns.iter().position(|v| v == column).unwrap();
        for row in rows {
            let expected = (-0.8_f64).mul_add((-row[0] / 1e-6).exp_m1(), reference);
            assert!(
                (row[index] - expected).abs() < 2e-4,
                "{row:?} vs {expected}"
            );
        }
    }
}

#[test]
fn line_draft_runs_differential_ports_and_selects_conflicting_delay() {
    let source = r"Quarter wave
Vin in 0 DC 1 AC 1 PWL(0 1 1n 2 6n 2)
Rs in a 50
T1 a 0 b ref Z0=50 F=125meg
Vref ref 0 3
RL b ref 50
.op
.ac lin 2 125meg 375meg
.tran 1n 5n
.end";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let task = dispatch(&mut state, &info);
    let bias = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&bias).unwrap();
    let nodes = json["compilation"]["voltages"].as_array().unwrap();
    let out = nodes.iter().find(|r| r["node"] == "b").unwrap();
    assert!((out["volts"].as_f64().unwrap() - 3.5).abs() < 1e-10);
    let task = sweep(&mut state, &bias, None);
    let ac = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&ac).unwrap();
    let table = &json["compilation"]["transfer"]["voltage"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(b)")
        .unwrap();
    for row in table["rows"].as_array().unwrap() {
        assert!((row[col].as_f64().unwrap() - 0.5).abs() < 1e-10);
    }
    let task = transient(&mut state, &ac, None);
    let tr = state.finish_run(task).unwrap().unwrap();
    let json = serde_json::to_value(&tr).unwrap();
    let table = &json["compilation"]["transfer"];
    let col = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|v| v == "V(b)")
        .unwrap();
    let rows = table["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 6);
    for (row, want) in rows.iter().zip([3.5, 3.5, 3.5, 4., 4., 4.]) {
        assert!((row[col].as_f64().unwrap() - want).abs() < 1e-10);
    }
    let bad = change(
        &mut state,
        &tr,
        Command::Text {
            text: source.replace("F=125meg", "F=125meg TD=2n"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = dispatch(&mut state, &bad);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.as_ref().unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(
        &reply.text[reply.selection.start..reply.selection.end],
        "TD"
    );
}

#[test]
fn noise_run_binds_draft_serializes_null_and_rejects_late_answers() {
    let mut state = NetlistEditorState::default();
    let info = open(
        &mut state,
        "Isolated\nV1 a 0 1\nR1 b 0 1k\n.noise V(b) V1 lin 2 10 100\n.end",
    );
    let run = |state: &mut NetlistEditorState, info: &NetlistEditorInfo| {
        let command = serde_json::from_value(
            serde_json::json!({"type":"noise","text":info.text,"generation":info.generation}),
        )
        .unwrap();
        state
            .prepare_analysis_command(&info.session, info.revision, command, None)
            .unwrap()
            .solve()
    };
    let superseded = run(&mut state, &info);
    let fresh = run(&mut state, &info);
    assert!(state.finish_run(superseded).is_err());
    let report = state
        .finish_run(fresh)
        .unwrap()
        .unwrap()
        .compilation
        .unwrap();
    let data = serde_json::to_value(report.transfer.unwrap()).unwrap();
    assert_eq!(data["type"], "noiseResults");
    assert_eq!(data["probe"], "V(b,0)");
    assert!(data["rows"][0][2].is_null());
    assert!(data["rows"][1][3].as_f64().unwrap() > 0.);
    let bad = open(
        &mut state,
        "Error\nV1 a 0 1\n.noise V(a) V2 lin 2 10 100\n.end",
    );
    let failed = run(&mut state, &bad);
    let error = state.finish_run(failed).unwrap().unwrap();
    assert!(!error.compilation.unwrap().success);
    assert_eq!(&bad.text[error.selection.start..error.selection.end], "V2");
}

#[test]
fn noise_run_reports_a_single_correlated_cable_contribution() {
    let source = r"Matched line noise
Vin in 0 0
Rs in a 50
O1 a 0 b 0 cable
RL b 0 50
.model cable LTRA(R=5 L=250n G=2m C=100p LEN=1)
.options TEMP=27
.noise V(b) Vin LIN 3 1Meg 101Meg
.end";
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, source);
    let command = Command::Noise {
        text: info.text.clone(),
        generation: info.generation,
    };
    let task = state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve();
    let report = state
        .finish_run(task)
        .unwrap()
        .unwrap()
        .compilation
        .unwrap();
    let Some(Transfer::NoiseResults { columns, rows, .. }) = report.transfer else {
        panic!("{}", report.message)
    };
    let index = columns
        .iter()
        .position(|name| name == "O1 thermal [V/√Hz]")
        .unwrap();
    assert_eq!(columns.len(), 8);
    assert_eq!(rows.len(), 3);
    let matched = 1.380_649e-23 * 300.15 * 50_f64;
    let cable = (-matched * (-0.2_f64).exp_m1()).sqrt();
    let output = (2. * matched).sqrt();
    for row in &rows {
        assert!((row[index].unwrap() / cable - 1.).abs() < 1e-11);
        assert!((row[1].unwrap() / output - 1.).abs() < 1e-11);
    }
    assert!((rows[2][3].unwrap() / (output * 1e4) - 1.).abs() < 1e-11);
}

#[test]
fn editor_noise_exposes_intrinsic_and_series_sources_from_local_models() {
    let mut state = NetlistEditorState::default();
    let text = "Local noise\nVdd rail 0 5\nVg g 0 -1\nRload rail out 10k\nJ1 out g 0 amp\n.model amp NJF(RD=70 RS=45)\nD1 0 out rev\n.model rev D(IS=1n KF=1e-16 AF=1)\n.noise V(out) Vg DEC 1 1 100\n.end";
    let info = open(&mut state, text);
    let command = Command::Noise {
        text: info.text.clone(),
        generation: info.generation,
    };
    let run = state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve();
    let report = state.finish_run(run).unwrap().unwrap().compilation.unwrap();
    let Some(Transfer::NoiseResults { columns, rows, .. }) = report.transfer else {
        panic!("{}", report.message)
    };
    assert_eq!(rows.len(), 3);
    for term in [
        "J1 channel",
        "J1 gate-source",
        "J1 gate-drain",
        "J1 drain resistance",
        "J1 source resistance",
        "D1 flicker",
    ] {
        let column = columns
            .iter()
            .position(|name| name == &format!("{term} [V/√Hz]"))
            .unwrap();
        assert!(rows[0][column].unwrap() > 0., "{term}");
    }
}

#[test]
fn editor_resolves_passive_models_and_selects_invalid_plate_dimensions() {
    let mut state = NetlistEditorState::default();
    let run = |state: &mut NetlistEditorState, info: &NetlistEditorInfo| {
        let command = Command::Noise {
            text: info.text.clone(),
            generation: info.generation,
        };
        let report = state
            .prepare_analysis_command(&info.session, info.revision, command, None)
            .unwrap()
            .solve();
        state.finish_run(report).unwrap().unwrap()
    };
    let text = r"Passive model checks
Iprobe 0 out DC 1m AC 1
Rfilm out 0 Sheet L=21u TEMP=67 M=2
Cplate out 0 plate TEMP=67 M=2
Idrive 0 p AC 1
Lp p 0 winding TEMP=67
Ls s 0 1m
K1 Lp Ls 0.25
.model sheet R(RSH=40 DEFW=5u SHORT=1u NARROW=1u
+ TC1=2m TC2=10u TNOM=17)
.model plate C(CJ=2m CJSW=1n DEFL=10u DEFW=10u TC1=2m TNOM=17)
.model winding L(CSECT=4u LENGTH=40m MU=1000 NT=100 TC1=-2m TNOM=17)
.op
.ac DEC 10 1 10G
.noise V(out) Iprobe DEC 10 1 10G
.end";
    let info = open(&mut state, text);
    let response = run(&mut state, &info);
    let report = response.compilation.as_ref().unwrap();
    let Some(Transfer::NoiseResults { columns, rows, .. }) = &report.transfer else {
        panic!("{}", report.message)
    };
    assert_eq!(rows.len(), 101);
    assert_eq!(columns[5], "Rfilm thermal [V/√Hz]");
    let r = 45. * 19. / 3. / 2.;
    let cap = 2. * 1.1 * (1e-9_f64.mul_add(40e-6, 2e-3 * 100e-12));
    for row in rows {
        let gain = r / 1_f64.hypot(std::f64::consts::TAU * row[0].unwrap() * r * cap);
        assert!((row[4].unwrap() / gain - 1.).abs() < 1e-10);
    }
    let bad = change(
        &mut state,
        &response,
        Command::Text {
            text: text.replace("0 plate TEMP", "0 plate W=0 TEMP"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let rejected = run(&mut state, &bad);
    let error = rejected.compilation.unwrap();
    assert!(!error.success && error.transfer.is_none());
    assert!(error.message.contains("positive dimension"));
    assert_eq!(
        &bad.text[rejected.selection.start..rejected.selection.end],
        "0"
    );
}

#[test]
fn editor_applies_local_resistor_temperatures_and_rejects_nonphysical_edits() {
    let mut state = NetlistEditorState::default();
    let run = |state: &mut NetlistEditorState, info: &NetlistEditorInfo| {
        let command = Command::Noise {
            text: info.text.clone(),
            generation: info.generation,
        };
        let report = state
            .prepare_analysis_command(&info.session, info.revision, command, None)
            .unwrap()
            .solve();
        state.finish_run(report).unwrap().unwrap()
    };
    let text = r"Parallel resistors at different temperatures
Iprobe 0 out DC 1m AC 1
Rhot out 0 1k TC1=1m TEMP=127
Rwarm out 0 2k TC2=1e-5 DTEMP=50
.op
.noise V(out) Iprobe DEC 10 1 1Meg
.end";
    let info = open(&mut state, text);
    let response = run(&mut state, &info);
    let report = response.compilation.as_ref().unwrap();
    let Some(Transfer::NoiseResults { columns, rows, .. }) = &report.transfer else {
        panic!("{}", report.message)
    };
    assert_eq!(rows.len(), 61);
    assert_eq!(columns[5], "Rhot thermal [V/√Hz]");
    assert_eq!(columns[6], "Rwarm thermal [V/√Hz]");
    let r = 1100. * 2050. / 3150.;
    let temperature = 400.15_f64.mul_add(2050., 350.15 * 1100.) / 3150.;
    let expected = 4. * 1.380_649e-23 * temperature * r;
    for row in rows {
        assert!((row[1].unwrap().powi(2) / expected - 1.).abs() < 1e-10);
    }
    let bad = change(
        &mut state,
        &response,
        Command::Text {
            text: text.replace("TEMP=127", "TEMP=-273.15"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let rejected = run(&mut state, &bad);
    let error = rejected.compilation.unwrap();
    assert!(!error.success && error.transfer.is_none());
    assert!(error.message.contains("absolute zero"));
    assert_eq!(
        &bad.text[rejected.selection.start..rejected.selection.end],
        "-273.15"
    );
}

#[test]
fn editor_reports_mosfet_flicker_with_explicit_frequency_law() {
    let mut state = NetlistEditorState::default();
    let text = "MOS1 flicker at unit overdrive\nVdd rail 0 5\nVg gate 0 2\nRload rail out 100\nIprobe 0 out 0 AC 1\nM1 out gate 0 0 amp W=20u L=3u\n.model amp NMOS(LEVEL=1 KP=100u VTO=1 LD=0.5u TOX=100n KF=1e-22 AF=1.5 NLEV=3)\n.noise V(out) Iprobe DEC 10 1 1Meg\n.end";
    let info = open(&mut state, text);
    let command = Command::Noise {
        text: info.text.clone(),
        generation: info.generation,
    };
    let run = state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve();
    let report = state.finish_run(run).unwrap().unwrap().compilation.unwrap();
    let Some(Transfer::NoiseResults { columns, rows, .. }) = report.transfer else {
        panic!("{}", report.message)
    };
    let index = columns
        .iter()
        .position(|name| name == "M1 flicker [V/√Hz]")
        .unwrap();
    let power = |i: usize| (rows[i][index].unwrap() / rows[i][4].unwrap()).powi(2);
    assert_eq!(rows.len(), 61);
    assert!((power(0) / power(20) - 1000.).abs() < 1e-8);
}

#[test]
fn editor_reports_mosfet_body_and_lead_spectra_from_an_unsaved_deck() {
    let mut state = NetlistEditorState::default();
    let text = "Source-degenerated MOS1 amplifier\nVdd rail 0 5\nVg g 0 1.91 AC 1\nRload rail out 2k\nCload out 0 10n\nM1 out g 0 0 amp W=20u L=1u\n.model amp NMOS(LEVEL=1 KP=100u VTO=0.7 PHI=0.64 GAMMA=0.4 RS=170 RD=200)\n.op\n.noise V(out) Vg DEC 20 1 1Meg\n.end";
    let info = open(&mut state, text);
    let command = Command::Noise {
        text: info.text.clone(),
        generation: info.generation,
    };
    let run = state
        .prepare_analysis_command(&info.session, info.revision, command, None)
        .unwrap()
        .solve();
    let report = state.finish_run(run).unwrap().unwrap().compilation.unwrap();
    let Some(Transfer::NoiseResults { columns, rows, .. }) = report.transfer else {
        panic!("{}", report.message)
    };
    assert_eq!(rows.len(), 121);
    for term in [
        "M1 channel",
        "M1 body-drain",
        "M1 body-source",
        "M1 drain resistance",
        "M1 source resistance",
    ] {
        assert!(columns.contains(&format!("{term} [V/√Hz]")));
    }
    // A common load pole rolls off output signal and noise together.
    assert!(rows[120][1].unwrap() < rows[0][1].unwrap() / 100.);
    assert!((rows[0][2].unwrap() / rows[120][2].unwrap() - 1.).abs() < 1e-9);
}

#[test]
fn editor_resolves_bipolar_noise_terms_and_rejects_an_unsupported_bias_edit() {
    let mut state = NetlistEditorState::default();
    let run = |state: &mut NetlistEditorState, info: &NetlistEditorInfo| {
        let command = Command::Noise {
            text: info.text.clone(),
            generation: info.generation,
        };
        let report = state
            .prepare_analysis_command(&info.session, info.revision, command, None)
            .unwrap()
            .solve();
        state.finish_run(report).unwrap().unwrap()
    };
    let text = "Bipolar\nVin in 0 0.62\nVcc rail 0 3\nRin in b 1k\nRload rail c 2k\nQ1 c b 0 amp\n.model amp NPN(IS=10f RB=180 RC=75 RE=20 KF=1e-12 AF=1.5)\n.noise V(c) Vin DEC 1 1 100\n.end";
    let info = open(&mut state, text);
    let response = run(&mut state, &info);
    let report = response.compilation.as_ref().unwrap();
    let Some(Transfer::NoiseResults { columns, rows, .. }) = &report.transfer else {
        panic!("{}", report.message)
    };
    assert_eq!(rows.len(), 3);
    for term in [
        "collector-emitter",
        "base-emitter",
        "base-collector",
        "flicker",
        "collector resistance",
        "base resistance",
        "emitter resistance",
    ] {
        let index = columns
            .iter()
            .position(|name| name == &format!("Q1 {term} [V/√Hz]"))
            .unwrap();
        assert!(rows[0][index].unwrap() > 0.);
    }
    let bad = change(
        &mut state,
        &response,
        Command::Text {
            text: text.replace("IS=10f", "IS=10f IKF=5m"),
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let rejected = run(&mut state, &bad);
    let error = rejected.compilation.unwrap();
    assert!(!error.success && error.transfer.is_none());
    assert!(error.message.contains("IKF"));
    assert_eq!(
        &bad.text[rejected.selection.start..rejected.selection.end],
        "Q1"
    );
}

#[test]
fn diffusive_lines_report_only_finite_rows_and_identify_singular_times() {
    // At one diffusion time the far-end fraction for a prescribed step
    // and open RC (dual shorted LG) is the same alternating series.
    let fraction = 1.
        - (0..8)
            .map(|n| {
                let k = (f64::from(n) + 0.5) * std::f64::consts::PI;
                let term = 2. * (-k * k).exp() / k;
                if n % 2 == 0 { term } else { -term }
            })
            .sum::<f64>();
    for (parts, column, scale) in [
        (
            "Vin a 0 1\nO1 a 0 b 0 cab\n.model cab LTRA(R=50 C=20n LEN=1)",
            "V(b)",
            1.,
        ),
        (
            "Iin 0 a 20m\nY1 a 0 b 0 cab LEN=1\nVs b 0 0\n.model cab TXL(L=50u G=20m LENGTH=2)",
            "I(Vs)",
            0.02,
        ),
    ] {
        let source = format!("Diffusion\n{parts}\n.tran 125n 1u 0 125n UIC\n.end");
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, &source);
        let task = transient(&mut state, &info, None);
        let tr = state.finish_run(task).unwrap().unwrap();
        let report = tr.compilation.as_ref().unwrap();
        assert!(report.success, "{}", report.message);
        assert!(
            report.message.contains("unbounded at 0e0 s"),
            "{}",
            report.message
        );
        let json = serde_json::to_value(&tr).unwrap();
        let table = &json["compilation"]["transfer"];
        assert_eq!(table["omitted"], serde_json::json!([0.0]));
        let col = table["columns"]
            .as_array()
            .unwrap()
            .iter()
            .position(|v| v == column)
            .unwrap();
        let rows = table["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 8);
        for (i, row) in rows.iter().enumerate() {
            assert!(
                (f64::from(u32::try_from(i + 1).unwrap())
                    .mul_add(-125e-9, row[0].as_f64().unwrap()))
                .abs()
                    < 1e-20
            );
            assert!(
                row.as_array()
                    .unwrap()
                    .iter()
                    .all(|v| v.as_f64().is_some_and(f64::is_finite))
            );
        }
        assert!((rows[7][col].as_f64().unwrap() / scale - fraction).abs() < 1e-11);
    }
}
