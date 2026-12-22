use super::{
    DragSource, FormCloseAction, Message, ShowState, SpecialLineStyle, WarningPaneState, Window,
};
use iced::widget::text_editor;
use std::path::{Path, PathBuf};
use tiara_core::netlist_viewer::{
    CaretPosition, CloseRequest, CompileKind, CompilerContextPolicy, Diagnostic, ReplaceMode,
    SavePromptChoice, SearchOptions, SelectionMode, SpecialTextTarget, ThreadWindowPolicy,
    ViewerMode,
};

fn window(mode: ViewerMode) -> Window {
    Window::new(mode, PathBuf::from("default.net"), PathBuf::from("help"))
}

#[allow(clippy::needless_pass_by_value)]
fn update(window: &mut Window, message: Message) {
    let _task = window.update(&message);
}

#[test]
fn guarded_new_requests_save_but_continues_before_its_result() {
    let mut window = window(ViewerMode::Integrated);
    window.document.record_editor_text("old".to_owned());
    update(&mut window, Message::New);
    update(&mut window, Message::UnsavedChoice(SavePromptChoice::Yes));
    assert_eq!(window.host_save.as_ref().expect("save").text, "old");
    assert!(window.document.text.is_empty());
    assert!(window.document.modified);
    assert_eq!(window.netlist_generation, 1);
}

#[test]
fn open_cancel_is_no_op_and_loaded_text_stays_modified() {
    let mut window = window(ViewerMode::Standalone);
    update(
        &mut window,
        Message::EditorAction(text_editor::Action::SelectAll),
    );
    update(&mut window, Message::OpenSelected(None));
    window.document.record_editor_text("old".to_owned());
    update(&mut window, Message::Open);
    update(
        &mut window,
        Message::UnsavedChoice(SavePromptChoice::Cancel),
    );
    assert_eq!(window.document.text, "old");
    update(&mut window, Message::FileLoaded(Ok("new".to_owned())));
    assert_eq!(window.document.text, "new");
    assert!(window.document.modified);
}

#[test]
fn save_routes_preserve_recovered_modified_state_timing() {
    let mut integrated = window(ViewerMode::Integrated);
    integrated.document.record_editor_text("text".to_owned());
    update(&mut integrated, Message::Save);
    assert!(!integrated.document.modified);
    integrated.document.record_editor_text("changed".to_owned());
    update(&mut integrated, Message::SaveAs);
    assert!(integrated.document.modified);
    update(&mut integrated, Message::HostSaveFinished(true));
    assert!(!integrated.document.modified);

    let mut standalone = window(ViewerMode::Standalone);
    standalone.document.record_editor_text("text".to_owned());
    update(
        &mut standalone,
        Message::SavePathSelected(Some(PathBuf::from("out.net"))),
    );
    update(
        &mut standalone,
        Message::FileWritten(PathBuf::from("out.net"), Ok(())),
    );
    assert!(standalone.document.modified);
}

#[test]
fn print_dock_setup_and_exit_are_typed_host_requests() {
    let mut window = window(ViewerMode::Integrated);
    window.document.record_editor_text("a\nb".to_owned());
    update(&mut window, Message::Print);
    assert!(window.print_dialog.is_some());
    update(&mut window, Message::PrintDialogFinished(true));
    assert_eq!(
        window.print_request.as_ref().expect("print").lines,
        ["a", "b"]
    );
    update(&mut window, Message::PrinterSetup);
    assert!(window.printer_setup.is_some());
    update(&mut window, Message::ToggleDock);
    assert!(window.dock_request.expect("dock").docked);
    update(&mut window, Message::Exit);
    assert!(matches!(
        window.close_request,
        Some(CloseRequest::CloseIntegratedEditor { .. })
    ));
}

#[test]
fn editing_commands_preserve_grouped_undo_and_forwarded_paste() {
    let mut window = window(ViewerMode::Standalone);
    window.document.record_editor_text("abcdef".to_owned());
    update(
        &mut window,
        Message::SelectionChanged(1..4, SelectionMode::Column),
    );
    update(&mut window, Message::Cut);
    assert_eq!(window.document.text, "aef");
    update(&mut window, Message::Undo);
    assert_eq!(window.document.text, "abcdef");
    update(&mut window, Message::Delete);
    assert_eq!(window.document.text, "aef");
    window.set_command_context_is_viewer(false);
    update(&mut window, Message::Paste);
    assert_eq!(window.forwarded_command, Some(0x0302));
}

#[test]
fn find_and_search_again_reuse_options() {
    let mut window = window(ViewerMode::Standalone);
    window.document.record_editor_text("R1 R2 R1".to_owned());
    update(
        &mut window,
        Message::SelectionChanged(0..0, SelectionMode::Normal),
    );
    update(&mut window, Message::Find);
    update(
        &mut window,
        Message::SearchSubmitted(SearchOptions {
            query: "R1".to_owned(),
            ..SearchOptions::default()
        }),
    );
    assert_eq!(window.document.selection, 0..2);
    update(&mut window, Message::SearchAgain);
    assert_eq!(window.document.selection, 6..8);
}

#[test]
fn compile_and_erc_keep_thread_and_context_policies() {
    let mut window = window(ViewerMode::Standalone);
    update(&mut window, Message::Compile);
    let super::CompilerState::Waiting(compile) = &window.compiler else {
        panic!("compile request")
    };
    assert_eq!(compile.kind, CompileKind::Compile);
    assert_eq!(
        compile.thread_windows,
        ThreadWindowPolicy::DisableDuringCompile
    );
    update(&mut window, Message::ElectricalRulesCheck);
    let super::CompilerState::Waiting(erc) = &window.compiler else {
        panic!("erc request")
    };
    assert_eq!(
        erc.compiler_context,
        CompilerContextPolicy::InstallAndRestore
    );
}

#[test]
fn warnings_help_and_cursor_preserve_document() {
    let mut window = window(ViewerMode::Standalone);
    let before = window.document.clone();
    window.diagnostics.push(Diagnostic {
        message: "warning".to_owned(),
        source_line: None,
        source_identifier: None,
    });
    update(&mut window, Message::ToggleWarnings);
    assert_eq!(window.warnings, WarningPaneState::Hidden);
    assert_eq!(window.diagnostics.len(), 1);
    window.destroy();
    assert!(!window.setting_write.as_ref().expect("setting").visible);
    update(&mut window, Message::Help);
    assert_eq!(
        window.help_request.as_ref().expect("help").base_file,
        Path::new("help/TINA.CHM")
    );
    update(
        &mut window,
        Message::CaretMoved(CaretPosition { line: 4, column: 7 }),
    );
    assert_eq!(window.caret_panel, "Line:4 Col:7");
    assert_eq!(window.document, before);
}

#[test]
fn diagnostic_navigation_clear_and_special_reveal_are_safe() {
    let mut window = window(ViewerMode::Standalone);
    update(&mut window, Message::EditSelectedSource);
    assert!(window.navigation.is_none());
    update(
        &mut window,
        Message::CompilerFinished(vec![Diagnostic {
            message: "line".to_owned(),
            source_line: Some(12),
            source_identifier: None,
        }]),
    );
    update(&mut window, Message::DiagnosticSelected(Some(0)));
    update(&mut window, Message::EditSelectedSource);
    assert_eq!(window.navigation.as_ref().expect("navigation").line, 12);
    let target = SpecialTextTarget {
        document_identifier: "macro".to_owned(),
        needle: "R1".to_owned(),
    };
    update(
        &mut window,
        Message::RevealSpecialText("macro".to_owned(), "xx R1".to_owned(), target),
    );
    assert_eq!(window.text_reveal.as_ref().expect("reveal").caret, 3);
    update(&mut window, Message::ClearMessages);
    assert!(window.diagnostics.is_empty());
}

#[test]
fn idle_synchronizes_selection_and_clipboard_commands_until_close_query() {
    let mut window = window(ViewerMode::Standalone);
    window.document.record_editor_text("abc".to_owned());
    window.document.set_selection(0..2, SelectionMode::Normal);
    update(
        &mut window,
        Message::Idle {
            clipboard_text_available: true,
        },
    );
    let commands = window.command_availability();
    assert!(commands.cut() && commands.copy() && commands.delete());
    assert!(commands.paste() && commands.copy_button() && commands.paste_button());

    assert!(window.query_close(true));
    assert!(window.host_close_query.is_some());
    window.document.set_selection(0..0, SelectionMode::Normal);
    window.synchronize_idle_commands(false);
    assert_eq!(window.command_availability(), commands);
}

#[test]
fn show_close_activate_and_destroy_keep_lifecycle_outputs_typed() {
    let mut window = window(ViewerMode::Integrated);
    update(
        &mut window,
        Message::Show(ShowState {
            warnings_visible: false,
            separator_height: 7,
            warning_list_height: 56,
            host_docked: true,
        }),
    );
    assert_eq!(window.warnings, WarningPaneState::Hidden);
    assert_eq!(window.warning_drag.separator_half_height, 3);
    assert_eq!(window.warning_drag.minimum_list_height, 56);
    assert!(matches!(window.dock_state, super::DockState::Docked));
    assert!(window.activation_request.is_some());

    update(&mut window, Message::Close);
    assert_eq!(window.form_close_action, Some(FormCloseAction::Free));
    assert!(window.close_find_dialogs.is_some());
    window.activation_request = None;
    window.activate(false);
    assert!(window.activation_request.is_none());
    update(
        &mut window,
        Message::Activate {
            host_available: true,
        },
    );
    assert!(window.activation_request.is_some());
    window.destroy();
    assert!(!window.lifecycle.registered_with_host);
    assert!(!window.setting_write.expect("setting").visible);
}

#[test]
fn drag_resizes_only_from_separator_and_preserves_minimum_height() {
    let mut window = window(ViewerMode::Standalone);
    window.show(ShowState {
        warnings_visible: true,
        separator_height: 7,
        warning_list_height: 56,
        host_docked: false,
    });
    assert!(!window.drag_warning_separator(DragSource::Other, 200, 300));
    assert_eq!(window.warning_drag_layout().list_height, 56);
    assert!(window.drag_warning_separator(DragSource::WarningSeparator, 50, 300));
    assert_eq!(window.warning_drag_layout().list_height, 172);
    assert!(window.drag_warning_separator(DragSource::WarningSeparator, 290, 300));
    assert_eq!(window.warning_drag_layout().list_height, 56);

    update(
        &mut window,
        Message::DragOver {
            source: DragSource::WarningSeparator,
            pointer_y: 50,
            client_height: 300,
        },
    );
    update(
        &mut window,
        Message::CloseQuery {
            host_available: false,
        },
    );
}

#[test]
fn input_events_clear_or_refresh_the_diagnostic_line_marker() {
    let mut window = window(ViewerMode::Standalone);
    window.diagnostics.push(Diagnostic {
        message: "line".to_owned(),
        source_line: Some(12),
        source_identifier: None,
    });
    window.selected_diagnostic = Some(0);
    window.edit_selected_source();
    assert_eq!(
        window.caret,
        CaretPosition {
            line: 12,
            column: 1
        }
    );
    assert_eq!(
        window.special_line_style(12),
        Some(SpecialLineStyle {
            foreground: [255; 4],
            background: [128, 0, 0, 255],
        })
    );
    update(&mut window, Message::MouseDown);
    assert!(window.special_line_style(12).is_none());

    window.edit_selected_source();
    window.status = "old".to_owned();
    let generation = window.syntax_refresh_generation;
    update(&mut window, Message::KeyUp);
    assert_eq!(window.syntax_refresh_generation, generation + 1);
    assert!(window.status.is_empty());
    assert!(window.special_line_style(12).is_some());
    update(&mut window, Message::KeyDown);
    assert!(window.special_line_style(12).is_none());
}

#[test]
fn find_and_replace_dialog_callbacks_preserve_options_and_errors() {
    let mut window = window(ViewerMode::Standalone);
    window.document.record_editor_text("R1 r1 R10".to_owned());
    window.document.selection = 0..0;
    let find = SearchOptions {
        query: "r1".to_owned(),
        case_sensitive: false,
        whole_word: true,
        ..SearchOptions::default()
    };
    window.find_from_dialog(&find);
    assert_eq!(window.document.selection, 0..2);
    window.find_from_dialog(&find);
    assert_eq!(window.document.selection, 3..5);

    window.document.selection = 0..0;
    window.replace_from_dialog(&SearchOptions {
        replacement: "X".to_owned(),
        replace_mode: ReplaceMode::All,
        ..find.clone()
    });
    assert_eq!(window.document.text, "X X R10");
    window.find_from_dialog(&SearchOptions {
        query: "missing".to_owned(),
        ..SearchOptions::default()
    });
    assert_eq!(window.error.as_deref(), Some("Not found: missing"));
}

#[test]
fn diagnostic_double_click_requests_resolution_for_associated_sources() {
    let mut window = window(ViewerMode::Standalone);
    window.document.record_editor_text("source".to_owned());
    window.diagnostics.push(Diagnostic {
        message: "associated".to_owned(),
        source_line: None,
        source_identifier: Some("macro-a".to_owned()),
    });
    window.selected_diagnostic = Some(0);
    window.edit_selected_source();
    assert_eq!(
        window
            .diagnostic_resolution()
            .expect("resolution")
            .source_identifier,
        "macro-a"
    );
    update(&mut window, Message::DiagnosticResolved(Some(7)));
    assert_eq!(window.caret, CaretPosition { line: 7, column: 1 });
    assert!(window.special_line_style(7).is_some());
    assert!(
        window
            .navigation
            .as_ref()
            .expect("navigation")
            .scroll_into_view
    );
}

#[test]
fn view_builds_for_command_warning_and_guard_states() {
    let mut window = window(ViewerMode::Standalone);
    drop(window.view());

    window.document.record_editor_text("R1 1 0 1k".to_owned());
    window.document.set_selection(0..2, SelectionMode::Normal);
    window.synchronize_idle_commands(true);
    window.warnings = WarningPaneState::Hidden;
    update(&mut window, Message::New);
    drop(window.view());

    assert!(window.guarded_action.is_some());
}
