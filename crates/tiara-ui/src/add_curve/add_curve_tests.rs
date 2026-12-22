use super::*;

#[derive(Debug)]
struct TestTerminalExecutor {
    result: Result<String, String>,
    source: String,
    timeout: Duration,
}

impl Default for TestTerminalExecutor {
    fn default() -> Self {
        Self {
            result: Ok(String::new()),
            source: String::new(),
            timeout: Duration::default(),
        }
    }
}

impl TerminalExecutor for TestTerminalExecutor {
    fn execute(&mut self, source: &str, timeout: Duration) -> Result<String, String> {
        self.source = source.to_owned();
        self.timeout = timeout;
        self.result.clone()
    }
}

fn curves() -> [CurveEntry; 4] {
    [
        CurveEntry::new(1, "V_OUT")
            .with_category(CurveCategory::Voltages)
            .with_target(10),
        CurveEntry::new(2, "I_R1")
            .with_category(CurveCategory::Currents)
            .with_target(10),
        CurveEntry::new(3, "THD")
            .with_category(CurveCategory::Measurement)
            .with_target(20),
        CurveEntry::new(4, "MY_CURVE")
            .with_category(CurveCategory::Custom)
            .with_target(20)
            .user_defined(),
    ]
}

#[test]
fn iced_curve_list_messages_route_through_the_window_dispatcher() {
    let mut window = Window::default();
    window.set_master_curves(curves());

    window.update(Message::SetCategory(CurveCategory::Voltages, true));
    window.update(Message::FilterChanged(String::new()));
    window.update(Message::ToggleAvailable(1));
    window.update(Message::AddSelected);
    window.update(Message::ToggleInsertion(1));
    window.update(Message::RemoveSelected);
    window.update(Message::ToggleAvailable(4));
    window.update(Message::DeleteSelected);

    assert!(window.curve(1).is_some());
    assert!(window.curve(4).is_none());
}

#[test]
fn iced_editor_mode_messages_route_through_the_window_dispatcher() {
    let mut window = Window::default();
    window.show();

    window.update(Message::ToggleAdvanced);
    window.update(Message::ToggleAdvancedEdit(true));
    window.update(Message::SelectProgram(ProgramKind::Python));
    window.update(Message::SelectBuiltIn("sin"));
    window.update(Message::InsertBuiltIn);
    window.update(Message::InsertSelectedSignal);
    window.update(Message::ConfirmSignalSourceCopy(false));
    window.update(Message::SetXyPlot(true));

    assert_eq!(window.advanced.program, ProgramKind::Python);
    assert!(window.advanced.advanced_edit.contains("sin"));
}

#[test]
fn iced_editor_text_messages_route_through_the_window_dispatcher() {
    let mut window = Window::default();

    window.update(Message::LineEditChanged("x".to_owned()));
    window.update(Message::LineEditYChanged("y".to_owned()));
    window.update(Message::AdvancedEditChanged("x + y".to_owned()));
    window.update(Message::TerminalChanged(">>> x".to_owned()));
    window.update(Message::FunctionNameChanged("Sum".to_owned()));

    assert_eq!(window.advanced.line_edit, "x");
    assert_eq!(window.advanced.line_edit_y, "y");
    assert_eq!(window.advanced.advanced_edit, "x + y");
    assert_eq!(window.terminal_text, ">>> x");
    assert_eq!(window.function_name, "Sum");
}

#[test]
fn iced_command_messages_route_through_the_window_dispatcher() {
    let mut window = Window::default();
    window.show();
    window.update(Message::FunctionNameChanged("F".to_owned()));
    window.update(Message::LineEditChanged("V_OUT".to_owned()));
    window.update(Message::AdvancedEditChanged("V_OUT".to_owned()));

    window.update(Message::CreateFunction);
    window.update(Message::Preview);
    window.update(Message::CopyAdvanced);
    window.update(Message::SelectAllAdvanced);
    window.update(Message::SaveAdvancedAs);
    window.update(Message::Accept);
    window.update(Message::Cancel);

    assert_eq!(window.advanced.selection_all, ToggleState::On);
    assert_eq!(window.clipboard_text.as_deref(), Some("V_OUT"));
}

#[test]
fn every_curve_category_and_editor_mode_builds_a_view() {
    for category in CurveCategory::ALL {
        assert!(!category.label().is_empty());
    }

    let mut window = Window::default();
    window.set_master_curves(curves());
    let _ = window.view();

    window.update(Message::ToggleAdvanced);
    let _ = window.view();
    window.update(Message::ToggleAdvancedEdit(true));
    window.pending_source_copy = Some(1);
    let _ = window.view();
}

#[test]
fn add_and_remove_move_selected_ids_and_rebuild_the_filtered_source() {
    let mut window = Window::default();
    window.set_master_curves(curves());
    window.selected_available.extend([1, 2]);

    window.add_selected_curves();
    assert_eq!(window.insertion_curve_ids, [1, 2]);
    assert!(!window.available_curve_ids.contains(&1));
    window.selected_insertion.insert(1);
    window.remove_selected_curves();
    assert_eq!(window.insertion_curve_ids, [2]);
    assert!(window.available_curve_ids.contains(&1));
}

#[test]
fn filters_form_a_union_and_apply_case_insensitive_text() {
    let mut window = Window::default();
    window.set_master_curves(curves());
    window.filters.set(CurveCategory::Currents, false);
    window.filters.set(CurveCategory::Custom, false);
    window.filters.set(CurveCategory::Measurement, true);
    window.filter_text = String::from("v_");

    window.rebuild_available_curves();

    assert_eq!(window.available_curve_ids, [1]);
}

#[test]
fn acceptance_groups_insertions_by_target_and_empty_input_is_noop() {
    let mut window = Window::default();
    window.show();
    window.accept_curves();
    assert!(window.visible);

    window.set_master_curves(curves());
    window.insertion_curve_ids.extend([1, 3, 4]);
    window.accept_curves();

    assert!(!window.visible);
    assert_eq!(window.submissions.len(), 2);
    assert_eq!(window.curves_for_target(10), [1]);
    assert_eq!(window.curves_for_target(20), [3, 4]);
    assert_eq!(window.persistence_generation, 1);
}

#[test]
fn cancel_clears_only_preview_state_and_close_clears_active_state() {
    let mut window = Window::default();
    window.set_master_curves(curves());
    window.set_preview_curves([4]);
    window.show();

    window.close_form();

    assert!(!window.visible);
    assert!(!window.active_state);
    assert!(window.preview_curve_ids.is_empty());
    assert!(!window.curve(4).expect("curve 4").preview_active);
    assert_eq!(window.diagram_refresh_generation, 1);
}

#[test]
fn delete_removes_only_selected_user_curves_and_always_refreshes() {
    let mut window = Window::default();
    window.set_master_curves(curves());
    let before = window.list_refresh_generation;
    window.selected_available.extend([1, 4]);

    window.delete_selected_user_curves();

    assert!(window.curve(1).is_some());
    assert!(window.curve(4).is_none());
    assert_eq!(window.list_refresh_generation, before + 1);
}

#[test]
fn active_collection_removal_uses_first_exact_name_and_missing_is_noop() {
    let mut curves = vec![
        CurveEntry::new(1, "Gain"),
        CurveEntry::new(2, "gain"),
        CurveEntry::new(3, "Gain"),
    ];

    assert!(remove_named_curve(&mut curves, "Gain"));
    assert_eq!(
        curves.iter().map(|curve| curve.id).collect::<Vec<_>>(),
        [2, 3]
    );
    assert!(!remove_named_curve(&mut curves, "GAIN"));
    assert_eq!(
        curves.iter().map(|curve| curve.id).collect::<Vec<_>>(),
        [2, 3]
    );
}

#[test]
fn available_hint_changes_only_for_exactly_one_selected_curve() {
    let mut window = Window::default();
    window.set_master_curves(curves());
    window.selected_available.insert(1);
    window.update_available_hint();
    assert_eq!(window.available_hint, "V_OUT");

    window.selected_available.insert(2);
    window.update_available_hint();
    assert_eq!(window.available_hint, "V_OUT");
}

#[test]
fn probe_requires_matching_source_and_commits_a_matching_available_curve() {
    let controller = ProbeController::create("sheet-a");
    let mut window = Window::default();
    window.set_master_curves(curves());
    window.show();

    assert_eq!(
        controller.commit_pointer_hit(&mut window, "sheet-b", Some("V_OUT")),
        ProbeCommitResult::SourceMismatch
    );
    assert_eq!(
        controller.commit_pointer_hit(&mut window, "sheet-a", Some("V_OUT")),
        ProbeCommitResult::Applied
    );
    assert_eq!(window.insertion_curve_ids, [1]);
    assert!(!window.visible);
}

#[test]
fn advanced_toggle_switches_caption_and_visibility_together() {
    let mut window = Window::default();
    assert_eq!(window.advanced_panel_layout(), ("More >>", false));
    window.toggle_advanced_panel();
    assert_eq!(window.advanced_panel_layout(), ("<< Less", true));
}

#[test]
fn advanced_edit_obeys_lifecycle_guards_and_line_mode_forces_interpreter() {
    let mut window = Window::default();
    window.set_advanced_edit(true);
    assert_eq!(window.advanced.mode, EditorMode::Line);

    window.show();
    window.set_advanced_edit(true);
    window.advanced.program = ProgramKind::Python;
    assert_eq!(window.advanced.mode, EditorMode::Advanced);

    window.set_advanced_edit(false);
    assert_eq!(window.advanced.mode, EditorMode::Line);
    assert_eq!(window.advanced.program, ProgramKind::Interpreter);
}

#[test]
fn program_selection_is_stored_before_optional_template_copy() {
    let mut window = Window::default();
    window.show();
    window.set_program_templates("interpreter code", "python code", false);
    window.advanced.advanced_edit = String::from("keep me");

    window.select_program(ProgramKind::Python, false);
    assert_eq!(window.advanced.program, ProgramKind::Python);
    assert_eq!(window.advanced.mode, EditorMode::Advanced);
    assert_eq!(window.advanced.advanced_edit, "keep me");
    assert!(!window.advanced.python_ready.is_on());

    window.select_program(ProgramKind::Interpreter, true);
    assert_eq!(window.advanced.advanced_edit, "interpreter code");
}

#[test]
fn built_in_tokens_are_inserted_at_the_active_caret() {
    let mut window = Window::default();
    window.show();
    window.advanced.line_edit = String::from("A");
    window.advanced.caret_offset = 1;
    window.advanced.built_in_index = 5;

    window.insert_selected_builtin();
    assert_eq!(window.advanced.line_edit, "Asin()");
    assert_eq!(window.advanced.caret_offset, 6);

    window.advanced.built_in_index = 0;
    window.insert_selected_builtin();
    assert_eq!(window.advanced.line_edit, "Asin()+");
}

#[test]
fn selected_signal_routes_expression_xy_and_confirmed_source_content() {
    let curves = [
        CurveEntry::new(1, "Direct")
            .with_editor_content(CurveEditorContent::Direct(String::from("V(N1)"))),
        CurveEntry::new(2, "XY").with_editor_content(CurveEditorContent::Xy {
            x: String::from("TIME"),
            y: String::from("V(OUT)"),
        }),
        CurveEntry::new(3, "Code").with_editor_content(CurveEditorContent::Advanced {
            source: String::from("begin\nend"),
            program: ProgramKind::Python,
            confirm_copy: true,
        }),
    ];
    let mut window = Window::default();
    window.show();
    window.set_master_curves(curves);

    window.selected_available.insert(1);
    window.insert_selected_signal();
    assert_eq!(window.advanced.line_edit, "V(N1)");

    window.selected_available.clear();
    window.selected_available.insert(2);
    window.insert_selected_signal();
    assert!(window.advanced.xy_plot.is_on());
    assert_eq!(window.advanced.line_edit, "V(N1)TIME");
    assert_eq!(window.advanced.line_edit_y, "V(OUT)");

    window.selected_available.clear();
    window.selected_available.insert(3);
    window.insert_selected_signal();
    assert_eq!(window.pending_source_copy, Some(3));
    window.confirm_signal_source_copy(false);
    assert!(window.advanced.advanced_edit.is_empty());

    window.insert_selected_signal();
    window.confirm_signal_source_copy(true);
    assert_eq!(window.advanced.advanced_edit, "begin\nend");
    assert_eq!(window.advanced.mode, EditorMode::Advanced);
    assert_eq!(window.advanced.program, ProgramKind::Python);
}

#[test]
fn signal_insertion_requires_exactly_one_available_selection() {
    let mut window = Window::default();
    window.set_master_curves(curves());
    window.selected_available.extend([1, 2]);

    window.insert_selected_signal();

    assert!(window.advanced.line_edit.is_empty());
    assert!(window.advanced.advanced_edit.is_empty());
}

#[test]
fn create_validates_name_and_definition_then_prepares_the_next_name() {
    let mut window = Window::default();
    window.show();
    window.function_name = String::from("1bad");
    window.advanced.line_edit = String::from("V(OUT)");
    assert!(!window.create_user_function());
    assert_eq!(window.last_error, Some("Wrong function name!"));

    window.function_name = String::from("MyCurve");
    assert!(window.create_user_function());
    let curve = window
        .master_curves
        .iter()
        .find(|curve| curve.name == "MyCurve")
        .expect("created curve");
    assert!(curve.user_defined);
    assert!(window.insertion_curve_ids.contains(&curve.id));
    assert_eq!(window.function_name, "MyFunction2");
    assert!(window.visible);
}

#[test]
fn advanced_click_updates_only_the_caret_status() {
    let mut window = Window::default();
    window.advanced.advanced_edit = String::from("unchanged");

    window.update_advanced_caret_status(3, 7);

    assert_eq!(window.advanced.status, "Line:3 Col:7");
    assert_eq!(window.advanced.advanced_edit, "unchanged");
}

#[test]
fn preview_clears_old_state_and_does_not_advance_the_function_counter() {
    let mut window = Window::default();
    window.show();
    window.set_master_curves(curves());
    window.function_name = String::from("MY_CURVE");
    window.advanced.line_edit = String::from("V(OUT)");
    window.set_preview_curves([1]);

    assert!(window.preview_current_function());

    assert_eq!(window.preview_curve_ids, BTreeSet::from([4]));
    assert!(!window.curve(1).expect("curve 1").preview_active);
    assert!(window.curve(4).expect("curve 4").preview_active);
    assert_eq!(window.function_name, "MY_CURVE");
    assert_eq!(window.function_counter, 1);
    assert_eq!(window.preview_generation, 1);
}

#[test]
fn preview_without_a_registry_match_updates_the_record_but_not_preview_list() {
    let mut window = Window::default();
    window.show();
    window.function_name = String::from("NewCurve");
    window.advanced.line_edit = String::from("V(OUT)");

    assert!(window.preview_current_function());

    assert!(window.preview_curve_ids.is_empty());
    assert!(
        window
            .master_curves
            .iter()
            .any(|curve| curve.name == "NewCurve")
    );
    assert_eq!(window.diagram_refresh_generation, 1);
}

#[test]
fn xy_mode_rejects_restricted_enable_and_restores_advanced_mode_on_clear() {
    let mut window = Window::default();
    window.show();
    window.set_advanced_edit(true);
    window.set_preview_curves([7]);
    window.set_restricted_analysis_state(true);

    assert!(!window.set_xy_plot(true));
    assert_eq!(window.last_error, Some(XY_RESTRICTION));
    assert_eq!(window.preview_curve_ids, BTreeSet::from([7]));
    assert_eq!(window.advanced.mode, EditorMode::Advanced);

    window.set_restricted_analysis_state(false);
    assert!(window.set_xy_plot(true));
    assert!(window.preview_curve_ids.is_empty());
    assert_eq!(window.advanced.mode, EditorMode::Line);
    assert!(window.set_xy_plot(false));
    assert_eq!(window.advanced.mode, EditorMode::Advanced);
}

#[test]
fn copy_select_all_and_save_as_preserve_the_recovered_boundaries() {
    let mut window = Window {
        clipboard_text: Some(String::from("existing")),
        ..Window::default()
    };
    assert_eq!(window.copy_advanced_document(), None);
    assert_eq!(window.clipboard_text.as_deref(), Some("existing"));
    assert!(window.advanced.selection_all.is_on());

    window.advanced.advanced_edit = String::from("complete document");
    assert_eq!(window.copy_advanced_document(), Some("complete document"));
    assert_eq!(window.clipboard_text.as_deref(), Some("complete document"));
    let before = window.advanced.advanced_edit.clone();
    window.save_advanced_as();
    assert_eq!(window.advanced.advanced_edit, before);
}

#[test]
fn filter_key_up_rebuilds_the_current_filtered_catalog() {
    let mut window = Window::default();
    window.set_master_curves(curves());
    let before = window.list_refresh_generation;

    window.filter_key_up();

    assert_eq!(window.list_refresh_generation, before + 1);
}

#[test]
fn terminal_key_down_protects_the_prompt_prefix() {
    assert!(!Window::terminal_key_down(5, TerminalKey::Left));
    assert!(!Window::terminal_key_down(5, TerminalKey::Backspace));
    assert!(Window::terminal_key_down(6, TerminalKey::Left));
    assert!(Window::terminal_key_down(2, TerminalKey::Character('x')));
}

#[test]
fn terminal_enter_executes_the_last_prompt_with_the_recovered_timeout() {
    let mut window = Window {
        terminal_text: String::from(">>> first\nresult\n>>> second"),
        ..Window::default()
    };
    let mut executor = TestTerminalExecutor {
        result: Ok(String::from("42")),
        ..TestTerminalExecutor::default()
    };

    assert!(window.terminal_key_up(TerminalKey::Enter, false, &mut executor));

    assert_eq!(executor.source, "second");
    assert_eq!(executor.timeout, Duration::from_secs(60));
    assert_eq!(
        window.terminal_text,
        ">>> first\nresult\n>>> second\n42\n>>> "
    );
    assert!(window.terminal_last_error.is_none());
}

#[test]
fn terminal_control_enter_is_a_noop_and_errors_are_reported() {
    let mut window = Window {
        terminal_text: String::from(">>> bad"),
        ..Window::default()
    };
    let mut executor = TestTerminalExecutor {
        result: Err(String::from("Python error message")),
        ..TestTerminalExecutor::default()
    };

    assert!(!window.terminal_key_up(TerminalKey::Enter, true, &mut executor));
    assert!(executor.source.is_empty());
    assert!(window.terminal_key_up(TerminalKey::Enter, false, &mut executor));
    assert_eq!(
        window.terminal_last_error.as_deref(),
        Some("Python error message")
    );
    assert!(window.terminal_text.ends_with("Python error message\n>>> "));
}

#[test]
fn timer_tick_disables_the_one_shot_timer_and_refreshes_current_state() {
    let mut window = Window {
        function_name: String::from("Curve"),
        timer_enabled: ToggleState::On,
        ..Window::default()
    };

    window.timer_tick();

    assert!(!window.timer_enabled.is_on());
    assert_eq!(window.preview_generation, 1);
}

#[test]
fn advanced_editor_events_share_status_and_only_right_click_opens_popup() {
    let mut window = Window::default();
    window.advanced_editor_key_up(2, 3);
    assert_eq!(window.advanced.status, "Line:2 Col:3");

    window.advanced_editor_mouse_down(
        mouse::Button::Left,
        Point::new(4.0, 6.0),
        Point::new(100.0, 200.0),
        4,
        5,
    );
    assert!(window.advanced_popup_position.is_none());

    window.advanced_editor_mouse_down(
        mouse::Button::Right,
        Point::new(4.0, 6.0),
        Point::new(100.0, 200.0),
        6,
        7,
    );
    assert_eq!(
        window.advanced_popup_position,
        Some(Point::new(104.0, 206.0))
    );
    window.advanced_editor_mouse_up(8, 9);
    assert_eq!(window.advanced.status, "Line:8 Col:9");
}

#[test]
fn resize_caps_the_window_to_the_remaining_monitor_work_area() {
    let mut window = Window::default();

    let size = window.resize_to_work_area(
        Size::new(900.0, 700.0),
        Point::new(300.0, 100.0),
        Point::new(0.0, 0.0),
        Size::new(1_000.0, 600.0),
    );

    assert_eq!(size, Size::new(700.0, 470.0));
}

#[test]
fn line_editor_focus_and_key_filters_preserve_single_line_input() {
    let mut window = Window::default();
    window.enter_secondary_line_editor();
    assert_eq!(window.active_line_editor, ActiveLineEditor::Secondary);
    assert!(window.secondary_label_emphasized.is_on());
    assert!(!window.primary_label_emphasized.is_on());

    window.enter_primary_line_editor();
    assert_eq!(window.active_line_editor, ActiveLineEditor::Primary);
    assert!(window.primary_label_emphasized.is_on());
    assert!(!Window::primary_line_key_press(TerminalKey::Enter));
    assert!(!Window::secondary_line_key_press(TerminalKey::Enter));
    assert!(Window::primary_line_key_press(TerminalKey::Character('x')));
}

#[test]
fn activation_synchronizes_the_more_or_less_caption() {
    let mut window = Window::default();
    window.activate();
    assert_eq!(window.advanced_toggle_caption, "More >>");

    window.toggle_advanced_panel();
    window.activate();
    assert_eq!(window.advanced_toggle_caption, "<< Less");
}

#[test]
fn form_create_allocates_clean_dialog_state_and_initial_labels() {
    let mut window = Window {
        master_curves: Vec::from(curves()),
        terminal_text: String::from("old"),
        ..Window::default()
    };

    window.create();

    assert!(window.created.is_on());
    assert!(window.master_curves.is_empty());
    assert_eq!(window.function_name, "MyFunction1");
    assert_eq!(window.advanced.status, "Line:1 Col:1");
    assert_eq!(window.active_line_editor, ActiveLineEditor::Primary);
}

#[test]
fn form_show_rebuilds_transient_controls_and_marks_initialization_complete() {
    let mut window = Window::default();
    window.set_master_curves(curves());
    window.insertion_curve_ids.extend([1, 2]);

    window.show();

    assert!(window.visible);
    assert!(window.active_state);
    assert!(window.timer_enabled.is_on());
    assert!(window.advanced.form_ready.is_on());
    assert!(window.insertion_curve_ids.is_empty());
    assert_eq!(window.terminal_text, ">>> ");
    assert_eq!(window.advanced.built_in_index, 0);
    assert_eq!(window.available_curve_ids.len(), 3);
}

#[test]
fn form_hide_releases_session_state_but_keeps_owned_catalogs() {
    let mut window = Window::default();
    window.set_master_curves(curves());
    window.show();
    window.advanced.python_ready = ToggleState::On;

    window.hide();

    assert!(!window.visible);
    assert!(!window.active_state);
    assert!(!window.timer_enabled.is_on());
    assert!(!window.advanced.form_ready.is_on());
    assert!(!window.advanced.python_ready.is_on());
    assert_eq!(window.master_curves.len(), 4);
}

#[test]
fn form_destroy_releases_all_dialog_owned_state() {
    let mut window = Window::default();
    window.set_master_curves(curves());
    window.set_program_templates("ipr", "py", true);
    window.show();

    window.destroy();

    assert!(!window.created.is_on());
    assert!(window.master_curves.is_empty());
    assert!(window.available_curve_ids.is_empty());
    assert!(window.advanced.interpreter_template.is_empty());
    assert!(window.advanced.python_template.is_empty());
    assert!(window.terminal_text.is_empty());
}
