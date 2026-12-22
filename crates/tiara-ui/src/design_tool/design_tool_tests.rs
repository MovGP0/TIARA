use std::path::{Path, PathBuf};

use super::adapters::{
    ClipboardContent, DesignToolClipboard, DesignToolDocument, DesignToolGeometry, DesignToolHost,
    DesignToolLifecycleHost, DesignToolParser, DesignToolShowState, DesignToolStartup,
    DesignToolStorage, ExecutionRequest, Interface, Notice, ParameterRecord, PlacementText,
    PopupAnchor, SelectionMode, SessionSnapshot, SymbolTableRequest,
};
use super::{
    BackgroundMode, BorderMode, CellAlignment, CellTone, CloseAction, CloseConfirmationDialog,
    CloseConfirmationMessage, CloseConfirmationResult, DeleteRowOutcome, DesignToolOptionValues,
    EditorColor, FocusTarget, Message, MouseButton, OptionsDialog, OptionsMessage, PendingAction,
    SortDirection, Window,
};
use crate::numerical_format::InterpreterNumericalSettings;
use iced::widget::text_editor;

#[derive(Debug, Default)]
struct HostSpy {
    confirmations: Vec<bool>,
    notices: Vec<Notice>,
    popup: Option<PopupAnchor>,
    restored: usize,
    placements: Vec<PlacementText>,
    symbol_tables: Vec<SymbolTableRequest>,
    executions: Vec<ExecutionRequest>,
    saves: Vec<SessionSnapshot>,
    forwarded_pastes: usize,
}

impl DesignToolHost for HostSpy {
    fn confirm(&mut self, notice: Notice) -> Result<bool, String> {
        self.notices.push(notice);
        Ok(if self.confirmations.is_empty() {
            false
        } else {
            self.confirmations.remove(0)
        })
    }

    fn notify(&mut self, notice: Notice) -> Result<(), String> {
        self.notices.push(notice);
        Ok(())
    }

    fn open_background_popup(&mut self, anchor: PopupAnchor) -> Result<(), String> {
        self.popup = Some(anchor);
        Ok(())
    }

    fn restore_circuit(&mut self) -> Result<(), String> {
        self.restored = self.restored.saturating_add(1);
        Ok(())
    }

    fn place_in_schematic(&mut self, text: PlacementText) -> Result<(), String> {
        self.placements.push(text);
        Ok(())
    }

    fn show_symbol_table(&mut self, request: SymbolTableRequest) -> Result<(), String> {
        self.symbol_tables.push(request);
        Ok(())
    }

    fn execute(&mut self, request: ExecutionRequest) -> Result<(), String> {
        self.executions.push(request);
        Ok(())
    }

    fn save_session(&mut self, snapshot: SessionSnapshot) -> Result<(), String> {
        self.saves.push(snapshot);
        Ok(())
    }

    fn forward_paste(&mut self) -> Result<(), String> {
        self.forwarded_pastes = self.forwarded_pastes.saturating_add(1);
        Ok(())
    }
}

#[derive(Debug)]
struct LifecycleSpy {
    startup: Option<DesignToolStartup>,
    show: DesignToolShowState,
    active_changes: Vec<bool>,
    releases: usize,
    stops: usize,
    deactivations: usize,
    schematic_refreshes: usize,
    clipboard_available: bool,
    commands: Vec<String>,
    terminal_popup: Option<PopupAnchor>,
}

impl Default for LifecycleSpy {
    fn default() -> Self {
        Self {
            startup: Some(DesignToolStartup {
                title: "Loaded design".to_owned(),
                source: "line one\nline two".to_owned(),
                parameters: vec![valid_parameter()],
                interface: Interface::Interpreter,
                numerical: InterpreterNumericalSettings::default(),
                terminal_text: ">>>  1 + 1".to_owned(),
                geometry: DesignToolGeometry {
                    client_width: 530,
                    client_height: 400,
                    parameter_grid_height: 200,
                    simple_panel_height: 180,
                    advanced_panel_height: 300,
                },
                interpreter_active: true,
            }),
            show: DesignToolShowState {
                title: "Localized Design Tool".to_owned(),
                more_caption: "More...".to_owned(),
                python_available: true,
            },
            active_changes: Vec::new(),
            releases: 0,
            stops: 0,
            deactivations: 0,
            schematic_refreshes: 0,
            clipboard_available: true,
            commands: Vec::new(),
            terminal_popup: None,
        }
    }
}

impl DesignToolLifecycleHost for LifecycleSpy {
    fn load_startup(&mut self) -> Result<DesignToolStartup, String> {
        self.startup
            .take()
            .ok_or_else(|| "startup reused".to_owned())
    }

    fn prepare_show(&mut self, _: Interface) -> Result<DesignToolShowState, String> {
        Ok(self.show.clone())
    }

    fn set_active(&mut self, active: bool) -> Result<(), String> {
        self.active_changes.push(active);
        Ok(())
    }

    fn release_resources(&mut self) {
        self.releases += 1;
    }

    fn stop_interpreter(&mut self) {
        self.stops += 1;
    }

    fn deactivate_design_objects(&mut self) {
        self.deactivations += 1;
    }

    fn refresh_schematic(&mut self) {
        self.schematic_refreshes += 1;
    }

    fn clipboard_text_available(&mut self) -> bool {
        self.clipboard_available
    }

    fn evaluate_terminal(&mut self, command: &str) -> Result<String, String> {
        self.commands.push(command.to_owned());
        Ok("2".to_owned())
    }

    fn open_terminal_popup(&mut self, anchor: PopupAnchor) -> Result<(), String> {
        self.terminal_popup = Some(anchor);
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct ParserSpy {
    document: DesignToolDocument,
    serialized: String,
    reject_parameter: bool,
}

impl Default for ParserSpy {
    fn default() -> Self {
        Self {
            document: DesignToolDocument {
                title: "Loaded".to_owned(),
                source: "loaded source".to_owned(),
                parameters: vec![valid_parameter()],
                interface: Interface::Python,
                numerical: InterpreterNumericalSettings::default(),
            },
            serialized: "serialized".to_owned(),
            reject_parameter: false,
        }
    }
}

impl DesignToolParser for ParserSpy {
    fn parse(&self, _: &str) -> Result<DesignToolDocument, String> {
        Ok(self.document.clone())
    }

    fn serialize(&self, _: &DesignToolDocument) -> Result<String, String> {
        Ok(self.serialized.clone())
    }

    fn validate_parameter(&self, _: &ParameterRecord) -> Result<(), String> {
        if self.reject_parameter {
            Err("invalid expression".to_owned())
        } else {
            Ok(())
        }
    }

    fn format_placement(
        &self,
        title: &str,
        parameters: &[ParameterRecord],
    ) -> Result<PlacementText, String> {
        let mut lines = vec![title.to_owned(), String::new()];
        for parameter in parameters {
            if !parameter.comment.is_empty() {
                lines.push(parameter.comment.clone());
            }
            if !parameter.name.is_empty() || !parameter.value.is_empty() {
                lines.push(format!("{} := {}", parameter.name, parameter.value));
            }
        }
        Ok(PlacementText { lines })
    }
}

#[derive(Debug, Default)]
struct StorageSpy {
    read: String,
    writes: Vec<(PathBuf, String)>,
}

impl DesignToolStorage for StorageSpy {
    fn read_text(&self, _: &Path) -> Result<String, String> {
        Ok(self.read.clone())
    }

    fn write_text(&mut self, path: &Path, text: &str) -> Result<(), String> {
        self.writes.push((path.to_owned(), text.to_owned()));
        Ok(())
    }
}

#[derive(Debug, Default)]
struct ClipboardSpy {
    value: Option<ClipboardContent>,
    writes: Vec<ClipboardContent>,
}

impl DesignToolClipboard for ClipboardSpy {
    fn write(&mut self, content: ClipboardContent) -> Result<(), String> {
        self.writes.push(content);
        Ok(())
    }

    fn read(&mut self) -> Result<Option<ClipboardContent>, String> {
        Ok(self.value.clone())
    }
}

fn valid_parameter() -> ParameterRecord {
    ParameterRecord {
        name: "Gain".to_owned(),
        value: "2".to_owned(),
        minimum: Some("1".to_owned()),
        maximum: Some("3".to_owned()),
        comment: "amplifier gain".to_owned(),
    }
}

#[test]
fn confirmation_handlers_stage_distinct_results_and_checkbox_snapshot() {
    let cases = [
        (CloseConfirmationMessage::Yes, CloseConfirmationResult::Yes),
        (CloseConfirmationMessage::No, CloseConfirmationResult::No),
        (
            CloseConfirmationMessage::Cancel,
            CloseConfirmationResult::Cancel,
        ),
    ];

    for (message, expected) in cases {
        let mut dialog = CloseConfirmationDialog::default();
        dialog.update(CloseConfirmationMessage::RestoreColorsChanged(false));
        dialog.update(message);

        assert_eq!(dialog.result(), expected);
        assert!(!dialog.staged_restore_colors());
        assert!(dialog.close_requested());
    }
}

#[test]
fn options_initialization_updates_staging_and_controls() {
    let values = DesignToolOptionValues {
        ignore_min_max: true,
        keep_cursor_position: true,
        interface_index: 1,
    };
    let mut dialog = OptionsDialog::default();

    dialog.initialize_staging(values);

    assert_eq!(dialog.controls(), values);
    assert_eq!(dialog.extract_staged(), values);
}

#[test]
fn options_cancel_discards_live_controls_but_ok_captures_them() {
    let initial = DesignToolOptionValues {
        ignore_min_max: false,
        keep_cursor_position: true,
        interface_index: 0,
    };
    let mut cancel = OptionsDialog::default();
    cancel.initialize_staging(initial);
    cancel.update(OptionsMessage::IgnoreMinMaxChanged(true));
    cancel.update(OptionsMessage::InterfaceChanged(1));
    cancel.update(OptionsMessage::Cancel);
    assert_eq!(cancel.extract_staged(), initial);

    let mut accepted = cancel;
    accepted.update(OptionsMessage::Accept);
    assert_eq!(
        accepted.extract_staged(),
        DesignToolOptionValues {
            ignore_min_max: true,
            keep_cursor_position: true,
            interface_index: 1,
        }
    );
}

#[test]
fn parameter_rows_panel_and_appearance_preserve_recovered_state_rules() {
    let mut window = Window::default();
    window.set_default_parameter_value("1");
    window.add_parameter_row();
    window.add_parameter_row();
    let records = window.parameter_records();
    assert_eq!(records.len(), 3);
    assert_eq!(records[1].name, "NewParam1");
    assert_eq!(records[2].name, "NewParam2");
    assert_eq!(records[2].value, "1");
    assert_eq!(records[2].minimum, None);
    assert_eq!(records[2].maximum, None);

    window.set_parameters_hidden(true);
    assert!((window.parameter_panel_height() - 3.0).abs() < f32::EPSILON);
    window.set_parameters_hidden(false);
    assert!((window.parameter_panel_height() - 220.0).abs() < f32::EPSILON);

    window.select_opaque_background(None);
    window.select_dotted_border();
    assert_eq!(
        window.appearance(),
        (
            BackgroundMode::Opaque,
            EditorColor::default(),
            BorderMode::Dotted
        )
    );
    window.select_transparent_background();
    window.select_no_border();
    assert_eq!(window.appearance().0, BackgroundMode::Transparent);
    assert_eq!(window.appearance().2, BorderMode::None);
}

#[test]
fn update_routes_every_design_tool_message() {
    let mut window = Window::default();

    window.update(Message::TitleChanged("Updated".to_owned()));
    window.update(Message::ProgramEdited(text_editor::Action::SelectAll));
    window.update(Message::AddRow);
    window.update(Message::DeleteRow);
    window.update(Message::ToggleAdvanced);
    window.update(Message::ParametersHidden(true));
    window.update(Message::OpenBackground);
    window.update(Message::Run);
    window.update(Message::NewSession);
    window.update(Message::Restore);
    window.update(Message::SaveAndClose);
    window.update(Message::Place);
    window.update(Message::Cancel);
    window.update(Message::ShowSymbolTable);
    window.update(Message::CommandSelected);

    assert_eq!(window.title, "Updated");
    assert_eq!(window.parameters.records().len(), 2);
    assert!(window.layout.parameters_hidden);
    assert!(!window.layout.advanced_expanded);
    assert_eq!(window.pending_action, Some(PendingAction::ShowSymbolTable));
}

#[test]
fn delete_run_restore_place_and_symbol_table_use_typed_host_effects() {
    let mut window = Window::default();
    let parser = ParserSpy::default();
    let mut host = HostSpy::default();
    assert_eq!(
        window.delete_parameter_row(&mut host),
        Ok(DeleteRowOutcome::FirstRowProtected)
    );
    assert_eq!(host.notices, vec![Notice::FirstRowCannotDelete]);

    window.set_parameter_records(vec![valid_parameter(), valid_parameter()]);
    host.confirmations.push(true);
    assert_eq!(
        window.delete_parameter_row(&mut host),
        Ok(DeleteRowOutcome::Deleted)
    );
    window.set_parameter_records(vec![valid_parameter()]);
    window.set_program_text((0..101).map(|_| "line").collect::<Vec<_>>().join("\n"));
    window.license.licensed = false;
    assert!(window.run(&parser, &mut host).is_ok());
    assert_eq!(host.executions.len(), 1);
    assert_eq!(
        host.notices.last(),
        Some(&Notice::LicenseLineLimit { maximum: 100 })
    );

    assert!(window.restore_circuit(&mut host).is_ok());
    assert_eq!(host.restored, 1);
    assert_eq!(host.notices.last(), Some(&Notice::CircuitRestored));
    assert!(window.place_in_schematic(&parser, &mut host).is_ok());
    assert_eq!(
        host.placements[0].lines,
        vec![
            "Noname".to_owned(),
            String::new(),
            "amplifier gain".to_owned(),
            "Gain := 2".to_owned()
        ]
    );
    assert!(window.show_symbol_table(&mut host).is_ok());
    assert_eq!(host.symbol_tables[0].interface, Interface::Interpreter);
}

#[test]
fn editor_terminal_search_and_forwarded_paste_are_headless() {
    let mut window = Window::default();
    let mut clipboard = ClipboardSpy::default();
    let mut host = HostSpy::default();
    window.set_program_text("alpha beta alpha");
    window.set_program_selection(0..5);
    assert!(window.copy(&mut clipboard).is_ok());
    assert_eq!(
        clipboard.writes,
        vec![ClipboardContent {
            text: "alpha".to_owned(),
            selection_mode: SelectionMode::NORMAL,
        }]
    );
    assert!(window.cut(&mut clipboard).is_ok());
    assert_eq!(window.program_text(), " beta alpha");
    clipboard.value = Some(ClipboardContent {
        text: "gamma".to_owned(),
        selection_mode: SelectionMode::NORMAL,
    });
    window.set_program_selection(0..0);
    assert!(
        window
            .paste(FocusTarget::ProgramEditor, &mut clipboard, &mut host)
            .is_ok()
    );
    assert_eq!(window.program_text(), "gamma beta alpha");
    assert!(
        window
            .paste(FocusTarget::OtherControl, &mut clipboard, &mut host)
            .is_ok()
    );
    assert_eq!(host.forwarded_pastes, 1);
    assert_eq!(window.find(Some("beta".to_owned())), Some(6..10));
    assert_eq!(
        window.replace(Some(("alpha".to_owned(), "delta".to_owned()))),
        Some(16..16)
    );
    assert_eq!(window.program_text(), "gamma beta delta");

    window.set_terminal_text("result");
    assert!(window.copy_terminal(&mut clipboard).is_ok());
    assert_eq!(
        clipboard.writes.last().map(|content| content.text.as_str()),
        Some("result")
    );
    window.clear_terminal();
    assert_eq!(window.terminal().text(), ">>>  ");
}

#[test]
fn file_and_close_paths_commit_only_after_successful_adapters() {
    let parser = ParserSpy::default();
    let mut storage = StorageSpy {
        read: "encoded".to_owned(),
        ..StorageSpy::default()
    };
    let path = Path::new("program.ipr");
    let mut window = Window::default();
    assert_eq!(
        window.open_file(Some(path), true, &storage, &parser),
        Ok(true)
    );
    assert_eq!(window.program_text(), "loaded source");
    assert_eq!(window.interface(), Interface::Python);
    assert_eq!(window.save_as(Some(path), &mut storage, &parser), Ok(true));
    assert_eq!(
        storage.writes,
        vec![(path.to_owned(), "serialized".to_owned())]
    );

    let mut host = HostSpy::default();
    assert_eq!(
        window.close_query(CloseConfirmationResult::Cancel, false, &parser, &mut host),
        Ok(false)
    );
    assert!(host.saves.is_empty());
    assert_eq!(
        window.close_query(CloseConfirmationResult::Yes, true, &parser, &mut host),
        Ok(true)
    );
    assert_eq!(host.saves.len(), 1);
    assert!(host.saves[0].restore_component_colors);
    assert!(window.close_requested());
}

#[test]
fn popup_interface_font_and_numerical_editor_are_composed() {
    let mut window = Window::default();
    let mut host = HostSpy::default();
    assert!(
        window
            .open_background_popup(&mut host, PopupAnchor { x: 10.0, y: 20.0 }, 30.0)
            .is_ok()
    );
    assert_eq!(host.popup, Some(PopupAnchor { x: 10.0, y: 52.0 }));
    window.apply_options(DesignToolOptionValues {
        ignore_min_max: true,
        keep_cursor_position: true,
        interface_index: 1,
    });
    assert_eq!(window.interface(), Interface::Python);
    window.open_numerical_format();
    window.apply_numerical_format();
    window.select_solid_border();
    assert_eq!(window.appearance().2, BorderMode::Solid);
}

#[test]
fn distinct_dialog_create_events_apply_only_recovered_defaults() {
    let confirmation = super::confirmation_dialog::CloseConfirmationDialog::default();
    assert_eq!(
        confirmation.result(),
        super::confirmation_dialog::CloseConfirmationResult::Cancel
    );
    assert!(!confirmation.close_requested());

    let options = super::options_dialog::OptionsDialog::default();
    assert_eq!(options.help_context(), super::options_dialog::HELP_CONTEXT);

    crate::numerical_format::Window::form_create();
    let mut numerical = crate::numerical_format::Window::default();
    numerical.float_edit_error("float error");
    numerical.integer_edit_error("integer error");
    assert_eq!(numerical.first_error(), Some("float error"));
}

#[test]
fn create_show_timer_resize_close_and_destroy_use_one_lifecycle_adapter() {
    let mut window = Window::default();
    let mut host = LifecycleSpy::default();
    assert!(window.form_create(&mut host).is_ok());
    assert_eq!(host.active_changes, vec![true]);
    assert_eq!(window.program_text(), "line one\nline two");
    assert_eq!(window.parameter_column_widths(), &[100; 5]);
    assert!(window.timer_enabled());

    assert!(window.form_show(&mut host).is_ok());
    assert!(window.is_shown());
    assert_eq!(window.window_caption(), "Localized Design Tool");
    assert_eq!(window.more_caption(), "More...");
    assert!(window.python_available());

    window.timer_elapsed(&mut host);
    window.timer_elapsed(&mut host);
    assert!(!window.timer_enabled());
    assert_eq!(host.stops, 2);

    assert_eq!(window.form_close(&mut host), CloseAction::Free);
    assert_eq!(window.close_action(), Some(CloseAction::Free));
    assert_eq!(host.deactivations, 1);
    assert_eq!(host.schematic_refreshes, 1);

    assert!(window.form_destroy(&mut host).is_ok());
    assert!(window.form_destroy(&mut host).is_ok());
    assert_eq!(host.releases, 1);
    assert_eq!(host.active_changes, vec![true, false]);
}

#[test]
fn idle_grid_drawing_and_fixed_header_sort_preserve_recovered_states() {
    let mut window = Window::default();
    let mut host = LifecycleSpy::default();
    assert!(window.form_create(&mut host).is_ok());
    window.application_idle(&mut host);
    assert!(window.idle_actions().undo());
    assert!(window.idle_actions().cut());
    assert!(window.idle_actions().copy());
    assert!(window.idle_actions().paste());

    let header = window.parameter_cell_presentation(0, 0);
    assert_eq!(header.alignment, CellAlignment::Center);
    assert_eq!(header.tone, CellTone::Header);
    assert_eq!(header.sort_direction, SortDirection::None);
    let data = window.parameter_cell_presentation(0, 1);
    assert_eq!(data.alignment, CellAlignment::Left);
    assert_eq!(data.tone, CellTone::Data);

    window.set_parameter_records(vec![
        ParameterRecord {
            name: "Zulu".to_owned(),
            ..valid_parameter()
        },
        ParameterRecord {
            name: "Alpha".to_owned(),
            ..valid_parameter()
        },
    ]);
    assert_eq!(
        window.fixed_parameter_cell_clicked(1, 0),
        SortDirection::None
    );
    assert_eq!(
        window.fixed_parameter_cell_clicked(0, 0),
        SortDirection::Ascending
    );
    assert_eq!(window.parameter_records()[0].name, "Alpha");
    assert_eq!(
        window.fixed_parameter_cell_clicked(0, 0),
        SortDirection::Descending
    );
    assert_eq!(window.parameter_records()[0].name, "Zulu");
    assert_eq!(
        window.fixed_parameter_cell_clicked(0, 0),
        SortDirection::None
    );
}

#[test]
fn program_and_terminal_input_events_refresh_or_route_exact_actions() {
    let mut window = Window::default();
    let mut lifecycle = LifecycleSpy::default();
    assert!(window.form_create(&mut lifecycle).is_ok());
    window.set_program_selection(9..9);
    window.program_mouse_down();
    assert_eq!(window.caret_status().line, 2);
    assert_eq!(window.caret_status().column, 1);

    let mut host = HostSpy::default();
    assert!(window.program_key_up(65, false, &mut host).is_ok());
    assert!(host.executions.is_empty());
    assert!(Window::terminal_key_down(5, 0x25));
    assert!(Window::terminal_key_down(1, 8));
    assert!(!Window::terminal_key_down(6, 8));
    assert!(!Window::terminal_key_down(1, 65));

    assert_eq!(window.terminal_key_up(13, true, &mut lifecycle), Ok(false));
    assert_eq!(window.terminal_key_up(13, false, &mut lifecycle), Ok(true));
    assert_eq!(lifecycle.commands, vec!["1 + 1"]);
    assert!(window.terminal().text().ends_with("2\n>>>  "));

    assert_eq!(
        window.terminal_mouse_down(
            MouseButton::Left,
            PopupAnchor { x: 10.0, y: 20.0 },
            PopupAnchor { x: 3.0, y: 4.0 },
            &mut lifecycle,
        ),
        Ok(false)
    );
    assert_eq!(
        window.terminal_mouse_down(
            MouseButton::Right,
            PopupAnchor { x: 10.0, y: 20.0 },
            PopupAnchor { x: 3.0, y: 4.0 },
            &mut lifecycle,
        ),
        Ok(true)
    );
    assert_eq!(
        lifecycle.terminal_popup,
        Some(PopupAnchor { x: 13.0, y: 24.0 })
    );
}
