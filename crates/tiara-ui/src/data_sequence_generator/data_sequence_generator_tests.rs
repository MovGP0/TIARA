use tiara_core::data_pattern::{PatternDescriptor, PatternMethod};

use super::*;

#[derive(Default)]
struct Help {
    contexts: Vec<u16>,
}

impl HelpAdapter for Help {
    fn open_context(&mut self, context: u16) {
        self.contexts.push(context);
    }
}

fn record() -> DataSequenceRecord {
    DataSequenceRecord {
        bit_width: 8,
        words: vec![1, 2, 3, 4],
        mode: DataRepresentation::Hexadecimal,
        simulation: tiara_core::data_sequence_generator::SimulationSettings {
            start: 0,
            stop: 3,
            step_time: 0.5,
        },
        pattern: PatternDescriptor {
            method: PatternMethod::FillOne,
            first: 1,
            last: 2,
            initial: 0xFF,
            step: 0,
            limit: 0,
        },
        repeat: false,
    }
}

fn window() -> Result<Window, DataSequenceError> {
    Window::new(record())
}

#[test]
fn fun_0140dfd0_create_clones_record_and_builds_the_initial_grid() -> Result<(), DataSequenceError>
{
    let window = window()?;

    assert_eq!(window.working_record(), &record());
    assert_eq!(window.caller_record(), &record());
    assert_eq!(window.grid_values, ["01", "02", "03", "04"]);
    assert_eq!(window.pattern_low, "1");
    assert_eq!(window.pattern_high, "2");
    assert_eq!(window.simulation_start, "0");
    assert_eq!(window.simulation_stop, "3");
    assert_eq!(window.step_time, "0.5");
    assert!(window.initialization_complete);
    assert!(!window.error_flag);
    Ok(())
}

#[test]
fn fun_0140e8a0_show_selects_cell_one_one() -> Result<(), DataSequenceError> {
    let mut window = window()?;
    window.selected_cell = (3, 0);

    window.show();

    assert_eq!(window.selected_cell, (1, 1));
    Ok(())
}

#[test]
fn fun_0140e930_reports_only_the_first_error_in_one_attempt() -> Result<(), DataSequenceError> {
    let mut window = window()?;

    window.report_step_time_error("first".to_owned());
    window.report_step_time_error("second".to_owned());

    assert_eq!(window.status.as_deref(), Some("first"));
    assert!(!window.query_close());
    window.report_step_time_error("third".to_owned());
    assert_eq!(window.status.as_deref(), Some("third"));
    Ok(())
}

#[test]
fn fun_0140e650_close_query_consumes_one_error_veto() -> Result<(), DataSequenceError> {
    let mut window = window()?;
    window.report_step_time_error("invalid step".to_owned());

    assert!(!window.query_close());
    assert!(window.query_close());
    Ok(())
}

#[test]
fn fun_0140f470_help_uses_context_and_suppresses_default_handling() -> Result<(), DataSequenceError>
{
    let mut window = window()?;
    window.set_help_context(41);
    let mut help = Help::default();

    let dispatch = window.show_help(&mut help);
    drop(window.update(Message::Help));

    assert_eq!(help.contexts, [41]);
    assert_eq!(
        dispatch,
        HelpDispatch {
            handled: true,
            call_default_handler: false,
        }
    );
    assert_eq!(window.take_help_request(), Some(41));
    assert_eq!(window.take_help_request(), None);
    Ok(())
}

#[test]
fn grid_rebuild_formats_addresses_and_words_in_both_visible_modes() -> Result<(), DataSequenceError>
{
    let mut window = window()?;

    assert_eq!(window.grid_rows()[0].address, "0000");
    assert_eq!(window.grid_rows()[3].data, "04");

    window.switch_mode(DataRepresentation::Binary);

    assert_eq!(window.grid_rows()[3].data, "00000100");
    assert_eq!(window.working_record().words, [1, 2, 3, 4]);
    Ok(())
}

#[test]
fn mode_change_discards_uncommitted_grid_text() -> Result<(), DataSequenceError> {
    let mut window = window()?;
    drop(window.update(Message::GridValueChanged(0, "FF".to_owned())));

    drop(window.update(Message::ModeSelected(DataRepresentation::Binary)));

    assert_eq!(window.grid_rows()[0].data, "00000001");
    assert_eq!(window.caller_record().mode, DataRepresentation::Hexadecimal);
    Ok(())
}

#[test]
fn failed_late_validation_keeps_only_the_early_caller_word_copy() -> Result<(), DataSequenceError> {
    let mut window = window()?;
    drop(window.update(Message::GridValueChanged(0, "AA".to_owned())));
    drop(window.update(Message::PatternLowChanged("3".to_owned())));
    drop(window.update(Message::PatternHighChanged("2".to_owned())));

    assert!(!window.validate_and_commit(EditorCommitResult::Accepted));

    assert_eq!(window.caller_record().words[0], 0xAA);
    assert_eq!(window.caller_record().pattern, record().pattern);
    assert_eq!(window.schedule_refresh_count(), 0);
    assert!(!window.query_close());
    assert!(window.query_close());
    Ok(())
}

#[test]
fn successful_ok_commits_all_settings_and_requests_one_schedule_refresh()
-> Result<(), DataSequenceError> {
    let mut window = window()?;
    drop(window.update(Message::GridValueChanged(1, "0A".to_owned())));
    drop(window.update(Message::RepeatChanged(true)));

    assert!(window.validate_and_commit(EditorCommitResult::Accepted));

    assert_eq!(window.caller_record().words[1], 0xA);
    assert!(window.caller_record().repeat);
    assert_eq!(window.schedule_refresh_count(), 1);
    Ok(())
}

#[test]
fn alternate_completion_sets_modal_result_without_copying_state() -> Result<(), DataSequenceError> {
    let mut window = window()?;
    let caller = window.caller_record().clone();
    drop(window.update(Message::GridValueChanged(0, "FF".to_owned())));

    drop(window.update(Message::AlternateOperationFinished(
        AlternateOperationResult::Completed,
    )));

    assert_eq!(window.modal_result(), Some(1));
    assert_eq!(window.caller_record(), &caller);
    Ok(())
}

#[test]
fn accepted_fill_clears_outside_values_and_cancel_can_raise_stop() -> Result<(), DataSequenceError>
{
    let mut window = window()?;
    window.begin_fill();
    let pattern = window.pending_fill().expect("valid fill request");
    window.finish_fill(Some(pattern));

    assert_eq!(window.working_record().words, [0, 0xFF, 0xFF, 0]);
    assert_eq!(window.caller_record().words, [1, 2, 3, 4]);

    drop(window.update(Message::SimulationStopChanged("0".to_owned())));
    window.begin_fill();
    window.finish_fill(None);

    assert_eq!(window.simulation_stop, "2");
    assert_eq!(window.working_record().words, [0, 0xFF, 0xFF, 0]);
    Ok(())
}

#[test]
fn successful_load_replaces_fixed_capacity_but_keeps_other_staging() -> Result<(), DataSequenceError>
{
    let mut window = window()?;
    let mode = window.working_record().mode;
    let pattern = window.working_record().pattern;
    let mut imported = prepare_import_buffer(4, 8);
    imported.words.copy_from_slice(&[0xA, 0xB, 0, 0]);

    window.finish_load(LoadOutcome {
        result: Ok(imported),
    });

    assert_eq!(window.working_record().words, [0xA, 0xB, 0, 0]);
    assert_eq!(window.working_record().mode, mode);
    assert_eq!(window.working_record().pattern, pattern);
    assert_eq!(window.caller_record().words, [1, 2, 3, 4]);
    assert_eq!(window.selected_cell, (1, 1));
    Ok(())
}

#[test]
fn canceled_or_failed_load_keeps_staging_and_grid() -> Result<(), DataSequenceError> {
    let mut window = window()?;
    let words = window.working_record().words.clone();
    let grid = window.grid_values.clone();

    drop(window.update(Message::LoadSelected(None)));
    window.finish_load(LoadOutcome {
        result: Err("bad file".to_owned()),
    });

    assert_eq!(window.working_record().words, words);
    assert_eq!(window.grid_values, grid);
    Ok(())
}

#[test]
fn update_routes_the_remaining_data_generator_messages() -> Result<(), DataSequenceError> {
    let mut editor = window()?;
    editor.selected_cell = (3, 0);

    drop(editor.update(Message::Shown));
    drop(editor.update(Message::GridValueChanged(99, "ignored".to_owned())));
    drop(editor.update(Message::SimulationStartChanged("1".to_owned())));
    drop(editor.update(Message::StepTimeChanged("0.25".to_owned())));
    drop(editor.update(Message::BeginFill));
    drop(editor.view());
    drop(editor.update(Message::FillFinished(None)));
    drop(editor.update(Message::Load));
    drop(editor.update(Message::LoadSelected(Some(PathBuf::from("missing.txt")))));
    drop(editor.update(Message::LoadCompleted(LoadOutcome {
        result: Err("load failed".to_owned()),
    })));
    drop(editor.update(Message::Accept(EditorCommitResult::Rejected)));
    drop(editor.update(Message::AlternateOperationFinished(
        AlternateOperationResult::NotCompleted,
    )));
    drop(editor.update(Message::StepTimeError("step failed".to_owned())));
    drop(editor.update(Message::CloseQuery));
    drop(editor.update(Message::Cancel));

    assert_eq!(editor.selected_cell, (1, 1));
    assert_eq!(editor.simulation_start, "1");
    assert_eq!(editor.step_time, "0.25");
    assert_eq!(editor.modal_result(), None);
    assert_eq!(editor.last_close_allowed(), Some(false));

    drop(editor.view());
    Ok(())
}
