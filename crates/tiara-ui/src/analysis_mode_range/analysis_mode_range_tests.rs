use std::cell::RefCell;
use std::rc::Rc;

use tiara_core::goal_functions::{AcGoalKind, AcGoalRecord, AcGoalUnit, DcGoalKind, DcGoalRecord};
use tiara_core::parameter_stepping::{ParameterStepRecord, SweepMode};

use super::{
    AnalysisModel, ControlVisibility, DialogResult, DialogText, HELP_CONTEXT, Message,
    NOTEBOOK_PAGE_HELP_CONTEXT, ObjectRangeRecord, OptimizationMode, OptimizationTarget, Page,
    RecordState, ShowConfiguration, State, TARGET_MODE_CAPTION_RESOURCE, TargetRecord,
};
use crate::{ac_goal_functions, dc_goal_functions, target_setting_editor};

#[test]
fn invalid_optimization_range_skips_model_and_shared_writes() {
    let mut state = State::new(Vec::new());
    drop(state.update(Message::PageSelected(Page::Optimization)));
    drop(state.update(Message::OptimizationStartChanged("10".to_owned())));
    drop(state.update(Message::OptimizationEndChanged("1".to_owned())));
    assert!(!state.accept());
    assert!(state.model().object_ranges.is_empty());
    assert_eq!(
        state.shared_configuration().active_page,
        Page::ParameterStepping
    );
    assert!(!state.query_close());
    assert!(state.query_close());
}

#[test]
fn valid_object_range_is_added_with_its_midpoint() {
    let mut state = State::new(Vec::new());
    drop(state.update(Message::PageSelected(Page::Optimization)));
    drop(state.update(Message::OptimizationStartChanged("2".to_owned())));
    drop(state.update(Message::OptimizationEndChanged("6".to_owned())));
    assert!(state.accept());
    let model = state.model();
    assert_eq!(model.object_ranges.len(), 1);
    assert!((model.object_ranges[0].midpoint - 4.0).abs() <= f64::EPSILON);
    assert_eq!(state.shared_configuration().active_page, Page::Optimization);
}

#[test]
fn stepping_accept_updates_product_and_first_record() {
    let mut state = State::new(Vec::new());
    drop(state.update(Message::SteppingCasesChanged("4".to_owned())));
    assert!(state.accept());
    assert!((state.shared_configuration().stepping_aggregate - 4.0).abs() <= f64::EPSILON);
    assert_eq!(
        state
            .shared_configuration()
            .first_stepping
            .as_ref()
            .map(|record| record.cases),
        Some(4)
    );
}

#[test]
fn remove_deletes_only_the_active_record_family() {
    let mut state = State::new(Vec::new());
    assert!(state.accept());
    drop(state.update(Message::PageSelected(Page::Optimization)));
    drop(state.update(Message::OptimizationStartChanged("1".to_owned())));
    drop(state.update(Message::OptimizationEndChanged("2".to_owned())));
    assert!(state.accept());
    state.remove_and_accept();
    let model = state.model();
    assert_eq!(model.stepping.len(), 1);
    assert!(model.object_ranges.is_empty());
}

#[test]
fn accepted_ac_goal_editor_selects_it_and_keeps_shared_edits() {
    let mut state = State::new(Vec::new());
    drop(state.update(Message::OpenAcGoalFunctions));
    drop(state.update(Message::AcGoalFunctions(
        ac_goal_functions::Message::Checked(AcGoalKind::Maximum, true),
    )));
    drop(state.update(Message::AcGoalFunctions(ac_goal_functions::Message::Ok)));
    drop(state.update(Message::CloseAcGoalFunctions(DialogResult::Accepted)));
    assert_eq!(
        state.selected_target(),
        Some(OptimizationTarget::AcGoalFunctions)
    );
    assert_eq!(state.ac_records().len(), 1);
}

#[test]
fn cancelled_dc_goal_editor_keeps_pending_marker_without_selection() {
    let mut state = State::new(vec![DcGoalRecord::new(DcGoalKind::Value, 1.0, 5.0)]);
    drop(state.update(Message::OpenDcGoalFunctions));
    drop(state.update(Message::CloseDcGoalFunctions(DialogResult::Cancelled)));
    assert_eq!(state.working_target(), OptimizationTarget::DcGoalFunctions);
    assert_eq!(state.selected_target(), None);
    assert_eq!(state.dc_records().len(), 1);
}

#[test]
fn accepted_ac_table_copies_unit_then_selects_button() {
    let mut state = State::new(Vec::new());
    drop(state.update(Message::OpenAcTable));
    drop(state.update(Message::TargetTable(
        target_setting_editor::Message::MeasurementUnitSelected(
            target_setting_editor::MeasurementUnit::Volts,
        ),
    )));
    drop(state.update(Message::TargetTable(target_setting_editor::Message::Accept)));
    drop(state.update(Message::CloseTargetTable(DialogResult::Accepted)));
    assert_eq!(state.selected_target(), Some(OptimizationTarget::AcTable));
    assert_eq!(
        state.measurement_unit,
        target_setting_editor::MeasurementUnit::Volts
    );
}

#[test]
fn target_commit_transfers_and_prunes_prepared_lists() {
    let mut state = State::new(vec![DcGoalRecord::new(DcGoalKind::Maximum, 0.0, 0.0)]);
    state.active_page = Page::Optimization;
    state.optimization_mode = OptimizationMode::Target;
    state.working_target = OptimizationTarget::DcGoalFunctions;
    state.ac_records.borrow_mut().push(AcGoalRecord::new(
        AcGoalKind::Minimum,
        [0.0; 5],
        AcGoalUnit::Decibels,
    ));
    assert!(state.accept());
    let model = state.model();
    assert_eq!(model.targets.len(), 1);
    assert_eq!(model.targets[0].dc_goals.len(), 1);
    assert!(model.targets[0].ac_goals.is_empty());
    assert!(state.dc_records().is_empty());
}

#[test]
fn dc_goal_child_updates_are_forwarded_by_iced_message() {
    let mut state = State::new(Vec::new());
    drop(state.update(Message::OpenDcGoalFunctions));
    drop(state.update(Message::DcGoalFunctions(
        dc_goal_functions::Message::KindSelected(DcGoalKind::Minimum),
    )));
    drop(state.update(Message::DcGoalFunctions(dc_goal_functions::Message::Ok)));
    assert_eq!(state.dc_records()[0].kind, DcGoalKind::Minimum);
}

#[test]
fn create_sets_help_context_and_default_target_selection() {
    let mut state = State::new(Vec::new());

    state.form_create();

    assert_eq!(state.help_context(), HELP_CONTEXT);
    assert_eq!(
        state.selected_target(),
        Some(OptimizationTarget::DcGoalFunctions)
    );
    assert_eq!(state.working_target(), OptimizationTarget::DcGoalFunctions);
}

#[test]
fn show_restores_object_range_and_hides_target_controls() {
    let mut state = State::new(Vec::new());

    state.form_show(ShowConfiguration {
        active_page: Page::Optimization,
        optimization_mode: OptimizationMode::ObjectRange,
        selected_target: OptimizationTarget::AcTable,
        stepping: None,
        optimization_start: 2.5,
        optimization_end: 8.5,
        restricted_remove_mode: false,
    });

    assert_eq!(state.optimization_start, "2.5");
    assert_eq!(state.optimization_end, "8.5");
    assert_eq!(
        state.control_visibility(),
        ControlVisibility {
            target_editors: false,
            object_range: true
        }
    );
    assert!(state.page_change_allowed());
    assert_eq!(state.selected_target(), Some(OptimizationTarget::AcTable));
}

#[test]
fn target_mode_blocks_page_changes_and_localizes_caption_on_activation() {
    struct Text;

    impl DialogText for Text {
        fn localized_text(&self, resource_id: u32) -> String {
            assert_eq!(resource_id, TARGET_MODE_CAPTION_RESOURCE);
            "Localized optimization target".to_owned()
        }
    }

    let mut state = State::new(Vec::new());
    state.form_show(ShowConfiguration {
        active_page: Page::Optimization,
        optimization_mode: OptimizationMode::Target,
        selected_target: OptimizationTarget::DcTable,
        stepping: None,
        optimization_start: 0.0,
        optimization_end: 1.0,
        restricted_remove_mode: false,
    });

    state.form_activate(&Text);

    assert_eq!(state.title(), "Localized optimization target");
    assert_eq!(
        state.control_visibility(),
        ControlVisibility {
            target_editors: true,
            object_range: false
        }
    );
    assert!(!state.page_change_allowed());
    assert!(!state.notebook_changing());
}

#[test]
fn notebook_changing_validates_range_and_change_sets_page_help_context() {
    let mut state = State::new(Vec::new());
    state.form_show(ShowConfiguration {
        active_page: Page::Optimization,
        optimization_mode: OptimizationMode::ObjectRange,
        selected_target: OptimizationTarget::DcGoalFunctions,
        stepping: None,
        optimization_start: 3.0,
        optimization_end: 2.0,
        restricted_remove_mode: false,
    });

    assert!(!state.notebook_changing());
    assert!(state.last_error.is_some());
    drop(state.update(Message::OptimizationEndChanged("4".to_owned())));
    assert!(state.notebook_changing());
    state.notebook_changed();
    assert_eq!(
        state.notebook_page_help_context(),
        NOTEBOOK_PAGE_HELP_CONTEXT
    );
}

#[test]
fn float_edit_error_uses_supplied_text_and_large_object_list_hides_remove() {
    let model = Rc::new(RefCell::new(super::AnalysisModel {
        object_ranges: vec![
            ObjectRangeRecord {
                start: 0.0,
                end: 1.0,
                midpoint: 0.5,
            };
            11
        ],
        ..super::AnalysisModel::default()
    }));
    let mut state = State::with_model(model, Vec::new());
    state.form_show(ShowConfiguration {
        active_page: Page::Optimization,
        optimization_mode: OptimizationMode::ObjectRange,
        selected_target: OptimizationTarget::DcGoalFunctions,
        stepping: None,
        optimization_start: 0.0,
        optimization_end: 1.0,
        restricted_remove_mode: false,
    });

    state.edit_float_error("Recovered float edit error");

    assert_eq!(
        state.last_error.as_deref(),
        Some("Recovered float edit error")
    );
    assert!(!state.remove_visible());
}

#[test]
fn view_builds_each_editor_and_open_child_dialog() {
    let mut state = State::new(Vec::new());

    drop(state.view());

    state.active_page = Page::Optimization;
    state.optimization_mode = OptimizationMode::ObjectRange;
    state.refresh_mode_visibility();
    drop(state.view());

    state.optimization_mode = OptimizationMode::Target;
    state.refresh_mode_visibility();
    state.last_error = Some("Validation error".to_owned());
    state.remove = super::RemoveState::Hidden;
    drop(state.view());

    drop(state.update(Message::OpenDcGoalFunctions));
    drop(state.view());
    drop(state.update(Message::CloseDcGoalFunctions(DialogResult::Cancelled)));

    drop(state.update(Message::OpenAcGoalFunctions));
    drop(state.view());
    drop(state.update(Message::CloseAcGoalFunctions(DialogResult::Cancelled)));

    drop(state.update(Message::OpenDcTable));
    drop(state.view());
    drop(state.update(Message::CloseTargetTable(DialogResult::Cancelled)));
}

#[test]
fn second_stepping_accept_replaces_the_existing_record() {
    let mut state = State::new(Vec::new());

    drop(state.update(Message::SteppingCasesChanged("4".to_owned())));
    assert!(state.accept());
    drop(state.update(Message::SteppingStartChanged("2".to_owned())));
    drop(state.update(Message::SteppingEndChanged("8".to_owned())));
    drop(state.update(Message::SteppingCasesChanged("7".to_owned())));
    assert!(state.accept());

    let model = state.model();
    assert_eq!(model.stepping.len(), 1);
    assert!((model.stepping[0].start - 2.0).abs() <= f64::EPSILON);
    assert!((model.stepping[0].end - 8.0).abs() <= f64::EPSILON);
    assert_eq!(model.stepping[0].cases, 7);
}

#[test]
fn action_messages_accept_then_remove_the_active_record() {
    let mut state = State::new(Vec::new());

    drop(state.update(Message::Accept));
    assert_eq!(state.model().stepping.len(), 1);

    drop(state.update(Message::Remove));
    assert!(state.model().stepping.is_empty());
}

#[test]
fn restricted_remove_requires_an_existing_record_in_each_family() {
    let model = Rc::new(RefCell::new(AnalysisModel {
        stepping: vec![ParameterStepRecord {
            parameter_name: "R1".to_owned(),
            start: 1.0,
            end: 2.0,
            cases: 2,
            sweep_mode: SweepMode::Linear,
            list_values: Vec::new(),
        }],
        object_ranges: vec![ObjectRangeRecord {
            start: 1.0,
            end: 2.0,
            midpoint: 1.5,
        }],
        targets: vec![TargetRecord {
            target: OptimizationTarget::DcTable,
            table: Vec::new(),
            ac_goals: Vec::new(),
            dc_goals: Vec::new(),
            measurement_unit: target_setting_editor::MeasurementUnit::Decibels,
        }],
    }));
    let mut state = State::with_model(model, Vec::new());
    state.remove_policy = super::RemovePolicy::Restricted;

    state.active_page = Page::ParameterStepping;
    state.stepping_disposition = RecordState::New;
    state.refresh_remove_visibility();
    assert!(!state.remove_visible());
    state.stepping_disposition = RecordState::Existing;
    state.refresh_remove_visibility();
    assert!(state.remove_visible());

    state.active_page = Page::Optimization;
    state.optimization_mode = OptimizationMode::ObjectRange;
    state.object_disposition = RecordState::New;
    state.refresh_remove_visibility();
    assert!(!state.remove_visible());
    state.object_disposition = RecordState::Existing;
    state.refresh_remove_visibility();
    assert!(state.remove_visible());

    state.optimization_mode = OptimizationMode::Target;
    state.target_disposition = RecordState::New;
    state.refresh_remove_visibility();
    assert!(!state.remove_visible());
    state.target_disposition = RecordState::Existing;
    state.refresh_remove_visibility();
    assert!(state.remove_visible());
}
