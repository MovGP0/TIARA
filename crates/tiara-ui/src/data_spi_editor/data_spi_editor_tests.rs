use super::*;

#[test]
fn numeric_modes_have_stable_display_labels() {
    assert_eq!(NumericMode::Binary.to_string(), "Bin");
    assert_eq!(NumericMode::Hexadecimal.to_string(), "Hex");
    assert_eq!(NumericMode::Decimal.to_string(), "Dec");
}

#[test]
fn grid_rebuild_formats_each_mode_without_changing_staging() {
    let target = DataSpiRecord {
        words: vec![1, 10],
        ..DataSpiRecord::default()
    };
    let mut window = Window::new(target, 8);
    assert_eq!(window.grid_inputs, ["00000001", "00001010"]);
    assert!(window.change_mode(NumericMode::Hexadecimal));
    assert_eq!(window.grid_inputs, ["01", "0A"]);
    assert!(window.change_mode(NumericMode::Decimal));
    assert_eq!(window.grid_inputs, ["1", "10"]);
    assert_eq!(window.staged_words, [1, 10]);
}

#[test]
fn mode_change_discards_unsynchronized_text() {
    let mut window = Window::default();
    window.grid_inputs[0] = "11111111".to_owned();
    window.change_mode(NumericMode::Hexadecimal);
    assert_eq!(window.grid_inputs[0], "00");
    assert_eq!(window.staged_words[0], 0);
}

#[test]
fn clear_preserves_count_settings_and_target() {
    let target = DataSpiRecord {
        words: vec![1, 2, 3],
        repeat_pattern: true,
        ..DataSpiRecord::default()
    };
    let mut window = Window::new(target, 8);
    window.clear_staged_words();
    assert_eq!(window.staged_words, [0, 0, 0]);
    assert!(window.repeat_pattern);
    assert_eq!(window.target.words, [1, 2, 3]);
}

#[test]
fn validation_rejects_reversed_and_large_ranges() {
    let mut window = Window::default();
    window.draft.pattern_low = "3".to_owned();
    window.draft.pattern_high = "2".to_owned();
    assert!(window.collect_settings().is_err());
    window.draft.pattern_low = "0".to_owned();
    window.draft.pattern_high = "8".to_owned();
    assert!(window.collect_settings().is_err());
}

#[test]
fn late_error_keeps_direct_word_copy_only() {
    let mut window = Window::default();
    let simulation = window.target.simulation.clone();
    window.grid_inputs[0] = "00000101".to_owned();
    window.draft.pattern_high = "FFFF".to_owned();
    assert!(!window.commit_direct(true, false));
    assert_eq!(window.target.words[0], 5);
    assert_eq!(window.target.simulation, simulation);
    assert!(!window.close_query());
    assert!(window.close_query());
}

#[test]
fn direct_commit_writes_all_valid_state() {
    let mut window = Window::default();
    window.grid_inputs[0] = "00000101".to_owned();
    window.repeat_pattern = true;
    assert!(window.commit_direct(true, false));
    assert_eq!(window.target.words[0], 5);
    assert!(window.target.repeat_pattern);
}

#[test]
fn accepted_fill_uses_shared_pattern_generator() {
    let mut window = Window::default();
    assert!(window.open_pattern_modal());
    let descriptor = PatternDescriptor {
        method: PatternMethod::FillOne,
        first: 1,
        last: 3,
        initial: 0xFF,
        step: 0,
        limit: 0,
    };
    window.finish_pattern_modal(Some(descriptor));
    assert_eq!(window.staged_words, [0, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0]);
}

#[test]
fn canceled_fill_keeps_words_and_extends_stop() {
    let mut window = Window::default();
    window.draft.pattern_high = "5".to_owned();
    window.draft.simulation_stop = "2".to_owned();
    window.lifecycle.pattern_modal_open = true;
    let words = window.staged_words.clone();
    window.finish_pattern_modal(None);
    assert_eq!(window.staged_words, words);
    assert_eq!(window.draft.simulation_stop, "5");
}

#[test]
fn import_replaces_the_full_staged_buffer() {
    let mut window = Window::default();
    window.replace_from_import(ImportDescriptor {
        bit_width: 8,
        values: vec![1, 2, 0, 0, 0, 0, 0, 0],
    });
    assert_eq!(window.staged_words, [1, 2, 0, 0, 0, 0, 0, 0]);
    assert_eq!(window.grid_inputs[0], "00000001");
}

#[test]
fn canceled_load_is_a_no_op() {
    let window = Window::default();
    drop(window.load_selected(None));
    assert_eq!(window.staged_words, vec![0; 8]);
}

#[test]
fn construction_stages_the_complete_caller_record() {
    let target = DataSpiRecord {
        words: vec![1, 2],
        mode: NumericMode::Hexadecimal,
        simulation: SimulationSettings {
            bit_count: 16,
            start_address: 0,
            stop_address: 1,
            step_time: 0.5,
            frame_time: 1.0,
        },
        pattern: PatternDescriptor {
            method: PatternMethod::CountUp,
            first: 0,
            last: 1,
            initial: 1,
            step: 1,
            limit: 0xFF,
        },
        repeat_pattern: true,
    };
    let window = Window::new(target.clone(), 16);
    assert_eq!(window.target, target);
    assert_eq!(window.staged_words, [1, 2]);
    assert_eq!(window.grid_inputs, ["0001", "0002"]);
    assert!(window.lifecycle.initialized);
}

#[test]
fn show_focuses_the_first_data_input() {
    let mut window = Window::default();
    drop(window.show());
    assert_eq!(window.focused_grid_input, Some(0));
}

#[test]
fn help_requests_the_shared_form_context() {
    let mut window = Window::default();
    drop(window.update(Message::Help));
    assert_eq!(
        window.take_help_request(),
        Some(HelpRequest {
            form_resource: FORM_RESOURCE,
        })
    );
}

#[test]
fn numeric_parser_errors_use_the_close_veto_path() {
    let mut window = Window::default();
    window.draft.step_time = "not-a-number".to_owned();
    assert!(!window.commit_direct(true, false));
    assert_eq!(window.status.as_deref(), Some("Step time: invalid value!"));
    assert!(!window.close_query());
    assert!(window.close_query());

    window.draft.step_time = "0".to_owned();
    window.draft.bit_count = "not-an-integer".to_owned();
    assert!(!window.commit_direct(true, false));
    assert_eq!(window.status.as_deref(), Some("Bit count: invalid value!"));
}

#[test]
fn update_routes_grid_mode_and_setting_messages() {
    let mut window = Window::default();

    drop(window.update(Message::GridValueChanged(99, "1".to_owned())));
    drop(window.update(Message::GridValueChanged(0, "00000101".to_owned())));
    drop(window.update(Message::ModeSelected(NumericMode::Hexadecimal)));
    assert_eq!(window.grid_inputs[0], "00");

    drop(window.update(Message::PatternLowChanged("1".to_owned())));
    drop(window.update(Message::PatternHighChanged("6".to_owned())));
    drop(window.update(Message::SimulationStartChanged("2".to_owned())));
    drop(window.update(Message::SimulationStopChanged("5".to_owned())));
    drop(window.update(Message::StepTimeChanged("0.5".to_owned())));
    drop(window.update(Message::FrameTimeChanged("1.5".to_owned())));
    drop(window.update(Message::BitCountChanged("16".to_owned())));
    drop(window.update(Message::RepeatChanged(true)));

    assert_eq!(window.draft.pattern_low, "1");
    assert_eq!(window.draft.pattern_high, "6");
    assert_eq!(window.draft.simulation_start, "2");
    assert_eq!(window.draft.simulation_stop, "5");
    assert_eq!(window.draft.step_time, "0.5");
    assert_eq!(window.draft.frame_time, "1.5");
    assert_eq!(window.draft.bit_count, "16");
    assert!(window.repeat_pattern);
}

#[test]
fn update_routes_clear_fill_and_pattern_results() {
    let mut window = Window::default();
    window.staged_words.fill(1);

    drop(window.update(Message::Clear));
    assert_eq!(window.staged_words, vec![0; 8]);

    drop(window.update(Message::Fill));
    assert!(window.lifecycle.pattern_modal_open);

    let descriptor = PatternDescriptor {
        method: PatternMethod::FillOne,
        first: 1,
        last: 2,
        initial: 9,
        step: 0,
        limit: 0,
    };
    drop(window.update(Message::PatternModalClosed(Some(descriptor))));
    assert!(!window.lifecycle.pattern_modal_open);
    assert_eq!(window.staged_words, [0, 9, 9, 0, 0, 0, 0, 0]);

    window.lifecycle.pattern_modal_open = true;
    drop(window.update(Message::PatternModalClosed(None)));
    assert!(!window.lifecycle.pattern_modal_open);
}

#[test]
fn update_routes_file_selection_and_results() {
    let mut window = Window::default();

    drop(window.update(Message::Load));
    drop(window.update(Message::LoadSelected(None)));
    drop(window.update(Message::LoadSelected(Some(PathBuf::from("values.txt")))));

    drop(window.update(Message::LoadCompleted(Ok(ImportDescriptor {
        bit_width: 8,
        values: vec![1, 2, 3, 4, 5, 6, 7, 8],
    }))));
    assert_eq!(window.staged_words, [1, 2, 3, 4, 5, 6, 7, 8]);

    drop(window.update(Message::LoadCompleted(Err("load failed".to_owned()))));
    assert_eq!(window.status.as_deref(), Some("load failed"));
    assert!(window.error_flag);
}

#[test]
fn update_routes_accept_help_and_close_messages() {
    let mut accepted = Window::default();
    accepted.grid_inputs[0] = "00000101".to_owned();
    drop(accepted.update(Message::Accept));
    assert!(accepted.lifecycle.accepted);
    assert_eq!(accepted.target.words[0], 5);

    let mut alternate = Window::default();
    drop(alternate.update(Message::AcceptAlternate(false)));
    assert!(!alternate.lifecycle.accepted);
    drop(alternate.update(Message::AcceptAlternate(true)));
    assert!(alternate.lifecycle.accepted);

    drop(alternate.update(Message::Help));
    assert_eq!(
        alternate.take_help_request(),
        Some(HelpRequest {
            form_resource: FORM_RESOURCE,
        })
    );

    alternate.record_error("invalid".to_owned());
    drop(alternate.update(Message::CloseRequested));
    assert_eq!(alternate.last_close_allowed, Some(false));
    drop(alternate.update(Message::CloseRequested));
    assert_eq!(alternate.last_close_allowed, Some(true));
}

#[test]
fn update_accept_reports_invalid_grid_values() {
    let mut window = Window::default();
    window.grid_inputs[0] = "not-binary".to_owned();

    drop(window.update(Message::Accept));

    assert_eq!(window.status.as_deref(), Some("Invalid SPI data value"));
    assert!(!window.lifecycle.accepted);
}

#[test]
fn view_builds_for_normal_and_error_states() {
    let mut window = Window::default();
    drop(window.view());

    window.record_error("invalid".to_owned());
    drop(window.view());
}
