use super::*;
use crate::ComponentLibrary;
use tiara_circuit::schematic_document::Point;
mod digital;
mod impedance_readings;

#[test]
fn interactive_host_delayed_commands_cannot_restart_after_stop_or_change_a_new_owner() {
    let mut workspace = workspace();
    let old = workspace.interactive_status();
    workspace.stop_interactive_owned(&old.owner, &old.epoch);
    assert!(
        workspace
            .begin_interactive_owned(&old.owner, &old.epoch, &ComponentLibrary::at(None), 0)
            .unwrap()
            .is_none()
    );
    assert!(
        !workspace
            .select_interactive_mode_owned(&old.owner, &old.epoch, Mode::Ac)
            .running
    );
    assert_eq!(workspace.interactive_status().mode, Mode::Dc);
    let first = start(&mut workspace);
    workspace.stop_interactive_owned(&old.owner, &old.epoch);
    assert_eq!(workspace.interactive_status().session, first.session);
    let old = workspace.interactive_status();
    workspace.new_document(true);
    let current = start(&mut workspace);
    assert!(
        workspace
            .begin_interactive_owned(&old.owner, &old.epoch, &ComponentLibrary::at(None), 0)
            .unwrap()
            .is_none()
    );
    workspace.stop_interactive_owned(&old.owner, &old.epoch);
    assert_eq!(workspace.interactive_status().session, current.session);
}

fn workspace() -> Workspace {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    workspace
}

fn start(workspace: &mut Workspace) -> InteractiveStatus {
    let job = workspace
        .begin_interactive(&ComponentLibrary::at(None), 2)
        .unwrap()
        .unwrap();
    workspace.finish_interactive(job.execute()).unwrap()
}

fn change_value(workspace: &mut Workspace, label: &str, value: &str) {
    let editor = workspace.active_mut();
    let id = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == label)
        .unwrap()
        .id;
    editor.sheet.set_value(id, value);
}

#[test]
fn interactive_host_dc_replaces_one_page_and_idle_ticks_do_not_create_work() {
    let mut workspace = workspace();
    workspace.select_interactive_mode(Mode::Ac);
    let selected = workspace.select_interactive_mode(Mode::Dc);
    assert_eq!(selected.mode, Mode::Dc);
    assert!(!selected.running);
    assert!(!selected.busy);
    assert!(selected.analysis.pages.is_empty());
    let source = serde_json::to_value(workspace.snapshot()).unwrap();
    let first = start(&mut workspace);
    assert!(first.running);
    assert!(!first.busy);
    assert_eq!(first.analysis.pages.len(), 1);
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), source);
    let session = first.session.unwrap();
    let same = workspace.select_interactive_mode(Mode::Dc);
    assert!(same.running);
    assert_eq!(same.session.as_deref(), Some(session.as_str()));
    assert!(
        workspace
            .begin_interactive(&ComponentLibrary::at(None), 2)
            .unwrap()
            .is_none()
    );
    for _ in 0..100 {
        assert!(
            workspace
                .prepare_interactive_tick(&session, &ComponentLibrary::at(None))
                .unwrap()
                .is_none()
        );
    }
    change_value(&mut workspace, "V1", "4");
    let job = workspace
        .prepare_interactive_tick(&session, &ComponentLibrary::at(None))
        .unwrap()
        .unwrap();
    let status = workspace.finish_interactive(job.execute()).unwrap();
    assert_eq!(status.analysis.pages.len(), 1);
    assert_eq!(
        status.analysis.result.as_ref().unwrap().id,
        first.analysis.result.unwrap().id
    );
    let table = &status.analysis.result.unwrap().table;
    let output = table
        .columns
        .iter()
        .position(|name| name == "V(2)")
        .unwrap();
    assert!((table.rows[0][output] - 4.0 / 2.0).abs() < 1e-12);
}

#[test]
fn interactive_host_stop_and_restart_reject_old_completions_without_stopping_the_new_session() {
    let mut workspace = workspace();
    let old = workspace
        .begin_interactive(&ComponentLibrary::at(None), 0)
        .unwrap()
        .unwrap();
    assert!(workspace.interactive_status().busy);
    workspace.stop_interactive();
    let current = start(&mut workspace);
    workspace.fail_interactive(old.ticket(), "Stale worker failure");
    assert!(workspace.finish_interactive(old.execute()).is_err());
    assert_eq!(workspace.interactive_status().session, current.session);
    assert!(workspace.interactive_status().running);
}

#[test]
fn interactive_host_switch_away_and_back_invalidates_workers() {
    let mut workspace = workspace();
    let owner = workspace.snapshot().document_id;
    let job = workspace
        .begin_interactive(&ComponentLibrary::at(None), 0)
        .unwrap()
        .unwrap();
    workspace.new_document(true);
    workspace.activate(&owner).unwrap();
    assert!(workspace.finish_interactive(job.execute()).is_err());
    assert!(!workspace.interactive_status().running);
    assert!(workspace.active_mut().analysis_status().result.is_none());
}

#[test]
fn interactive_host_stale_refresh_rolls_back_and_retries_the_latest_circuit() {
    let mut workspace = workspace();
    let first = start(&mut workspace);
    let session = first.session.unwrap();
    change_value(&mut workspace, "V1", "4");
    let job = workspace
        .prepare_interactive_tick(&session, &ComponentLibrary::at(None))
        .unwrap()
        .unwrap();
    assert!(
        workspace
            .prepare_interactive_tick(&session, &ComponentLibrary::at(None))
            .unwrap()
            .is_none()
    );
    change_value(&mut workspace, "V1", "8");
    let stale = workspace.finish_interactive(job.execute()).unwrap();
    assert!(stale.running);
    assert_eq!(
        serde_json::to_value(stale.analysis.result).unwrap(),
        serde_json::to_value(first.analysis.result).unwrap()
    );
    let job = workspace
        .prepare_interactive_tick(&session, &ComponentLibrary::at(None))
        .unwrap()
        .unwrap();
    let status = workspace.finish_interactive(job.execute()).unwrap();
    let table = &status.analysis.result.unwrap().table;
    let output = table
        .columns
        .iter()
        .position(|name| name == "V(2)")
        .unwrap();
    assert!((table.rows[0][output] - 8.0 / 2.0).abs() < 1e-12);
}

#[test]
fn interactive_host_initial_staleness_preserves_previous_results_and_stops() {
    let mut workspace = workspace();
    let first = start(&mut workspace);
    workspace.stop_interactive();
    let job = workspace
        .begin_interactive(&ComponentLibrary::at(None), 0)
        .unwrap()
        .unwrap();
    change_value(&mut workspace, "V1", "8");
    let status = workspace.finish_interactive(job.execute()).unwrap();
    assert!(!status.running);
    assert!(status.notice.unwrap().contains("changed"));
    assert_eq!(
        serde_json::to_value(status.analysis.result).unwrap(),
        serde_json::to_value(first.analysis.result).unwrap()
    );
}

#[test]
fn interactive_host_result_rename_and_other_page_selection_survive_live_updates() {
    let mut workspace = workspace();
    let editor = workspace.active_mut();
    let prepared = editor
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap();
    let other = prepared.execute().unwrap();
    let other_id = other.id.clone();
    editor.finish_analysis(&prepared, other).unwrap();
    let first = start(&mut workspace);
    let session = first.session.unwrap();
    let owner_page = first.analysis.result.unwrap().id;
    workspace
        .active_mut()
        .change_result_page(super::super::super::ResultPageAction::Rename {
            name: "Live divider".into(),
        })
        .unwrap();
    workspace
        .active_mut()
        .change_result_page(crate::ResultPageAction::Activate {
            id: other_id.clone(),
        })
        .unwrap();
    change_value(&mut workspace, "V1", "8");
    let job = workspace
        .prepare_interactive_tick(&session, &ComponentLibrary::at(None))
        .unwrap()
        .unwrap();
    let status = workspace.finish_interactive(job.execute()).unwrap();
    assert_eq!(status.analysis.pages.len(), 2);
    assert_eq!(status.analysis.result.unwrap().id, other_id);
    assert_eq!(
        status
            .analysis
            .pages
            .iter()
            .find(|page| page.id == owner_page)
            .unwrap()
            .name,
        "Live divider"
    );
}

#[test]
fn interactive_host_mode_changes_stop_only_when_the_choice_changes() {
    let mut workspace = workspace();
    let first = start(&mut workspace);
    assert_eq!(
        workspace.select_interactive_mode(Mode::Dc).session,
        first.session
    );
    let status = workspace.select_interactive_mode(Mode::Ac);
    assert!(!status.running);
    assert_eq!(status.mode, Mode::Ac);
    assert!(
        workspace
            .prepare_interactive_tick(&first.session.unwrap(), &ComponentLibrary::at(None))
            .unwrap()
            .is_none()
    );
}

#[test]
fn interactive_host_failed_refresh_stops_without_publishing() {
    let mut workspace = workspace();
    let first = start(&mut workspace);
    let session = first.session.unwrap();
    workspace
        .active_mut()
        .sheet
        .place("R", Point::new(100, 100));
    let status = match workspace.prepare_interactive_tick(&session, &ComponentLibrary::at(None)) {
        Ok(Some(job)) => workspace.finish_interactive(job.execute()).unwrap(),
        Ok(None) | Err(_) => workspace.interactive_status(),
    };
    assert!(!status.running);
    assert_eq!(
        serde_json::to_value(status.analysis.result).unwrap(),
        serde_json::to_value(first.analysis.result).unwrap()
    );
}

fn rc_workspace() -> Workspace {
    use tiara_circuit::schematic_document::Pin;
    use tiara_simulation::analysis_request::StartingPoint;
    let mut workspace = workspace();
    let editor = workspace.active_mut();
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    editor.analysis_settings.transient.end_display = "1m".into();
    editor.analysis_settings.transient.starting_point = StartingPoint::ZeroInitialValues;
    workspace
}

fn last_value(status: &InteractiveStatus, column: &str) -> f64 {
    let table = &status.analysis.result.as_ref().unwrap().table;
    let index = table
        .columns
        .iter()
        .position(|name| name == column)
        .unwrap();
    table.rows.last().unwrap()[index]
}

fn tick(workspace: &mut Workspace, session: &str, library: &ComponentLibrary) -> InteractiveStatus {
    if let Some(job) = workspace
        .prepare_interactive_tick(session, library)
        .unwrap()
    {
        workspace.finish_interactive(job.execute()).unwrap()
    } else {
        workspace.interactive_status()
    }
}

#[test]
fn integration_default_is_captured_for_both_interactive_transient_modes() {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
    for mode in [Mode::Transient, Mode::TransientSingleShot] {
        let mut workspace = rc_workspace();
        let gear = TransientIntegration {
            method: TransientIntegrationMethod::Gear,
            order: 2,
        };
        workspace.configure_transient_integration(gear);
        workspace.select_interactive_mode(mode);
        let job = workspace
            .begin_interactive(&ComponentLibrary::at(None), 2)
            .unwrap()
            .unwrap();
        assert!(
            matches!(&workspace.interactive.pending.as_ref().unwrap().repeat,
            Some(AnalysisRequest::Transient { settings }) if settings.integration == Some(gear))
        );
        let status = workspace.finish_interactive(job.execute()).unwrap();
        assert!(status.notice.is_none(), "{:?}", status.notice);
        assert_eq!(
            workspace
                .active_mut()
                .analysis_settings
                .transient
                .integration,
            None
        );
    }
}

#[test]
fn interactive_host_transient_stale_worker_restores_stored_energy_and_bounded_time_history() {
    let mut workspace = rc_workspace();
    let library = ComponentLibrary::at(None);
    let selected = workspace.select_interactive_mode(Mode::Transient);
    assert_eq!(selected.mode, Mode::Transient);
    assert!(!selected.running);
    assert!(selected.analysis.pages.is_empty());
    let first = start(&mut workspace);
    let session = first.session.unwrap();
    let same = workspace.select_interactive_mode(Mode::Transient);
    assert!(same.running);
    assert_eq!(same.session.as_deref(), Some(session.as_str()));
    let first_tick = tick(&mut workspace, &session, &library);
    let factor = (1.0 + 1e-6 / (500.0 * 1e-6_f64)).powi(-32);
    let initial = 5.0 * (1.0 - factor);
    assert!((last_value(&first_tick, "V(2)") - initial).abs() < 1e-10);
    change_value(&mut workspace, "V1", "4");
    let old = workspace
        .prepare_interactive_tick(&session, &library)
        .unwrap()
        .unwrap();
    change_value(&mut workspace, "V1", "8");
    let stale = workspace.finish_interactive(old.execute()).unwrap();
    assert!((last_value(&stale, "time") - 32e-6).abs() < 1e-15);
    let mut status = tick(&mut workspace, &session, &library);
    assert!((last_value(&status, "time") - 64e-6).abs() < 1e-15);
    assert!((last_value(&status, "V(2)") - (initial - 4.0).mul_add(factor, 4.0)).abs() < 1e-10);
    for _ in 0..40 {
        status = tick(&mut workspace, &session, &library);
    }
    assert_eq!(status.analysis.pages.len(), 1);
    assert!(last_value(&status, "time") > 1e-3);
    assert!(status.analysis.result.unwrap().table.rows.len() <= 1001);
}

#[test]
fn interactive_host_transient_waits_for_display_start_without_empty_result_pages() {
    let mut workspace = rc_workspace();
    workspace
        .active_mut()
        .analysis_settings
        .transient
        .start_display = "1m".into();
    workspace
        .active_mut()
        .analysis_settings
        .transient
        .end_display = "2m".into();
    workspace.select_interactive_mode(Mode::Transient);
    let status = start(&mut workspace);
    assert!(status.running);
    assert!(status.analysis.pages.is_empty());
    let session = status.session.unwrap();
    let library = ComponentLibrary::at(None);
    for _ in 0..31 {
        assert!(
            tick(&mut workspace, &session, &library)
                .analysis
                .pages
                .is_empty()
        );
    }
    let status = tick(&mut workspace, &session, &library);
    assert_eq!(status.analysis.pages.len(), 1);
    assert!(
        status
            .analysis
            .result
            .unwrap()
            .table
            .rows
            .iter()
            .all(|row| row[0] >= 1e-3)
    );
}

#[test]
fn interactive_host_single_shot_is_finite_uses_settings_and_never_leaves_a_live_session() {
    let mut workspace = rc_workspace();
    let selected = workspace.select_interactive_mode(Mode::TransientSingleShot);
    assert_eq!(selected.mode, Mode::TransientSingleShot);
    assert!(!selected.running);
    assert!(selected.analysis.pages.is_empty());
    let status = start(&mut workspace);
    assert!(!status.running);
    assert!(!status.busy);
    assert!(status.session.is_none());
    assert_eq!(status.analysis.pages.len(), 1);
    assert!(status.analysis.can_repeat);
    assert_eq!(status.analysis.result.as_ref().unwrap().curve_width, 2);
    assert!((last_value(&status, "time") - 1e-3).abs() < 1e-12);
    assert!(
        workspace
            .prepare_interactive_tick("old", &ComponentLibrary::at(None))
            .unwrap()
            .is_none()
    );
}

#[test]
fn interactive_host_ac_holds_its_request_and_recomputes_real_rc_diagrams() {
    use tiara_simulation::analysis_request::Spacing;
    let mut workspace = rc_workspace();
    workspace
        .active_mut()
        .analysis_settings
        .ac_transfer
        .sweep_type = Spacing::Linear;
    workspace
        .active_mut()
        .analysis_settings
        .ac_transfer
        .start_frequency = "10".into();
    workspace
        .active_mut()
        .analysis_settings
        .ac_transfer
        .end_frequency = "1000".into();
    workspace.active_mut().analysis_settings.ac_transfer.points = "11".into();
    let selected = workspace.select_interactive_mode(Mode::Ac);
    assert_eq!(selected.mode, Mode::Ac);
    assert!(!selected.running);
    assert!(!selected.busy);
    assert!(selected.analysis.pages.is_empty());
    let status = start(&mut workspace);
    let session = status.session.unwrap();
    let same = workspace.select_interactive_mode(Mode::Ac);
    assert_eq!(same.session.as_deref(), Some(session.as_str()));
    assert!(same.running);
    workspace.active_mut().analysis_settings.ac_transfer.points = "21".into();
    change_value(&mut workspace, "V1", "10 AC 4");
    let status = tick(&mut workspace, &session, &ComponentLibrary::at(None));
    assert_eq!(status.analysis.pages.len(), 1);
    let run = status.analysis.result.unwrap();
    assert_eq!(run.domain, "frequency");
    assert_eq!(run.table.rows.len(), 11);
    assert!(!run.plots.unwrap().is_empty());
    let output = run
        .table
        .columns
        .iter()
        .position(|name| name == "V(2)")
        .unwrap();
    for row in run.table.rows {
        let omega_tau = std::f64::consts::TAU * row[0] * 500.0 * 1e-6;
        assert!((row[output] - 2.0 / omega_tau.mul_add(omega_tau, 1.0).sqrt()).abs() < 1e-10);
    }
    assert_eq!(
        workspace.active_mut().analysis_settings.ac_transfer.points,
        "21"
    );
    let changed = workspace.select_interactive_mode(Mode::Dc);
    assert!(!changed.running);
    assert!(changed.session.is_none());
    assert!(changed.analysis.result.is_some());
}

#[test]
fn interactive_host_scope_changes_and_close_cancel_invalidate_pending_work() {
    let mut workspace = workspace();
    let job = workspace
        .begin_interactive(&ComponentLibrary::at(None), 0)
        .unwrap()
        .unwrap();
    workspace.active_mut().sheet.select_all();
    workspace.active_mut().enter_macro_scope().unwrap();
    assert!(!workspace.interactive_status().running);
    workspace.active_mut().leave_macro_scope().unwrap();
    assert!(workspace.finish_interactive(job.execute()).is_err());
    let job = workspace
        .begin_interactive(&ComponentLibrary::at(None), 0)
        .unwrap()
        .unwrap();
    let close = workspace.prepare_close();
    workspace.finish_close(&close, false).unwrap();
    assert!(workspace.finish_interactive(job.execute()).is_err());
}

#[test]
fn interactive_host_missing_page_and_worker_failure_preserve_existing_results() {
    let mut workspace = workspace();
    let first = start(&mut workspace);
    let session = first.session.unwrap();
    change_value(&mut workspace, "V1", "4");
    let job = workspace
        .prepare_interactive_tick(&session, &ComponentLibrary::at(None))
        .unwrap()
        .unwrap();
    workspace.fail_interactive(job.ticket(), "Worker panic");
    assert!(!workspace.interactive_status().running);
    assert_eq!(
        serde_json::to_value(workspace.interactive_status().analysis.result).unwrap(),
        serde_json::to_value(first.analysis.result).unwrap()
    );
    assert!(workspace.finish_interactive(job.execute()).is_err());
    let next = start(&mut workspace);
    workspace
        .active_mut()
        .change_result_page(crate::ResultPageAction::Delete {
            id: next.analysis.result.unwrap().id,
        })
        .unwrap();
    change_value(&mut workspace, "V1", "8");
    assert!(
        workspace
            .prepare_interactive_tick(&next.session.unwrap(), &ComponentLibrary::at(None))
            .unwrap()
            .is_none()
    );
    assert!(!workspace.interactive_status().running);
    assert_eq!(workspace.interactive_status().analysis.pages.len(), 1);
}

#[test]
fn interactive_host_external_refusal_preserves_previous_results_and_repeat_state() {
    let mut workspace = workspace();
    let first = start(&mut workspace);
    workspace.stop_interactive();
    let mut job = workspace
        .begin_interactive(&ComponentLibrary::at(None), 0)
        .unwrap()
        .unwrap();
    let Calculation::Live(calculation) = &mut job.work else {
        panic!("Expected a live worker")
    };
    calculation
        .netlist
        .lines
        .push("X1 1 0 EXTERNAL_ONLY".into());
    let completed = job.execute_with_fallback(|netlist, reason| {
        assert!(reason.contains("X1"));
        assert!(
            netlist
                .lines
                .iter()
                .any(|line| line.contains("EXTERNAL_ONLY"))
        );
        assert_eq!(netlist.asking, Some(Analysis::OperatingPoint));
        Err("Owned engine refusal".into())
    });
    let status = workspace.finish_interactive(completed).unwrap();
    assert!(!status.running);
    assert!(status.notice.unwrap().contains("Owned engine refusal"));
    assert!(status.analysis.can_repeat);
    assert_eq!(
        serde_json::to_value(status.analysis.result).unwrap(),
        serde_json::to_value(first.analysis.result).unwrap()
    );
}

#[test]
fn interactive_host_native_and_stored_command_guards_preserve_previous_results() {
    use tiara_circuit::schematic_document::SpiceTextAction;
    use tiara_circuit::spice_commands::{CommandRow, PROCESSING_UNSUPPORTED};
    let mut workspace = workspace();
    let first = start(&mut workspace);
    workspace.stop_interactive();
    workspace.active_mut().native_file = true;
    assert!(
        workspace
            .begin_interactive(&ComponentLibrary::at(None), 0)
            .unwrap_err()
            .contains("Native circuit solving")
    );
    workspace.active_mut().native_file = false;
    workspace
        .active_mut()
        .sheet
        .edit_spice_commands(
            &[CommandRow {
                command: ".TEMP".into(),
                value: "25".into(),
            }],
            None,
            SpiceTextAction::Accept,
        )
        .unwrap();
    assert_eq!(
        workspace
            .begin_interactive(&ComponentLibrary::at(None), 0)
            .unwrap_err(),
        PROCESSING_UNSUPPORTED
    );
    assert!(!workspace.interactive_status().running);
    assert_eq!(
        serde_json::to_value(workspace.interactive_status().analysis.result).unwrap(),
        serde_json::to_value(first.analysis.result).unwrap()
    );
}
