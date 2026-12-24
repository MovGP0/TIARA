use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::text_editor;
use iced::window;

use super::{
    DrawingPreferencesHost, FileDialogMode, FocusedPasteHost, InterpreterActivationHost,
    InterpreterActivationState, InterpreterBackgroundPopupHost, InterpreterCaseMatching,
    InterpreterCloseAction, InterpreterColorDialog, InterpreterComponentUpdateHost,
    InterpreterConfiguration, InterpreterConfigurationAppender, InterpreterCursorPolicy,
    InterpreterDocumentGuardHost, InterpreterDocumentGuardMode, InterpreterEditCommand,
    InterpreterEditorFont, InterpreterEditorSearchHost, InterpreterFindHost, InterpreterFontDialog,
    InterpreterFontPitch, InterpreterFontStyle, InterpreterIdleHost, InterpreterKeyUpHost,
    InterpreterLifecycleHost, InterpreterOptionsHost, InterpreterPlacementHost,
    InterpreterResource, InterpreterRunHost, InterpreterRunMode, InterpreterRunOutcome,
    InterpreterRunReport, InterpreterRunRequest, InterpreterSearchCoordinator,
    InterpreterSearchDialogHost, InterpreterSearchDialogResult, InterpreterSearchDirection,
    InterpreterSearchExecution, InterpreterSearchMode, InterpreterSearchOrigin,
    InterpreterSearchOutcome, InterpreterSearchRequest, InterpreterSearchSelection,
    InterpreterSearchValues, InterpreterShowState, InterpreterStartup, InterpreterSymbol,
    InterpreterUnsavedChoice, InterpreterUnsavedPrompt, InterpreterWordMatching, IprDecoder,
    IprLoadError, IprSerializer, Message, NewDocumentHost, NewDocumentOutcome, NumericalFormatHost,
    OpenDocumentHost, OpenDocumentOutcome, PasteFocus, SaveAsHandler, SaveIprDialog,
    SymbolTableHost, SystemTextBackground, SystemTextBorder, SystemTextPresentation, Window,
    execute_interpreter_search, load_ipr_document_from_utf8,
};
use crate::drawing_preferences::{
    DrawingOwner, DrawingPreferences, EditField as DrawingEditField, Message as DrawingMessage,
};
use crate::numerical_format::{ImaginarySymbol, Message as NumericalFormatMessage};

fn window_with_symbols(names: &[&str]) -> Window {
    Window {
        symbols: names
            .iter()
            .map(|name| InterpreterSymbol {
                name: (*name).to_owned(),
            })
            .collect(),
        ..Window::default()
    }
}

fn completed_run(cursor_policy: InterpreterCursorPolicy) -> InterpreterRunReport {
    InterpreterRunReport {
        outcome: InterpreterRunOutcome::Completed,
        cursor_policy,
    }
}

struct NewHost {
    approved: bool,
    parameters: Vec<String>,
    approval_inputs: Vec<bool>,
}

impl NewDocumentHost for NewHost {
    fn approve_new_document(&mut self, document_modified: bool) -> bool {
        self.approval_inputs.push(document_modified);
        self.approved
    }

    fn available_parameters(&mut self) -> Vec<String> {
        std::mem::take(&mut self.parameters)
    }
}

struct OpenHost {
    selection: Result<Option<std::path::PathBuf>, &'static str>,
    loaded_text: Option<String>,
    loaded_configuration: Option<InterpreterConfiguration>,
    initial_directories: Vec<Option<std::path::PathBuf>>,
    loaded_paths: Vec<std::path::PathBuf>,
    load_error: Option<&'static str>,
}

struct OptionsHost {
    initialized_values: Vec<bool>,
    accepted_values: Vec<bool>,
    result: Result<(), &'static str>,
}

#[derive(Default)]
struct PasteHost {
    forwarded: usize,
}

struct FindHost {
    observed_text: Vec<String>,
    find_calls: usize,
    replace_calls: usize,
    search_again_calls: usize,
    result: Result<(), &'static str>,
}

struct SearchDialogHost {
    dialog_result: Option<Result<InterpreterSearchDialogResult, &'static str>>,
    execute_result: Result<(), &'static str>,
    observed_modes: Vec<InterpreterSearchMode>,
    observed_initial: Vec<InterpreterSearchValues>,
    observed_programs: Vec<String>,
    observed_preload: Vec<bool>,
    executed: Vec<InterpreterSearchRequest>,
}

struct EditorSearchHost {
    result: Result<usize, &'static str>,
    requests: Vec<InterpreterSearchRequest>,
    notifications: usize,
}

struct NumericalHost {
    messages: Vec<NumericalFormatMessage>,
    initial_imaginary: Vec<ImaginarySymbol>,
    result: Result<(), &'static str>,
}

struct DrawingHost {
    messages: Vec<DrawingMessage>,
    result: Result<(), &'static str>,
}

struct SymbolHost {
    exists: bool,
    create_calls: usize,
    fallback_calls: usize,
    bindings: Vec<(u64, String)>,
    show_calls: usize,
    create_result: Result<(), &'static str>,
    fallback_result: Result<String, &'static str>,
    bind_result: Result<(), &'static str>,
    show_result: Result<(), &'static str>,
}

struct RunHost {
    observed_modes: Vec<InterpreterRunMode>,
    observed_source: Vec<String>,
    observed_configurations: Vec<InterpreterConfiguration>,
    observed_saved_lines: Vec<usize>,
    result: Result<InterpreterRunReport, &'static str>,
}

struct HelpHost {
    resolved_path: std::path::PathBuf,
    resolution_requests: Vec<std::path::PathBuf>,
    open_requests: Vec<(std::path::PathBuf, u32)>,
}

struct LifecycleHost {
    startup: Option<InterpreterStartup>,
    show: InterpreterShowState,
    form_state_keys: Vec<String>,
    show_calls: usize,
    released_resources: Vec<InterpreterResource>,
}

struct ActivationHost {
    result: Option<InterpreterActivationState>,
    sources: Vec<String>,
    configurations: Vec<InterpreterConfiguration>,
}

struct DocumentGuardHost {
    choice: Result<InterpreterUnsavedChoice, &'static str>,
    prompts: Vec<InterpreterUnsavedPrompt>,
    save_calls: usize,
    clear_modified_on_save: bool,
    save_result: Result<(), &'static str>,
}

struct FontDialog {
    result: Result<Option<InterpreterEditorFont>, &'static str>,
    seeds: Vec<InterpreterEditorFont>,
}

struct BackgroundPopupHost {
    relative_points: Vec<iced::Point>,
    screen_point: iced::Point,
    opened_points: Vec<iced::Point>,
    conversion_error: Option<&'static str>,
    open_error: Option<&'static str>,
}

struct ColorDialog {
    seeds: Vec<u32>,
    result: Result<Option<u32>, &'static str>,
}

impl InterpreterColorDialog for ColorDialog {
    type Error = &'static str;

    fn select_color(&mut self, current_color: u32) -> Result<Option<u32>, Self::Error> {
        self.seeds.push(current_color);
        self.result
    }
}

impl InterpreterBackgroundPopupHost for BackgroundPopupHost {
    type Error = &'static str;

    fn button_point_to_screen(&mut self, point: iced::Point) -> Result<iced::Point, Self::Error> {
        self.relative_points.push(point);
        self.conversion_error.map_or(Ok(self.screen_point), Err)
    }

    fn open_background_popup(&mut self, screen_point: iced::Point) -> Result<(), Self::Error> {
        self.opened_points.push(screen_point);
        self.open_error.map_or(Ok(()), Err)
    }
}

struct IdleHost {
    clipboard_has_text: bool,
    checks: usize,
}

struct KeyUpHost {
    suppressed: bool,
    run_calls: usize,
    modes: Vec<InterpreterRunMode>,
    result: Result<InterpreterRunReport, &'static str>,
}

impl InterpreterKeyUpHost for KeyUpHost {
    fn enter_execution_suppressed(&self) -> bool {
        self.suppressed
    }
}

impl InterpreterRunHost for KeyUpHost {
    type Error = &'static str;

    fn execute_runtime(
        &mut self,
        request: &InterpreterRunRequest,
    ) -> Result<InterpreterRunReport, Self::Error> {
        self.run_calls = self.run_calls.saturating_add(1);
        self.modes.push(request.mode);
        self.result.clone()
    }
}

impl InterpreterIdleHost for IdleHost {
    fn clipboard_has_text(&mut self) -> bool {
        self.checks = self.checks.saturating_add(1);
        self.clipboard_has_text
    }
}

impl InterpreterFontDialog for FontDialog {
    type Error = &'static str;

    fn select_font(
        &mut self,
        current: &InterpreterEditorFont,
    ) -> Result<Option<InterpreterEditorFont>, Self::Error> {
        self.seeds.push(current.clone());
        self.result.clone()
    }
}

impl InterpreterDocumentGuardHost for DocumentGuardHost {
    type Error = &'static str;

    fn prompt_unsaved_document(
        &mut self,
        prompt: InterpreterUnsavedPrompt,
    ) -> Result<InterpreterUnsavedChoice, Self::Error> {
        self.prompts.push(prompt);
        self.choice
    }

    fn save_document(&mut self, window: &mut Window) -> Result<(), Self::Error> {
        self.save_calls = self.save_calls.saturating_add(1);
        if self.clear_modified_on_save {
            window.document_modified = false;
        }
        self.save_result
    }
}

impl InterpreterActivationHost for ActivationHost {
    fn rebuild_runtime_symbols(
        &mut self,
        source: &str,
        configuration: &InterpreterConfiguration,
    ) -> InterpreterActivationState {
        self.sources.push(source.to_owned());
        self.configurations.push(configuration.clone());
        self.result.take().expect("activation result is available")
    }
}

impl InterpreterLifecycleHost for LifecycleHost {
    fn load_startup(&mut self, form_state_key: &str) -> InterpreterStartup {
        self.form_state_keys.push(form_state_key.to_owned());
        self.startup.take().expect("startup is available once")
    }

    fn prepare_show(&mut self) -> InterpreterShowState {
        self.show_calls = self.show_calls.saturating_add(1);
        self.show.clone()
    }

    fn release_resource(&mut self, resource: InterpreterResource) {
        self.released_resources.push(resource);
    }
}

impl crate::bill_of_materials::HelpAdapter for HelpHost {
    fn resolve_localized_file(&mut self, base_help_file: &std::path::Path) -> std::path::PathBuf {
        self.resolution_requests.push(base_help_file.to_owned());
        self.resolved_path.clone()
    }

    fn open_context(&mut self, help_file: &std::path::Path, context: u32) {
        self.open_requests.push((help_file.to_owned(), context));
    }
}

impl InterpreterRunHost for RunHost {
    type Error = &'static str;

    fn execute_runtime(
        &mut self,
        request: &InterpreterRunRequest,
    ) -> Result<InterpreterRunReport, Self::Error> {
        self.observed_modes.push(request.mode);
        self.observed_source.push(request.source.clone());
        self.observed_configurations
            .push(request.configuration.clone());
        self.observed_saved_lines.push(request.saved_line);
        self.result.clone()
    }
}

impl SymbolTableHost for SymbolHost {
    type Error = &'static str;

    fn symbol_table_exists(&self) -> bool {
        self.exists
    }

    fn create_symbol_table(&mut self) -> Result<(), Self::Error> {
        self.create_calls = self.create_calls.saturating_add(1);
        self.create_result?;
        self.exists = true;
        Ok(())
    }

    fn localized_empty_symbol_line(&mut self) -> Result<String, Self::Error> {
        self.fallback_calls = self.fallback_calls.saturating_add(1);
        self.fallback_result.clone()
    }

    fn bind_symbol_table(
        &mut self,
        interpreter_generation: u64,
        symbol_list_text: &str,
    ) -> Result<(), Self::Error> {
        self.bindings
            .push((interpreter_generation, symbol_list_text.to_owned()));
        self.bind_result
    }

    fn show_and_activate_symbol_table(&mut self) -> Result<(), Self::Error> {
        self.show_calls = self.show_calls.saturating_add(1);
        self.show_result
    }
}

impl DrawingPreferencesHost for DrawingHost {
    type Error = &'static str;

    fn show_drawing_preferences_dialog(
        &mut self,
        dialog: &mut crate::drawing_preferences::Window,
    ) -> Result<(), Self::Error> {
        for message in std::mem::take(&mut self.messages) {
            dialog.update(message);
        }
        self.result
    }
}

impl NumericalFormatHost for NumericalHost {
    type Error = &'static str;

    fn show_numerical_format_dialog(
        &mut self,
        dialog: &mut crate::numerical_format::Window,
    ) -> Result<(), Self::Error> {
        self.initial_imaginary
            .push(dialog.staging().numerical.imaginary);
        self.result?;
        for message in std::mem::take(&mut self.messages) {
            dialog.update(message);
        }
        Ok(())
    }
}

impl InterpreterFindHost for FindHost {
    type Error = &'static str;

    fn open_find_dialog(&mut self, program: &mut text_editor::Content) -> Result<(), Self::Error> {
        self.observed_text.push(program.text());
        self.find_calls = self.find_calls.saturating_add(1);
        self.result
    }

    fn open_replace_dialog(
        &mut self,
        program: &mut text_editor::Content,
    ) -> Result<(), Self::Error> {
        self.observed_text.push(program.text());
        self.replace_calls = self.replace_calls.saturating_add(1);
        self.result
    }

    fn search_again_forward(
        &mut self,
        program: &mut text_editor::Content,
    ) -> Result<(), Self::Error> {
        self.observed_text.push(program.text());
        self.search_again_calls = self.search_again_calls.saturating_add(1);
        self.result
    }
}

impl InterpreterSearchDialogHost for SearchDialogHost {
    type Error = &'static str;

    fn show_search_dialog(
        &mut self,
        mode: InterpreterSearchMode,
        initial: &InterpreterSearchValues,
        program: &text_editor::Content,
        preload_from_editor: bool,
    ) -> Result<InterpreterSearchDialogResult, Self::Error> {
        self.observed_modes.push(mode);
        self.observed_initial.push(initial.clone());
        self.observed_programs.push(program.text());
        self.observed_preload.push(preload_from_editor);
        self.dialog_result
            .take()
            .expect("dialog result is available")
    }

    fn execute_search(
        &mut self,
        _program: &mut text_editor::Content,
        request: &InterpreterSearchRequest,
    ) -> Result<(), Self::Error> {
        self.executed.push(request.clone());
        self.execute_result
    }
}

impl InterpreterEditorSearchHost for EditorSearchHost {
    type Error = &'static str;

    fn search_replace(
        &mut self,
        _program: &mut text_editor::Content,
        request: &InterpreterSearchRequest,
    ) -> Result<usize, Self::Error> {
        self.requests.push(request.clone());
        self.result
    }

    fn notify_no_match(&mut self) {
        self.notifications = self.notifications.saturating_add(1);
    }
}

impl FocusedPasteHost for PasteHost {
    fn forward_paste_to_focused_window(&mut self) {
        self.forwarded = self.forwarded.saturating_add(1);
    }
}

impl InterpreterOptionsHost for OptionsHost {
    type Error = &'static str;

    fn show_modal(
        &mut self,
        dialog: &mut super::options_dialog::OptionsDialog,
    ) -> Result<(), Self::Error> {
        self.initialized_values
            .push(dialog.keep_cursor_position_checked());
        dialog.update(super::options_dialog::Message::KeepCursorChanged(true));
        dialog.update(super::options_dialog::Message::Accept);
        self.accepted_values
            .push(dialog.staged_keep_cursor_position());
        self.result
    }
}

impl OpenDocumentHost for OpenHost {
    type Error = &'static str;

    fn select_ipr_file(
        &mut self,
        initial_directory: Option<&std::path::Path>,
    ) -> Result<Option<std::path::PathBuf>, Self::Error> {
        self.initial_directories
            .push(initial_directory.map(std::path::Path::to_path_buf));
        self.selection.clone()
    }

    fn load_ipr_document(
        &mut self,
        path: &std::path::Path,
        program: &mut text_editor::Content,
        configuration: &mut InterpreterConfiguration,
    ) -> Result<(), Self::Error> {
        self.loaded_paths.push(path.to_path_buf());
        if let Some(error) = self.load_error {
            return Err(error);
        }
        if let Some(text) = self.loaded_text.take() {
            *program = text_editor::Content::with_text(&text);
        }
        if let Some(loaded_configuration) = self.loaded_configuration.take() {
            *configuration = loaded_configuration;
        }
        Ok(())
    }
}

fn open_host(selection: Option<&str>) -> OpenHost {
    OpenHost {
        selection: Ok(selection.map(std::path::PathBuf::from)),
        loaded_text: Some("loaded program".to_owned()),
        loaded_configuration: Some(InterpreterConfiguration::new(vec![99])),
        initial_directories: Vec::new(),
        loaded_paths: Vec::new(),
        load_error: None,
    }
}

struct RecordingDecoder {
    result: Result<String, &'static str>,
    sources: Vec<String>,
    configuration_values: Vec<u64>,
}

#[derive(Default)]
struct RecordingSerializer {
    paths: Vec<std::path::PathBuf>,
    program_lines: Vec<Vec<String>>,
    configurations: Vec<InterpreterConfiguration>,
    include_configuration: Vec<bool>,
    error: Option<&'static str>,
}

impl IprSerializer for RecordingSerializer {
    type Error = &'static str;

    fn write_ipr(
        &mut self,
        path: &std::path::Path,
        program_lines: &[String],
        configuration: &InterpreterConfiguration,
        include_configuration: bool,
    ) -> Result<(), Self::Error> {
        self.paths.push(path.to_path_buf());
        self.program_lines.push(program_lines.to_vec());
        self.configurations.push(configuration.clone());
        self.include_configuration.push(include_configuration);
        self.error.map_or(Ok(()), Err)
    }
}

#[derive(Default)]
struct RecordingConfigurationAppender {
    configurations: Vec<InterpreterConfiguration>,
    lines: Vec<String>,
    error: Option<&'static str>,
}

impl InterpreterConfigurationAppender for RecordingConfigurationAppender {
    type Error = &'static str;

    fn append_configuration(
        &mut self,
        target: &mut Vec<String>,
        configuration: &InterpreterConfiguration,
    ) -> Result<(), Self::Error> {
        self.configurations.push(configuration.clone());
        target.append(&mut self.lines);
        self.error.map_or(Ok(()), Err)
    }
}

struct ComponentUpdateHost {
    actions: Vec<&'static str>,
    source_lines: Vec<String>,
    configurations: Vec<InterpreterConfiguration>,
    fonts: Vec<InterpreterEditorFont>,
    bounds: iced::Rectangle,
    fail_on: Option<&'static str>,
}

impl ComponentUpdateHost {
    fn record(&mut self, action: &'static str) -> Result<(), &'static str> {
        self.actions.push(action);
        if self.fail_on == Some(action) {
            Err(action)
        } else {
            Ok(())
        }
    }
}

impl InterpreterComponentUpdateHost for ComponentUpdateHost {
    type Error = &'static str;

    fn replace_component_content(
        &mut self,
        source_lines: &[String],
        configuration: &InterpreterConfiguration,
        editor_font: &InterpreterEditorFont,
    ) -> Result<(), Self::Error> {
        self.source_lines = source_lines.to_vec();
        self.configurations.push(configuration.clone());
        self.fonts.push(editor_font.clone());
        self.record("replace")
    }

    fn mark_schematic_changed(&mut self) -> Result<(), Self::Error> {
        self.record("mark")
    }

    fn component_bounds(&mut self) -> Result<iced::Rectangle, Self::Error> {
        self.record("bounds")?;
        Ok(self.bounds)
    }

    fn update_schematic_bounds(&mut self, bounds: iced::Rectangle) -> Result<(), Self::Error> {
        assert_eq!(bounds, self.bounds);
        self.record("update")
    }

    fn request_close(&mut self) -> Result<(), Self::Error> {
        self.record("close")
    }
}

impl InterpreterPlacementHost for ComponentUpdateHost {
    fn append_placement_configuration(
        &mut self,
        target: &mut Vec<String>,
        configuration: &InterpreterConfiguration,
    ) -> Result<(), Self::Error> {
        self.configurations.push(configuration.clone());
        target.extend([
            "@ Configuration begin".to_owned(),
            "configuration value".to_owned(),
            ".@ Configuration end".to_owned(),
        ]);
        self.record("append")
    }

    fn insert_schematic_text_object(
        &mut self,
        serialized_lines: &[String],
        editor_font: &InterpreterEditorFont,
        subtype: u8,
    ) -> Result<(), Self::Error> {
        assert_eq!(subtype, 1);
        self.source_lines = serialized_lines.to_vec();
        self.fonts.push(editor_font.clone());
        self.record("insert")
    }
}

#[derive(Default)]
struct RecordingSaveAs {
    calls: usize,
    error: Option<&'static str>,
}

impl SaveAsHandler for RecordingSaveAs {
    type Error = &'static str;

    fn save_as(&mut self, _window: &mut Window) -> Result<(), Self::Error> {
        self.calls += 1;
        self.error.map_or(Ok(()), Err)
    }
}

struct RecordingSaveDialog {
    selection: Result<Option<std::path::PathBuf>, &'static str>,
    proposed_names: Vec<String>,
}

impl SaveIprDialog for RecordingSaveDialog {
    type Error = &'static str;

    fn select_ipr_path(
        &mut self,
        proposed_file_name: &str,
    ) -> Result<Option<std::path::PathBuf>, Self::Error> {
        self.proposed_names.push(proposed_file_name.to_owned());
        self.selection.clone()
    }
}

impl IprDecoder for RecordingDecoder {
    type Error = &'static str;

    fn decode_program(
        &mut self,
        source: &str,
        configuration: &mut InterpreterConfiguration,
    ) -> Result<String, Self::Error> {
        self.sources.push(source.to_owned());
        *configuration = InterpreterConfiguration::new(self.configuration_values.clone());
        self.result.clone()
    }
}

fn temporary_folder(name: &str) -> std::path::PathBuf {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.temp/interpreter")
        .join(format!("{name}-{}", std::process::id()));
    if folder.exists() {
        std::fs::remove_dir_all(&folder).expect("previous temporary cleanup");
    }
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

fn symbol_names(window: &Window) -> Vec<&str> {
    window
        .symbols
        .iter()
        .map(|symbol| symbol.name.as_str())
        .collect()
}

#[test]
fn update_renames_the_existing_imaginary_unit_symbol_in_place() {
    let mut window = window_with_symbols(&["pi", "i", "answer"]);
    let record_address = std::ptr::from_ref(&window.symbols[1]);

    window.update(Message::rename_imaginary_unit('i', 'j'));

    assert_eq!(symbol_names(&window), ["pi", "j", "answer"]);
    assert_eq!(std::ptr::from_ref(&window.symbols[1]), record_address);
}

#[test]
fn update_does_not_change_symbols_when_the_old_name_is_absent() {
    let mut window = window_with_symbols(&["pi", "answer"]);

    window.update(Message::rename_imaginary_unit('i', 'j'));

    assert_eq!(symbol_names(&window), ["pi", "answer"]);
}

#[test]
fn update_supports_renaming_j_back_to_i() {
    let mut window = window_with_symbols(&["pi", "j", "answer"]);

    window.update(Message::rename_imaginary_unit('j', 'i'));

    assert_eq!(symbol_names(&window), ["pi", "i", "answer"]);
}

#[test]
fn update_keeps_the_symbol_when_the_selection_does_not_change() {
    let mut window = window_with_symbols(&["pi", "j", "answer"]);

    window.update(Message::rename_imaginary_unit('j', 'j'));

    assert_eq!(symbol_names(&window), ["pi", "j", "answer"]);
}

#[test]
fn fun_017efdf0_initializes_interpreter_runtime_dialogs_and_ui_defaults() {
    let configuration = InterpreterConfiguration::new(vec![4, 8, 15, 16, 23, 42]);
    let mut window = Window {
        program: text_editor::Content::with_text("old source"),
        document_modified: true,
        current_file_name: "old.ipr".to_owned(),
        search_again_enabled: true,
        interpreter_generation: 6,
        ..Window::default()
    };
    let mut host = LifecycleHost {
        startup: Some(InterpreterStartup {
            localized_caption_template: "Localized Interpreter-<%s>".to_owned(),
            user_examples_directory: std::path::PathBuf::from("C:/User Examples"),
            tina_examples_directory: std::path::PathBuf::from("C:/TINA/Examples"),
            configuration: configuration.clone(),
        }),
        show: InterpreterShowState {
            line_label: "Line:".to_owned(),
            column_label: "Col:".to_owned(),
            execution_status: "Successfully compiled".to_owned(),
            runtime_mode_status: "Editing commands".to_owned(),
        },
        form_state_keys: Vec::new(),
        show_calls: 0,
        released_resources: Vec::new(),
    };

    window.form_create(&mut host);

    assert_eq!(host.form_state_keys, ["bmInterp"]);
    assert_eq!(window.program.text(), "\n");
    assert!(!window.document_modified);
    assert_eq!(window.current_file_name, "noname.ipr");
    assert_eq!(window.caption, "Localized Interpreter-<noname.ipr>");
    assert!(!window.search_again_enabled);
    assert_eq!(window.interpreter_generation, 7);
    assert_eq!(window.interpreter_configuration, configuration);
    assert_eq!(window.help_context, 5001);
    assert_eq!(
        window.lifecycle_state,
        super::InterpreterLifecycleState::Initialized
    );
    assert_eq!(
        window.system_text_presentation.background,
        SystemTextBackground::Transparent
    );
    assert_eq!(window.system_text_presentation.color, 0x00ff_ffff);
    assert_eq!(
        window.system_text_presentation.border,
        SystemTextBorder::None
    );

    let open = window.open_dialog.as_ref().expect("Open dialog");
    assert_eq!(open.name, "OpenIPRDlg");
    assert_eq!(open.default_extension, "ipr");
    assert_eq!(open.filter, "Interpreter file (*.IPR)|*.IPR");
    assert_eq!(open.options.mode, FileDialogMode::OpenExisting);
    assert!(open.options.validate_path);
    assert!(open.options.resizable);
    assert_eq!(
        open.initial_directory,
        std::path::Path::new("C:/TINA/Examples")
    );
    assert_eq!(open.places[0].0, "User Examples");
    assert_eq!(open.places[1].0, "Tina Examples");

    let save = window.save_dialog.as_ref().expect("Save dialog");
    assert_eq!(save.name, "SaveIPRDlg");
    assert_eq!(
        save.options.mode,
        FileDialogMode::SaveWithOverwriteConfirmation
    );
    assert_eq!(
        save.initial_directory,
        std::path::Path::new("C:/User Examples")
    );
}

#[test]
fn fun_017f0520_localizes_show_status_and_activates_syntax_presentation() {
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged source"),
        document_modified: true,
        current_file_name: "existing.ipr".to_owned(),
        lifecycle_state: super::InterpreterLifecycleState::Initialized,
        ..Window::default()
    };
    let mut host = LifecycleHost {
        startup: None,
        show: InterpreterShowState {
            line_label: "Line:".to_owned(),
            column_label: "Column:".to_owned(),
            execution_status: "Compiled".to_owned(),
            runtime_mode_status: "Editing commands".to_owned(),
        },
        form_state_keys: Vec::new(),
        show_calls: 0,
        released_resources: Vec::new(),
    };

    window.form_show(&mut host);

    assert_eq!(host.show_calls, 1);
    assert_eq!(
        window.status,
        "Line: 1 Column: 1    Compiled    Editing commands"
    );
    assert_eq!(window.status_detail, "Editing commands");
    assert_eq!(
        window.syntax_highlighting_state,
        super::SyntaxHighlightingState::Active
    );
    assert_eq!(
        window.lifecycle_state,
        super::InterpreterLifecycleState::Shown
    );
    assert_eq!(window.program.text(), "unchanged source\n");
    assert!(window.document_modified);
    assert_eq!(window.current_file_name, "existing.ipr");
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017f07c0_rebuilds_runtime_symbols_and_current_localized_caption() {
    let configuration = InterpreterConfiguration::new(vec![7, 11]);
    let mut window = Window {
        program: text_editor::Content::with_text("result = input"),
        symbols: vec![InterpreterSymbol {
            name: "stale".to_owned(),
        }],
        parameters: vec!["stale".to_owned()],
        interpreter_configuration: configuration.clone(),
        document_modified: true,
        current_file_name: "C:/Work/Demo.IPR".to_owned(),
        caption_template: "Lokaler Interpreter-<%s>".to_owned(),
        caption: "stale caption".to_owned(),
        symbol_list_text: "stale list".to_owned(),
        ..Window::default()
    };
    let mut host = ActivationHost {
        result: Some(InterpreterActivationState {
            parameters: vec!["input".to_owned()],
            symbols: vec!["pi".to_owned(), "input".to_owned()],
            symbol_list_text: "pi\ninput".to_owned(),
        }),
        sources: Vec::new(),
        configurations: Vec::new(),
    };
    let text = window.program.text();
    let cursor = window.program.cursor_position();

    window.form_activate(&mut host);

    assert_eq!(host.sources, ["result = input\n"]);
    assert_eq!(host.configurations, [configuration]);
    assert_eq!(window.parameters, ["input"]);
    assert_eq!(symbol_names(&window), ["pi", "input"]);
    assert_eq!(window.symbol_list_text, "pi\ninput");
    assert_eq!(window.caption, "Lokaler Interpreter-<Demo.IPR>");
    assert_eq!(window.program.text(), text);
    assert_eq!(window.program.cursor_position(), cursor);
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017f07b0_refreshes_one_based_caret_status_without_editor_changes() {
    let mut window = Window {
        program: text_editor::Content::with_text("first\nsecond"),
        document_modified: true,
        current_file_name: "existing.ipr".to_owned(),
        line_label: "Line:".to_owned(),
        column_label: "Column:".to_owned(),
        execution_status_text: "Compiled".to_owned(),
        runtime_mode_status_text: "Editing".to_owned(),
        ..Window::default()
    };
    window
        .program
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
    let text = window.program.text();
    let cursor = window.program.cursor_position();
    let selection = window.program.selection();
    let undo_history = window.undo_history.clone();
    let redo_history = window.redo_history.clone();

    window.editor_clicked();

    assert_eq!(window.status, "Line: 2 Column: 7    Compiled    Editing");
    assert_eq!(window.program.text(), text);
    assert_eq!(window.program.cursor_position(), cursor);
    assert_eq!(window.program.selection(), selection);
    assert_eq!(window.undo_history, undo_history);
    assert_eq!(window.redo_history, redo_history);
    assert!(window.document_modified);
    assert_eq!(window.current_file_name, "existing.ipr");

    window.editor_clicked();

    assert_eq!(window.status, "Line: 2 Column: 7    Compiled    Editing");
}

#[test]
fn fun_017f1730_mouse_down_only_refreshes_caret_status() {
    let mut window = Window {
        program: text_editor::Content::with_text("first\nsecond"),
        document_modified: true,
        ..Window::default()
    };
    window
        .program
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
    let text = window.program.text();
    let cursor = window.program.cursor_position();

    window.editor_mouse_down();

    assert_eq!(
        window.status,
        "Line: 2 Col: 7    Successfully compiled    Editing commands"
    );
    assert_eq!(window.program.text(), text);
    assert_eq!(window.program.cursor_position(), cursor);
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017f1750_mouse_up_only_refreshes_caret_status() {
    let mut window = Window {
        program: text_editor::Content::with_text("first\nsecond"),
        document_modified: true,
        ..Window::default()
    };
    window
        .program
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
    let selection = window.program.selection();

    window.editor_mouse_up();

    assert_eq!(
        window.status,
        "Line: 2 Col: 7    Successfully compiled    Editing commands"
    );
    assert_eq!(window.program.selection(), selection);
    assert_eq!(window.program.text(), "first\nsecond\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017f1780_disables_one_shot_timer_and_allows_progress_feedback() {
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged source"),
        document_modified: true,
        status: "unchanged status".to_owned(),
        ..Window::default()
    };
    window.start_progress_timer();
    assert!(window.progress_timer_enabled());
    assert!(!window.progress_feedback_enabled());

    window.update(Message::ProgressTimerElapsed);

    assert!(!window.progress_timer_enabled());
    assert_eq!(
        window.progress_timer_interval(),
        std::time::Duration::from_millis(1_000)
    );
    assert!(window.progress_feedback_enabled());
    assert_eq!(window.program.text(), "unchanged source\n");
    assert!(window.document_modified);
    assert_eq!(window.status, "unchanged status");

    window.progress_timer_elapsed();

    assert!(!window.progress_timer_enabled());
    assert!(window.progress_feedback_enabled());
}

#[test]
fn fun_017f0950_composes_localized_line_then_column_from_displayed_caret() {
    let mut window = Window {
        program: text_editor::Content::with_text("one\ntwo"),
        line_label: "Zeile:".to_owned(),
        column_label: "Spalte:".to_owned(),
        execution_status_text: "Übersetzt".to_owned(),
        runtime_mode_status_text: "Bearbeiten".to_owned(),
        ..Window::default()
    };
    window
        .program
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));

    window.refresh_caret_status();

    assert_eq!(
        window.status,
        "Zeile: 2 Spalte: 4    Übersetzt    Bearbeiten"
    );
}

#[test]
fn fun_017f0f10_always_selects_release_without_form_state_changes() {
    let window = Window {
        program: text_editor::Content::with_text("unsaved source"),
        document_modified: true,
        current_file_name: "unsaved.ipr".to_owned(),
        lifecycle_state: super::InterpreterLifecycleState::Shown,
        ..Window::default()
    };

    let action = window.form_close();

    assert_eq!(action, InterpreterCloseAction::Release);
    assert_eq!(window.program.text(), "unsaved source\n");
    assert!(window.document_modified);
    assert_eq!(window.current_file_name, "unsaved.ipr");
    assert_eq!(
        window.lifecycle_state,
        super::InterpreterLifecycleState::Shown
    );
}

#[test]
fn fun_017f0f20_returns_close_guard_veto_without_extra_state_changes() {
    let mut window = Window {
        program: text_editor::Content::with_text("unsaved source"),
        document_modified: true,
        current_file_name: "C:/Work/demo.ipr".to_owned(),
        ..Window::default()
    };
    let mut host = DocumentGuardHost {
        choice: Ok(InterpreterUnsavedChoice::Cancel),
        prompts: Vec::new(),
        save_calls: 0,
        clear_modified_on_save: false,
        save_result: Ok(()),
    };

    let permitted = window.form_close_query(&mut host);

    assert_eq!(permitted, Ok(false));
    assert_eq!(
        host.prompts,
        [InterpreterUnsavedPrompt::Standalone {
            uppercase_name: "C:/WORK/DEMO.IPR".to_owned(),
        }]
    );
    assert_eq!(host.save_calls, 0);
    assert_eq!(window.program.text(), "unsaved source\n");
    assert!(window.document_modified);
}

#[test]
fn fun_017f0f20_permits_an_unmodified_close_without_prompting() {
    let mut window = Window::default();
    let mut host = DocumentGuardHost {
        choice: Err("must not prompt"),
        prompts: Vec::new(),
        save_calls: 0,
        clear_modified_on_save: false,
        save_result: Err("must not save"),
    };

    let permitted = window.form_close_query(&mut host);

    assert_eq!(permitted, Ok(true));
    assert!(host.prompts.is_empty());
    assert_eq!(host.save_calls, 0);
}

#[test]
fn fun_017f1540_standalone_yes_saves_then_permits_without_rechecking_modified() {
    let mut window = Window {
        document_modified: true,
        current_file_name: "demo.ipr".to_owned(),
        ..Window::default()
    };
    let mut host = DocumentGuardHost {
        choice: Ok(InterpreterUnsavedChoice::Yes),
        prompts: Vec::new(),
        save_calls: 0,
        clear_modified_on_save: false,
        save_result: Ok(()),
    };

    let permitted = window.guard_document(&mut host, InterpreterDocumentGuardMode::Close);

    assert_eq!(permitted, Ok(true));
    assert_eq!(host.save_calls, 1);
    assert!(window.document_modified);
}

#[test]
fn fun_017f1540_standalone_no_permits_without_saving() {
    let mut window = Window {
        document_modified: true,
        ..Window::default()
    };
    let mut host = DocumentGuardHost {
        choice: Ok(InterpreterUnsavedChoice::No),
        prompts: Vec::new(),
        save_calls: 0,
        clear_modified_on_save: false,
        save_result: Err("must not save"),
    };

    let permitted = window.guard_document(&mut host, InterpreterDocumentGuardMode::Replace);

    assert_eq!(permitted, Ok(true));
    assert_eq!(host.save_calls, 0);
    assert!(window.document_modified);
}

#[test]
fn fun_017f1540_propagates_standalone_save_error() {
    let mut window = Window {
        document_modified: true,
        ..Window::default()
    };
    let mut host = DocumentGuardHost {
        choice: Ok(InterpreterUnsavedChoice::Yes),
        prompts: Vec::new(),
        save_calls: 0,
        clear_modified_on_save: false,
        save_result: Err("save failed"),
    };

    let permitted = window.guard_document(&mut host, InterpreterDocumentGuardMode::Close);

    assert_eq!(permitted, Err("save failed"));
    assert_eq!(host.save_calls, 1);
}

#[test]
fn fun_017f1540_embedded_close_records_yes_and_no_without_saving() {
    for (choice, expected) in [
        (
            InterpreterUnsavedChoice::Yes,
            super::InterpreterUpdateChoice::Update,
        ),
        (
            InterpreterUnsavedChoice::No,
            super::InterpreterUpdateChoice::DoNotUpdate,
        ),
    ] {
        let mut window = Window {
            document_modified: true,
            document_mode: super::InterpreterDocumentMode::EmbeddedUpdate,
            ..Window::default()
        };
        let mut host = DocumentGuardHost {
            choice: Ok(choice),
            prompts: Vec::new(),
            save_calls: 0,
            clear_modified_on_save: false,
            save_result: Err("must not save"),
        };

        let permitted = window.guard_document(&mut host, InterpreterDocumentGuardMode::Close);

        assert_eq!(permitted, Ok(true));
        assert_eq!(host.prompts, [InterpreterUnsavedPrompt::EmbeddedUpdate]);
        assert_eq!(host.save_calls, 0);
        assert_eq!(window.embedded_update_choice, Some(expected));
    }
}

#[test]
fn fun_017f1430_reseeds_font_dialog_and_applies_only_an_accepted_complete_font() {
    let initial = InterpreterEditorFont::default();
    let selected = InterpreterEditorFont {
        family: "JetBrains Mono".to_owned(),
        size_points: 13,
        styles: vec![InterpreterFontStyle::Bold, InterpreterFontStyle::Underline],
        color_rgba: [12, 34, 56, 255],
        charset: 238,
        pitch: InterpreterFontPitch::Variable,
    };
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged source"),
        document_modified: true,
        editor_font: initial.clone(),
        ..Window::default()
    };
    let mut cancel = FontDialog {
        result: Ok(None),
        seeds: Vec::new(),
    };

    let cancel_result = window.set_editor_font(&mut cancel);

    assert_eq!(cancel_result, Ok(()));
    assert_eq!(cancel.seeds.as_slice(), std::slice::from_ref(&initial));
    assert_eq!(window.editor_font, initial);

    let mut accept = FontDialog {
        result: Ok(Some(selected.clone())),
        seeds: Vec::new(),
    };
    let accept_result = window.set_editor_font(&mut accept);

    assert_eq!(accept_result, Ok(()));
    assert_eq!(accept.seeds, [InterpreterEditorFont::default()]);
    assert_eq!(window.editor_font, selected);
    assert_eq!(window.program.text(), "unchanged source\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());

    let mut repeat = FontDialog {
        result: Ok(None),
        seeds: Vec::new(),
    };
    window.set_editor_font(&mut repeat).expect("repeat cancel");

    assert_eq!(
        repeat.seeds.as_slice(),
        std::slice::from_ref(&window.editor_font)
    );
}

#[test]
fn fun_017f2be0_opens_popup_two_pixels_below_button_without_style_changes() {
    let presentation = SystemTextPresentation {
        background: SystemTextBackground::Opaque,
        color: 0x0012_3456,
        border: SystemTextBorder::Dotted,
    };
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        system_text_presentation: presentation,
        background_popup_internal_value: 9,
        ..Window::default()
    };
    let mut host = BackgroundPopupHost {
        relative_points: Vec::new(),
        screen_point: iced::Point::new(120.0, 240.0),
        opened_points: Vec::new(),
        conversion_error: None,
        open_error: None,
    };

    let result = window.open_background_popup(24.0, &mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(host.relative_points, [iced::Point::new(0.0, 26.0)]);
    assert_eq!(host.opened_points, [iced::Point::new(120.0, 240.0)]);
    assert_eq!(window.background_popup_position(), Some(host.screen_point));
    assert_eq!(window.background_popup_internal_value, 0);
    assert_eq!(window.system_text_presentation, presentation);
    assert_eq!(window.program.text(), "unchanged\n");
    assert!(window.document_modified);
}

#[test]
fn fun_017f2be0_popup_error_keeps_cleared_internal_state_without_open_position() {
    let mut window = Window {
        background_popup_internal_value: 7,
        background_popup_position: Some(iced::Point::new(1.0, 2.0)),
        ..Window::default()
    };
    let mut host = BackgroundPopupHost {
        relative_points: Vec::new(),
        screen_point: iced::Point::new(50.0, 60.0),
        opened_points: Vec::new(),
        conversion_error: None,
        open_error: Some("open failed"),
    };

    let result = window.open_background_popup(10.0, &mut host);

    assert_eq!(result, Err("open failed"));
    assert_eq!(host.relative_points, [iced::Point::new(0.0, 12.0)]);
    assert_eq!(host.opened_points, [host.screen_point]);
    assert_eq!(window.background_popup_internal_value, 0);
    assert_eq!(window.background_popup_position(), None);
}

#[test]
fn fun_017f2c50_selects_transparent_and_preserves_color_border_and_document() {
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        system_text_presentation: SystemTextPresentation {
            background: SystemTextBackground::Opaque,
            color: 0x00ab_cdef,
            border: SystemTextBorder::Solid,
        },
        ..Window::default()
    };

    window.select_transparent_background();

    assert_eq!(
        window.system_text_presentation,
        SystemTextPresentation {
            background: SystemTextBackground::Transparent,
            color: 0x00ab_cdef,
            border: SystemTextBorder::Solid,
        }
    );
    assert_eq!(window.program.text(), "unchanged\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017f2c90_cancel_keeps_color_but_leaves_opaque_mode_selected() {
    let mut window = Window {
        system_text_presentation: SystemTextPresentation {
            background: SystemTextBackground::Transparent,
            color: 0x0012_3456,
            border: SystemTextBorder::Dotted,
        },
        document_modified: true,
        ..Window::default()
    };
    let mut dialog = ColorDialog {
        seeds: Vec::new(),
        result: Ok(None),
    };

    let result = window.select_opaque_background(&mut dialog);

    assert_eq!(result, Ok(()));
    assert_eq!(dialog.seeds, [0x0012_3456]);
    assert_eq!(
        window.system_text_presentation.background,
        SystemTextBackground::Opaque
    );
    assert_eq!(window.system_text_presentation.color, 0x0012_3456);
    assert_eq!(
        window.system_text_presentation.border,
        SystemTextBorder::Dotted
    );
    assert!(window.document_modified);
}

#[test]
fn fun_017f2c90_accept_replaces_color_and_error_keeps_prior_color() {
    let mut window = Window::default();
    let mut accept = ColorDialog {
        seeds: Vec::new(),
        result: Ok(Some(0x00ab_cdef)),
    };

    assert_eq!(window.select_opaque_background(&mut accept), Ok(()));
    assert_eq!(window.system_text_presentation.color, 0x00ab_cdef);

    window.select_transparent_background();
    let mut error = ColorDialog {
        seeds: Vec::new(),
        result: Err("dialog failed"),
    };
    assert_eq!(
        window.select_opaque_background(&mut error),
        Err("dialog failed")
    );
    assert_eq!(
        window.system_text_presentation.background,
        SystemTextBackground::Opaque
    );
    assert_eq!(window.system_text_presentation.color, 0x00ab_cdef);
    assert_eq!(error.seeds, [0x00ab_cdef]);
}

#[test]
fn fun_017f2d20_selects_no_border_and_preserves_background_and_document() {
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        system_text_presentation: SystemTextPresentation {
            background: SystemTextBackground::Opaque,
            color: 0x0065_4321,
            border: SystemTextBorder::Dotted,
        },
        ..Window::default()
    };

    window.select_no_border();

    assert_eq!(
        window.system_text_presentation,
        SystemTextPresentation {
            background: SystemTextBackground::Opaque,
            color: 0x0065_4321,
            border: SystemTextBorder::None,
        }
    );
    assert_eq!(window.program.text(), "unchanged\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017f2d60_selects_solid_border_without_other_state_changes() {
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        system_text_presentation: SystemTextPresentation {
            background: SystemTextBackground::Transparent,
            color: 0x0001_0203,
            border: SystemTextBorder::Dotted,
        },
        ..Window::default()
    };

    window.select_solid_border();

    assert_eq!(
        window.system_text_presentation,
        SystemTextPresentation {
            background: SystemTextBackground::Transparent,
            color: 0x0001_0203,
            border: SystemTextBorder::Solid,
        }
    );
    assert_eq!(window.program.text(), "unchanged\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017f2da0_selects_dotted_border_without_other_state_changes() {
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        system_text_presentation: SystemTextPresentation {
            background: SystemTextBackground::Opaque,
            color: 0x0004_0506,
            border: SystemTextBorder::Solid,
        },
        ..Window::default()
    };

    window.select_dotted_border();

    assert_eq!(
        window.system_text_presentation,
        SystemTextPresentation {
            background: SystemTextBackground::Opaque,
            color: 0x0004_0506,
            border: SystemTextBorder::Dotted,
        }
    );
    assert_eq!(window.program.text(), "unchanged\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017f2de0_loads_complete_system_text_presentation_only() {
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        system_text_presentation: SystemTextPresentation {
            background: SystemTextBackground::Transparent,
            color: 0x00ff_ffff,
            border: SystemTextBorder::None,
        },
        ..Window::default()
    };
    let presentation = SystemTextPresentation {
        background: SystemTextBackground::Opaque,
        color: 0x0007_0809,
        border: SystemTextBorder::Dotted,
    };

    window.load_system_text_presentation(presentation);

    assert_eq!(window.system_text_presentation, presentation);
    assert_eq!(window.program.text(), "unchanged\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017f14b0_enables_selection_and_clipboard_edit_commands_on_idle() {
    let mut window = Window {
        program: text_editor::Content::with_text("selected source"),
        document_modified: true,
        ..Window::default()
    };
    window.program.perform(text_editor::Action::SelectAll);
    let text = window.program.text();
    let selection = window.program.selection();
    let mut host = IdleHost {
        clipboard_has_text: true,
        checks: 0,
    };

    window.application_idle(&mut host);

    assert_eq!(
        window.enabled_edit_commands,
        [
            InterpreterEditCommand::Cut,
            InterpreterEditCommand::Copy,
            InterpreterEditCommand::Paste,
            InterpreterEditCommand::Delete,
        ]
    );
    assert_eq!(host.checks, 1);
    assert_eq!(window.program.text(), text);
    assert_eq!(window.program.selection(), selection);
    assert!(window.document_modified);

    window
        .program
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
    host.clipboard_has_text = false;
    window.application_idle(&mut host);

    assert!(window.enabled_edit_commands.is_empty());
    assert_eq!(host.checks, 2);
}

#[test]
fn fun_017f16e0_runs_only_unsuppressed_unshifted_enter_and_refreshes_status() {
    let mut window = Window {
        program: text_editor::Content::with_text("one\ntwo"),
        status: "stale".to_owned(),
        ..Window::default()
    };
    window
        .program
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
    let mut host = KeyUpHost {
        suppressed: false,
        run_calls: 0,
        modes: Vec::new(),
        result: Ok(completed_run(InterpreterCursorPolicy::FinalLine)),
    };

    window
        .editor_key_up(&Key::Named(Named::ArrowLeft), Modifiers::empty(), &mut host)
        .expect("other key");
    window
        .editor_key_up(&Key::Named(Named::Enter), Modifiers::SHIFT, &mut host)
        .expect("shifted Enter");
    host.suppressed = true;
    window
        .editor_key_up(&Key::Named(Named::Enter), Modifiers::empty(), &mut host)
        .expect("suppressed Enter");

    assert_eq!(host.run_calls, 0);
    assert_eq!(
        window.status,
        "Line: 2 Col: 4    Successfully compiled    Editing commands"
    );

    host.suppressed = false;
    window
        .editor_key_up(&Key::Named(Named::Enter), Modifiers::empty(), &mut host)
        .expect("Enter run");

    assert_eq!(host.run_calls, 1);
    assert_eq!(host.modes, [InterpreterRunMode::Normal]);
}

#[test]
fn fun_017f16e0_run_error_stops_before_caret_status_refresh() {
    let mut window = Window {
        status: "old status".to_owned(),
        ..Window::default()
    };
    let mut host = KeyUpHost {
        suppressed: false,
        run_calls: 0,
        modes: Vec::new(),
        result: Err("run failed"),
    };

    let result = window.editor_key_up(&Key::Named(Named::Enter), Modifiers::empty(), &mut host);

    assert_eq!(result, Err("run failed"));
    assert_eq!(host.run_calls, 1);
    assert_eq!(window.status, "old status");
}

#[test]
fn fun_017f0730_releases_resources_in_recovered_order_and_clears_owned_state() {
    let mut window = window_with_symbols(&["pi", "j"]);
    let mut host = LifecycleHost {
        startup: Some(InterpreterStartup {
            localized_caption_template: "Interpreter-<%s>".to_owned(),
            user_examples_directory: std::path::PathBuf::from("C:/User Examples"),
            tina_examples_directory: std::path::PathBuf::from("C:/TINA/Examples"),
            configuration: InterpreterConfiguration::default(),
        }),
        show: InterpreterShowState {
            line_label: "Line:".to_owned(),
            column_label: "Col:".to_owned(),
            execution_status: "Compiled".to_owned(),
            runtime_mode_status: "Editing".to_owned(),
        },
        form_state_keys: Vec::new(),
        show_calls: 0,
        released_resources: Vec::new(),
    };
    window.form_create(&mut host);
    window.symbols = vec![
        InterpreterSymbol {
            name: "pi".to_owned(),
        },
        InterpreterSymbol {
            name: "j".to_owned(),
        },
    ];
    window.parameters = vec!["pi".to_owned(), "j".to_owned()];
    window.symbol_list_text = "pi\nj".to_owned();

    window.form_destroy(&mut host);

    assert_eq!(
        host.released_resources,
        [
            InterpreterResource::OpenDialog,
            InterpreterResource::SaveDialog,
            InterpreterResource::Runtime,
            InterpreterResource::Helper,
            InterpreterResource::SharedSymbolTable,
            InterpreterResource::SymbolList,
            InterpreterResource::ActiveCallback,
        ]
    );
    assert!(window.open_dialog.is_none());
    assert!(window.save_dialog.is_none());
    assert!(window.symbols.is_empty());
    assert!(window.parameters.is_empty());
    assert!(window.symbol_list_text.is_empty());
    assert_eq!(
        window.syntax_highlighting_state,
        super::SyntaxHighlightingState::Inactive
    );
    assert_eq!(
        window.lifecycle_state,
        super::InterpreterLifecycleState::Destroyed
    );
}

#[test]
fn fun_017eef40_cancelled_guard_preserves_all_document_state() {
    let mut window = window_with_symbols(&["old_symbol"]);
    window.program = text_editor::Content::with_text("old program");
    window.parameters = vec!["old_parameter".to_owned()];
    window.interpreter_configuration = InterpreterConfiguration::new(vec![4, 8, 15, 16]);
    window.interpreter_generation = 7;
    window.document_modified = true;
    window.current_file_name = "existing.ipr".to_owned();
    window.caption = "Interpreter-<existing.ipr>".to_owned();
    window.status = "Existing status".to_owned();
    let mut host = NewHost {
        approved: false,
        parameters: vec!["host_parameter".to_owned()],
        approval_inputs: Vec::new(),
    };

    let outcome = window.reset_to_new_document(&mut host);

    assert_eq!(outcome, NewDocumentOutcome::Cancelled);
    assert_eq!(window.program.text(), "old program\n");
    assert_eq!(window.parameters, ["old_parameter"]);
    assert_eq!(window.interpreter_configuration.values(), [4, 8, 15, 16]);
    assert_eq!(window.interpreter_generation, 7);
    assert!(window.document_modified);
    assert_eq!(window.current_file_name, "existing.ipr");
    assert_eq!(window.caption, "Interpreter-<existing.ipr>");
    assert_eq!(window.status, "Existing status");
    assert_eq!(symbol_names(&window), ["old_symbol"]);
    assert_eq!(host.approval_inputs, [true]);
    assert_eq!(host.parameters, ["host_parameter"]);
}

#[test]
fn fun_017ef8c0_forwards_file_new_to_the_shared_coordinator() {
    let mut window = Window {
        program: text_editor::Content::with_text("old program"),
        document_modified: true,
        current_file_name: "old.ipr".to_owned(),
        ..Window::default()
    };
    let mut host = NewHost {
        approved: true,
        parameters: vec!["host_parameter".to_owned()],
        approval_inputs: Vec::new(),
    };

    let outcome = window.new_menu_selected(&mut host);

    assert_eq!(outcome, NewDocumentOutcome::Reset);
    assert_eq!(window.program.text(), "\n");
    assert_eq!(window.current_file_name, "noname.ipr");
    assert_eq!(host.approval_inputs, [true]);
}

#[test]
fn fun_017efd40_forwards_toolbar_new_to_the_shared_coordinator() {
    let mut window = Window {
        program: text_editor::Content::with_text("old program"),
        document_modified: true,
        current_file_name: "old.ipr".to_owned(),
        ..Window::default()
    };
    let mut host = NewHost {
        approved: false,
        parameters: vec!["unused_parameter".to_owned()],
        approval_inputs: Vec::new(),
    };

    let outcome = window.new_toolbar_selected(&mut host);

    assert_eq!(outcome, NewDocumentOutcome::Cancelled);
    assert_eq!(window.program.text(), "old program\n");
    assert!(window.document_modified);
    assert_eq!(window.current_file_name, "old.ipr");
    assert_eq!(host.approval_inputs, [true]);
    assert_eq!(host.parameters, ["unused_parameter"]);
}

#[test]
fn fun_017eef40_resets_session_and_retains_interpreter_configuration() {
    let mut window = window_with_symbols(&["old_symbol"]);
    window.program = text_editor::Content::with_text("old program");
    window.parameters = vec!["old_parameter".to_owned()];
    window.interpreter_configuration = InterpreterConfiguration::new(vec![23, 42]);
    window.interpreter_generation = 7;
    window.document_modified = true;
    window.current_file_name = "existing.ipr".to_owned();
    window.caption = "Interpreter-<existing.ipr>".to_owned();
    window.status = "Failed".to_owned();
    let mut host = NewHost {
        approved: true,
        parameters: vec!["temperature".to_owned()],
        approval_inputs: Vec::new(),
    };

    let outcome = window.reset_to_new_document(&mut host);

    assert_eq!(outcome, NewDocumentOutcome::Reset);
    assert_eq!(window.program.text(), "\n");
    assert!(!window.document_modified);
    assert_eq!(window.interpreter_configuration.values(), [23, 42]);
    assert_eq!(window.interpreter_generation, 8);
    assert_eq!(
        window.parameters,
        ["l_limit", "r_limit", "i_subdiv", "temperature"]
    );
    assert_eq!(
        symbol_names(&window),
        ["l_limit", "r_limit", "i_subdiv", "temperature"]
    );
    assert_eq!(window.current_file_name, "noname.ipr");
    assert_eq!(window.caption, "Interpreter-<noname.ipr>");
    assert_eq!(
        window.status,
        "Line: 1 Col: 1    Successfully compiled    Editing commands"
    );
    assert_eq!(host.approval_inputs, [true]);
    assert!(host.parameters.is_empty());
}

#[test]
fn fun_017ef290_cancel_preserves_document_and_remembered_directory() {
    let mut window = Window {
        program: text_editor::Content::with_text("old program"),
        document_modified: true,
        current_file_name: "old.ipr".to_owned(),
        caption: "Interpreter-<old.ipr>".to_owned(),
        status: "Old status".to_owned(),
        status_detail: "Old detail".to_owned(),
        last_open_directory: Some(std::path::PathBuf::from("C:/old")),
        ..Window::default()
    };
    let mut host = open_host(None);

    let outcome = window.open_document(&mut host);

    assert_eq!(outcome, Ok(OpenDocumentOutcome::Cancelled));
    assert_eq!(window.program.text(), "old program\n");
    assert!(window.document_modified);
    assert_eq!(window.current_file_name, "old.ipr");
    assert_eq!(window.caption, "Interpreter-<old.ipr>");
    assert_eq!(window.status, "Old status");
    assert_eq!(window.status_detail, "Old detail");
    assert_eq!(
        window.last_open_directory,
        Some(std::path::PathBuf::from("C:/old"))
    );
    assert_eq!(
        host.initial_directories,
        [Some(std::path::PathBuf::from("C:/old"))]
    );
    assert!(host.loaded_paths.is_empty());
}

#[test]
fn fun_017ef8d0_forwards_open_without_a_modified_document_guard() {
    let mut window = Window {
        program: text_editor::Content::with_text("unsaved program"),
        document_modified: true,
        ..Window::default()
    };
    let mut host = open_host(None);

    let outcome = window.open_menu_selected(&mut host);

    assert_eq!(outcome, Ok(OpenDocumentOutcome::Cancelled));
    assert_eq!(window.program.text(), "unsaved program\n");
    assert!(window.document_modified);
    assert_eq!(host.initial_directories, [None]);
}

#[test]
fn fun_017efd50_forwards_toolbar_open_without_a_modified_document_guard() {
    let mut window = Window {
        program: text_editor::Content::with_text("unsaved toolbar program"),
        document_modified: true,
        last_open_directory: Some(std::path::PathBuf::from("C:/remembered")),
        ..Window::default()
    };
    let mut host = open_host(None);

    let outcome = window.open_toolbar_selected(&mut host);

    assert_eq!(outcome, Ok(OpenDocumentOutcome::Cancelled));
    assert_eq!(window.program.text(), "unsaved toolbar program\n");
    assert!(window.document_modified);
    assert_eq!(
        host.initial_directories,
        [Some(std::path::PathBuf::from("C:/remembered"))]
    );
    assert!(host.loaded_paths.is_empty());
}

#[test]
fn fun_017ef900_requests_close_without_direct_document_mutation() {
    let window = Window {
        program: text_editor::Content::with_text("unsaved program"),
        document_modified: true,
        current_file_name: "unsaved.ipr".to_owned(),
        caption: "Interpreter-<unsaved.ipr>".to_owned(),
        ..Window::default()
    };

    let _close_task = window.close_menu_selected(window::Id::unique());

    assert_eq!(window.program.text(), "unsaved program\n");
    assert!(window.document_modified);
    assert_eq!(window.current_file_name, "unsaved.ipr");
    assert_eq!(window.caption, "Interpreter-<unsaved.ipr>");
}

#[test]
fn fun_017ef910_undo_restores_text_caret_and_clean_state() {
    let mut window = Window::default();
    window.update(Message::Edit(text_editor::Action::Edit(
        text_editor::Edit::Insert('x'),
    )));
    assert_eq!(window.program.text(), "x\n");
    assert!(window.document_modified);

    window.undo_menu_selected();

    assert_eq!(window.program.text(), "\n");
    assert_eq!(window.program.cursor_position(), (0, 0));
    assert!(!window.document_modified);
    assert_eq!(window.redo_history.len(), 1);
}

#[test]
fn fun_017ef910_is_a_no_op_for_an_empty_history() {
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        ..Window::default()
    };

    window.undo_menu_selected();

    assert_eq!(window.program.text(), "unchanged\n");
    assert!(window.document_modified);
    assert!(window.redo_history.is_empty());
}

#[test]
fn fun_017ef910_is_a_no_op_when_the_editor_is_read_only() {
    let mut window = Window::default();
    window.update(Message::Edit(text_editor::Action::Edit(
        text_editor::Edit::Insert('x'),
    )));
    window.editor_read_only = true;

    window.undo_menu_selected();

    assert_eq!(window.program.text(), "x\n");
    assert!(window.document_modified);
    assert_eq!(window.undo_history.len(), 1);
    assert!(window.redo_history.is_empty());
}

#[test]
fn fun_017ef930_discards_the_accepted_dialog_value() {
    let window = Window::default();
    let keep_cursor_position = false;
    let mut host = OptionsHost {
        initialized_values: Vec::new(),
        accepted_values: Vec::new(),
        result: Ok(()),
    };

    let result = window.options_menu_selected(keep_cursor_position, &mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(host.initialized_values, [false]);
    assert_eq!(host.accepted_values, [true]);
    assert!(!keep_cursor_position);
}

#[test]
fn fun_017ef930_propagates_a_modal_host_error() {
    let window = Window::default();
    let mut host = OptionsHost {
        initialized_values: Vec::new(),
        accepted_values: Vec::new(),
        result: Err("modal failed"),
    };

    let result = window.options_menu_selected(true, &mut host);

    assert_eq!(result, Err("modal failed"));
    assert_eq!(host.initialized_values, [true]);
    assert_eq!(host.accepted_values, [true]);
}

#[test]
fn fun_017ef980_cuts_the_selection_as_one_undoable_edit() {
    let mut window = Window {
        program: text_editor::Content::with_text("selected text"),
        ..Window::default()
    };
    window.program.perform(text_editor::Action::SelectAll);

    let _clipboard_task = window.cut_menu_selected();

    assert_eq!(window.program.text(), "\n");
    assert!(window.document_modified);
    assert_eq!(window.undo_history.len(), 1);

    window.undo_menu_selected();

    assert_eq!(window.program.text(), "selected text\n");
    assert!(!window.document_modified);
}

#[test]
fn fun_017ef980_is_a_no_op_for_read_only_or_empty_selection() {
    let mut window = Window {
        program: text_editor::Content::with_text("protected"),
        editor_read_only: true,
        ..Window::default()
    };
    window.program.perform(text_editor::Action::SelectAll);

    let _read_only_task = window.cut_menu_selected();

    assert_eq!(window.program.text(), "protected\n");
    assert!(!window.document_modified);
    assert!(window.undo_history.is_empty());

    window.editor_read_only = false;
    window
        .program
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
    let _empty_selection_task = window.cut_menu_selected();

    assert_eq!(window.program.text(), "protected\n");
    assert!(!window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017ef9a0_copies_a_read_only_selection_without_editor_changes() {
    let mut window = Window {
        program: text_editor::Content::with_text("copy me"),
        editor_read_only: true,
        document_modified: true,
        ..Window::default()
    };
    window.program.perform(text_editor::Action::SelectAll);
    let cursor = window.program.cursor_position();
    let selection = window.program.selection();

    let _clipboard_task = window.copy_menu_selected();

    assert_eq!(window.program.text(), "copy me\n");
    assert_eq!(window.program.cursor_position(), cursor);
    assert_eq!(window.program.selection(), selection);
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
    assert!(window.redo_history.is_empty());
}

#[test]
fn fun_017ef9a0_is_a_no_op_for_an_empty_selection() {
    let window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        ..Window::default()
    };

    let _empty_task = window.copy_menu_selected();

    assert_eq!(window.program.text(), "unchanged\n");
    assert_eq!(window.program.cursor_position(), (0, 0));
    assert_eq!(window.program.selection(), None);
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
    assert!(window.redo_history.is_empty());
}

#[test]
fn fun_017ef9c0_applies_interpreter_paste_as_one_undoable_edit() {
    let mut window = Window {
        program: text_editor::Content::with_text("old text"),
        ..Window::default()
    };
    window.program.perform(text_editor::Action::SelectAll);

    window.update(Message::PasteText(Some("new text".to_owned())));

    assert_eq!(window.program.text(), "new text\n");
    assert!(window.document_modified);
    assert_eq!(window.undo_history.len(), 1);

    window.undo_menu_selected();

    assert_eq!(window.program.text(), "old text\n");
    assert!(!window.document_modified);
}

#[test]
fn fun_017ef9c0_forwards_other_focus_without_interpreter_changes() {
    let window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        ..Window::default()
    };
    let mut host = PasteHost::default();

    let _forward_task = window.paste_menu_selected(PasteFocus::OtherNativeWindow, &mut host);

    assert_eq!(host.forwarded, 1);
    assert_eq!(window.program.text(), "unchanged\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017ef9c0_rejects_missing_text_and_read_only_interpreter_paste() {
    let mut window = Window {
        program: text_editor::Content::with_text("protected"),
        editor_read_only: true,
        ..Window::default()
    };
    let mut host = PasteHost::default();

    let _read_only_task = window.paste_menu_selected(PasteFocus::InterpreterForm, &mut host);
    window.update(Message::PasteText(Some("ignored".to_owned())));
    window.editor_read_only = false;
    window.update(Message::PasteText(None));

    assert_eq!(host.forwarded, 0);
    assert_eq!(window.program.text(), "protected\n");
    assert!(!window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017efa10_deletes_the_selection_as_one_undoable_edit() {
    let mut window = Window {
        program: text_editor::Content::with_text("delete me"),
        editor_read_only: true,
        ..Window::default()
    };
    window.program.perform(text_editor::Action::SelectAll);

    window.delete_menu_selected();

    assert_eq!(window.program.text(), "\n");
    assert!(window.document_modified);
    assert_eq!(window.undo_history.len(), 1);

    window.editor_read_only = false;
    window.undo_menu_selected();

    assert_eq!(window.program.text(), "delete me\n");
    assert!(!window.document_modified);
}

#[test]
fn fun_017efa10_empty_selection_changes_no_text_or_history() {
    let mut window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        ..Window::default()
    };

    window.delete_menu_selected();

    assert_eq!(window.program.text(), "unchanged\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
    assert!(window.redo_history.is_empty());
}

#[test]
fn fun_017efa30_selects_the_complete_read_only_editor_without_mutation() {
    let mut window = Window {
        program: text_editor::Content::with_text("all text"),
        editor_read_only: true,
        document_modified: true,
        ..Window::default()
    };

    window.select_all_menu_selected();

    assert_eq!(window.program.selection().as_deref(), Some("all text"));
    assert_eq!(window.program.cursor_position(), (0, 8));
    assert_eq!(window.program.text(), "all text\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
    assert!(window.redo_history.is_empty());
}

#[test]
fn fun_017efa30_empty_editor_keeps_an_empty_selection_at_the_start() {
    let mut window = Window::default();

    window.select_all_menu_selected();

    assert_eq!(window.program.selection(), None);
    assert_eq!(window.program.cursor_position(), (0, 0));
    assert_eq!(window.program.text(), "\n");
    assert!(!window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017efa50_enables_search_again_before_opening_find() {
    let mut window = Window {
        program: text_editor::Content::with_text("find target"),
        ..Window::default()
    };
    let mut host = FindHost {
        observed_text: Vec::new(),
        find_calls: 0,
        replace_calls: 0,
        search_again_calls: 0,
        result: Ok(()),
    };

    let result = window.find_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert!(window.search_again_enabled);
    assert_eq!(host.observed_text, ["find target\n"]);
    assert_eq!(host.find_calls, 1);
    assert_eq!(host.replace_calls, 0);
    assert_eq!(host.search_again_calls, 0);
    assert_eq!(window.program.text(), "find target\n");
    assert!(!window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017efa50_keeps_search_again_enabled_when_find_fails() {
    let mut window = Window::default();
    let mut host = FindHost {
        observed_text: Vec::new(),
        find_calls: 0,
        replace_calls: 0,
        search_again_calls: 0,
        result: Err("search failed"),
    };

    let result = window.find_menu_selected(&mut host);

    assert_eq!(result, Err("search failed"));
    assert!(window.search_again_enabled);
    assert_eq!(host.observed_text, ["\n"]);
}

#[test]
fn fun_017efa80_opens_replace_without_enabling_search_again() {
    let mut window = Window {
        program: text_editor::Content::with_text("replace target"),
        ..Window::default()
    };
    let mut host = FindHost {
        observed_text: Vec::new(),
        find_calls: 0,
        replace_calls: 0,
        search_again_calls: 0,
        result: Ok(()),
    };

    let result = window.replace_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert!(!window.search_again_enabled);
    assert_eq!(host.observed_text, ["replace target\n"]);
    assert_eq!(host.find_calls, 0);
    assert_eq!(host.replace_calls, 1);
    assert_eq!(host.search_again_calls, 0);
    assert_eq!(window.program.text(), "replace target\n");
    assert!(!window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017efa90_repeats_forward_find_without_dialog_state_changes() {
    let mut window = Window {
        program: text_editor::Content::with_text("repeat target"),
        search_again_enabled: true,
        document_modified: true,
        ..Window::default()
    };
    let mut host = FindHost {
        observed_text: Vec::new(),
        find_calls: 0,
        replace_calls: 0,
        search_again_calls: 0,
        result: Ok(()),
    };

    let result = window.search_again_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(host.observed_text, ["repeat target\n"]);
    assert_eq!(host.find_calls, 0);
    assert_eq!(host.replace_calls, 0);
    assert_eq!(host.search_again_calls, 1);
    assert!(window.search_again_enabled);
    assert_eq!(window.program.text(), "repeat target\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017f2f00_cancel_preserves_retained_state_and_skips_search() {
    let retained = InterpreterSearchValues {
        search_text: "retained".to_owned(),
        replacement_text: "replacement".to_owned(),
        direction: InterpreterSearchDirection::Backward,
        case_matching: InterpreterCaseMatching::Sensitive,
        ..InterpreterSearchValues::default()
    };
    let mut coordinator = InterpreterSearchCoordinator {
        retained: retained.clone(),
        preload_from_editor: true,
    };
    let mut program = text_editor::Content::with_text("editor text");
    let mut host = SearchDialogHost {
        dialog_result: Some(Ok(InterpreterSearchDialogResult::Cancelled)),
        execute_result: Ok(()),
        observed_modes: Vec::new(),
        observed_initial: Vec::new(),
        observed_programs: Vec::new(),
        observed_preload: Vec::new(),
        executed: Vec::new(),
    };

    let result =
        coordinator.coordinate_search_dialog(InterpreterSearchMode::Find, &mut program, &mut host);

    assert_eq!(result, Ok(InterpreterSearchOutcome::Cancelled));
    assert_eq!(coordinator.retained(), &retained);
    assert_eq!(host.observed_modes, [InterpreterSearchMode::Find]);
    assert_eq!(host.observed_initial, [retained]);
    assert_eq!(host.observed_programs, ["editor text\n"]);
    assert_eq!(host.observed_preload, [true]);
    assert!(host.executed.is_empty());
}

#[test]
fn fun_017f2f00_accepts_find_state_limits_history_and_starts_search() {
    let mut coordinator = InterpreterSearchCoordinator {
        retained: InterpreterSearchValues {
            replacement_text: "keep replacement".to_owned(),
            replacement_history: vec!["keep history".to_owned()],
            ..InterpreterSearchValues::default()
        },
        preload_from_editor: false,
    };
    let mut program = text_editor::Content::with_text("find target");
    let accepted = InterpreterSearchValues {
        search_text: "target".to_owned(),
        replacement_text: "ignore replacement".to_owned(),
        search_history: (0..12).map(|index| format!("term {index}")).collect(),
        replacement_history: vec!["ignore history".to_owned()],
        direction: InterpreterSearchDirection::Backward,
        case_matching: InterpreterCaseMatching::Sensitive,
        word_matching: InterpreterWordMatching::Whole,
        origin: InterpreterSearchOrigin::EntireScope,
        selection: InterpreterSearchSelection::SelectionOnly,
    };
    let mut host = SearchDialogHost {
        dialog_result: Some(Ok(InterpreterSearchDialogResult::Accepted(accepted))),
        execute_result: Ok(()),
        observed_modes: Vec::new(),
        observed_initial: Vec::new(),
        observed_programs: Vec::new(),
        observed_preload: Vec::new(),
        executed: Vec::new(),
    };

    let result =
        coordinator.coordinate_search_dialog(InterpreterSearchMode::Find, &mut program, &mut host);

    assert_eq!(result, Ok(InterpreterSearchOutcome::Searched));
    assert_eq!(host.executed.len(), 1);
    assert_eq!(host.executed[0].mode, InterpreterSearchMode::Find);
    assert_eq!(host.executed[0].values.search_text, "target");
    assert_eq!(
        host.executed[0].values.origin,
        InterpreterSearchOrigin::EntireScope
    );
    assert_eq!(coordinator.retained().search_history.len(), 10);
    assert_eq!(coordinator.retained().replacement_text, "keep replacement");
    assert_eq!(coordinator.retained().replacement_history, ["keep history"]);
    assert_eq!(
        coordinator.retained().origin,
        InterpreterSearchOrigin::Caret
    );
}

#[test]
fn fun_017f2f00_retains_empty_replace_values_without_execution() {
    let mut coordinator = InterpreterSearchCoordinator::default();
    let mut program = text_editor::Content::with_text("unchanged");
    let accepted = InterpreterSearchValues {
        replacement_text: "replacement".to_owned(),
        replacement_history: (0..12).map(|index| format!("value {index}")).collect(),
        ..InterpreterSearchValues::default()
    };
    let mut host = SearchDialogHost {
        dialog_result: Some(Ok(InterpreterSearchDialogResult::Accepted(accepted))),
        execute_result: Ok(()),
        observed_modes: Vec::new(),
        observed_initial: Vec::new(),
        observed_programs: Vec::new(),
        observed_preload: Vec::new(),
        executed: Vec::new(),
    };

    let result = coordinator.coordinate_search_dialog(
        InterpreterSearchMode::Replace,
        &mut program,
        &mut host,
    );

    assert_eq!(result, Ok(InterpreterSearchOutcome::AcceptedEmpty));
    assert_eq!(coordinator.retained().replacement_text, "replacement");
    assert_eq!(coordinator.retained().replacement_history.len(), 10);
    assert!(host.executed.is_empty());
    assert_eq!(program.text(), "unchanged\n");
}

#[test]
fn fun_017f2f00_keeps_accepted_state_when_search_fails() {
    let mut coordinator = InterpreterSearchCoordinator::default();
    let mut program = text_editor::Content::with_text("unchanged");
    let accepted = InterpreterSearchValues {
        search_text: "needle".to_owned(),
        direction: InterpreterSearchDirection::Backward,
        ..InterpreterSearchValues::default()
    };
    let mut host = SearchDialogHost {
        dialog_result: Some(Ok(InterpreterSearchDialogResult::Accepted(accepted))),
        execute_result: Err("search failed"),
        observed_modes: Vec::new(),
        observed_initial: Vec::new(),
        observed_programs: Vec::new(),
        observed_preload: Vec::new(),
        executed: Vec::new(),
    };

    let result =
        coordinator.coordinate_search_dialog(InterpreterSearchMode::Find, &mut program, &mut host);

    assert_eq!(result, Err("search failed"));
    assert_eq!(coordinator.retained().search_text, "needle");
    assert_eq!(
        coordinator.retained().direction,
        InterpreterSearchDirection::Backward
    );
    assert_eq!(
        coordinator.retained().origin,
        InterpreterSearchOrigin::EntireScope
    );
    assert_eq!(host.executed.len(), 1);
}

#[test]
fn fun_017f32c0_no_forward_match_notifies_and_collapses_at_selection_end() {
    let mut program = text_editor::Content::with_text("selected");
    program.perform(text_editor::Action::SelectAll);
    let request = InterpreterSearchRequest {
        mode: InterpreterSearchMode::Find,
        values: InterpreterSearchValues {
            search_text: "missing".to_owned(),
            case_matching: InterpreterCaseMatching::Sensitive,
            word_matching: InterpreterWordMatching::Whole,
            origin: InterpreterSearchOrigin::Caret,
            selection: InterpreterSearchSelection::SelectionOnly,
            ..InterpreterSearchValues::default()
        },
    };
    let mut host = EditorSearchHost {
        result: Ok(0),
        requests: Vec::new(),
        notifications: 0,
    };

    let result = execute_interpreter_search(&mut program, &request, &mut host);

    assert_eq!(result, Ok(InterpreterSearchExecution::NoMatch));
    assert_eq!(host.requests, [request]);
    assert_eq!(host.notifications, 1);
    assert_eq!(program.selection(), None);
    assert_eq!(program.cursor_position(), (0, 8));
    assert_eq!(program.text(), "selected\n");
}

#[test]
fn fun_017f32c0_no_backward_match_collapses_at_selection_beginning() {
    let mut program = text_editor::Content::with_text("selected");
    program.perform(text_editor::Action::SelectAll);
    let request = InterpreterSearchRequest {
        mode: InterpreterSearchMode::Replace,
        values: InterpreterSearchValues {
            search_text: "missing".to_owned(),
            replacement_text: "replacement".to_owned(),
            direction: InterpreterSearchDirection::Backward,
            ..InterpreterSearchValues::default()
        },
    };
    let mut host = EditorSearchHost {
        result: Ok(0),
        requests: Vec::new(),
        notifications: 0,
    };

    let result = execute_interpreter_search(&mut program, &request, &mut host);

    assert_eq!(result, Ok(InterpreterSearchExecution::NoMatch));
    assert_eq!(host.requests, [request]);
    assert_eq!(host.notifications, 1);
    assert_eq!(program.selection(), None);
    assert_eq!(program.cursor_position(), (0, 0));
}

#[test]
fn fun_017f32c0_match_preserves_engine_selection_without_notification() {
    let mut program = text_editor::Content::with_text("matched");
    program.perform(text_editor::Action::SelectAll);
    let selection = program.selection();
    let cursor = program.cursor_position();
    let request = InterpreterSearchRequest {
        mode: InterpreterSearchMode::Find,
        values: InterpreterSearchValues {
            search_text: "matched".to_owned(),
            ..InterpreterSearchValues::default()
        },
    };
    let mut host = EditorSearchHost {
        result: Ok(2),
        requests: Vec::new(),
        notifications: 0,
    };

    let result = execute_interpreter_search(&mut program, &request, &mut host);

    assert_eq!(result, Ok(InterpreterSearchExecution::Matches(2)));
    assert_eq!(host.notifications, 0);
    assert_eq!(program.selection(), selection);
    assert_eq!(program.cursor_position(), cursor);
}

#[test]
fn fun_017f32c0_search_error_has_no_local_recovery() {
    let mut program = text_editor::Content::with_text("unchanged");
    program.perform(text_editor::Action::SelectAll);
    let selection = program.selection();
    let request = InterpreterSearchRequest {
        mode: InterpreterSearchMode::Find,
        values: InterpreterSearchValues {
            search_text: "needle".to_owned(),
            ..InterpreterSearchValues::default()
        },
    };
    let mut host = EditorSearchHost {
        result: Err("engine missing"),
        requests: Vec::new(),
        notifications: 0,
    };

    let result = execute_interpreter_search(&mut program, &request, &mut host);

    assert_eq!(result, Err("engine missing"));
    assert_eq!(host.notifications, 0);
    assert_eq!(program.selection(), selection);
}

#[test]
fn fun_017efab0_applies_dialog_commit_renames_symbol_and_rebuilds_text() {
    let mut window = window_with_symbols(&["pi", "i", "answer"]);
    window
        .interpreter_configuration
        .numerical
        .numerical
        .imaginary = ImaginarySymbol::I;
    window.symbol_list_text = "stale".to_owned();
    let mut host = NumericalHost {
        messages: vec![
            NumericalFormatMessage::ImaginarySelected(ImaginarySymbol::J),
            NumericalFormatMessage::AllowComponentValuesChanged(true),
            NumericalFormatMessage::Accept,
        ],
        initial_imaginary: Vec::new(),
        result: Ok(()),
    };

    let result = window.numerical_format_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(host.initial_imaginary, [ImaginarySymbol::I]);
    assert_eq!(
        window
            .interpreter_configuration
            .numerical()
            .numerical
            .imaginary,
        ImaginarySymbol::J
    );
    assert!(window.component_value_permission.is_allowed());
    assert_eq!(symbol_names(&window), ["pi", "j", "answer"]);
    assert_eq!(window.symbol_list_text, "pi\nj\nanswer");
}

#[test]
fn fun_017efab0_cancel_keeps_settings_and_still_rebuilds_symbol_text() {
    let mut window = window_with_symbols(&["pi", "j"]);
    window.symbol_list_text = "stale".to_owned();
    let initial = window.interpreter_configuration.numerical();
    let mut host = NumericalHost {
        messages: vec![NumericalFormatMessage::Cancel],
        initial_imaginary: Vec::new(),
        result: Ok(()),
    };

    let result = window.numerical_format_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(window.interpreter_configuration.numerical(), initial);
    assert!(!window.component_value_permission.is_allowed());
    assert_eq!(symbol_names(&window), ["pi", "j"]);
    assert_eq!(window.symbol_list_text, "pi\nj");
}

#[test]
fn fun_017efab0_modal_error_skips_apply_and_symbol_refresh() {
    let mut window = window_with_symbols(&["i"]);
    window
        .interpreter_configuration
        .numerical
        .numerical
        .imaginary = ImaginarySymbol::I;
    window.symbol_list_text = "stale".to_owned();
    let initial = window.interpreter_configuration.numerical();
    let mut host = NumericalHost {
        messages: Vec::new(),
        initial_imaginary: Vec::new(),
        result: Err("modal failed"),
    };

    let result = window.numerical_format_menu_selected(&mut host);

    assert_eq!(result, Err("modal failed"));
    assert_eq!(window.interpreter_configuration.numerical(), initial);
    assert_eq!(symbol_names(&window), ["i"]);
    assert_eq!(window.symbol_list_text, "stale");
}

#[test]
fn fun_017efb70_applies_validated_preferences_without_dirtying_source() {
    let mut window = Window::default();
    window.interpreter_configuration.drawing = DrawingOwner {
        active_type: 2,
        preferences: DrawingPreferences {
            drawing_type: 2,
            parameter_name: "frequency".to_owned(),
            ..DrawingPreferences::default()
        },
    };
    let mut host = DrawingHost {
        messages: vec![
            DrawingMessage::TextChanged(
                DrawingEditField::ParameterName,
                "new frequency".to_owned(),
            ),
            DrawingMessage::Accept,
        ],
        result: Ok(()),
    };

    let result = window.drawing_preferences_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(
        window
            .interpreter_configuration
            .drawing()
            .preferences
            .parameter_name,
        "new frequency"
    );
    assert!(!window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017efb70_cancel_keeps_preferences_but_retains_default_type_side_effect() {
    let mut window = Window::default();
    let initial_preferences = DrawingPreferences {
        drawing_type: 2,
        parameter_name: "frequency".to_owned(),
        ..DrawingPreferences::default()
    };
    window.interpreter_configuration.drawing = DrawingOwner {
        active_type: 2,
        preferences: initial_preferences.clone(),
    };
    let mut host = DrawingHost {
        messages: vec![DrawingMessage::ResetDefaults, DrawingMessage::Cancel],
        result: Ok(()),
    };

    let result = window.drawing_preferences_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(window.interpreter_configuration.drawing().active_type, 0);
    assert_eq!(
        window.interpreter_configuration.drawing().preferences,
        initial_preferences
    );
    assert!(!window.document_modified);
}

#[test]
fn fun_017efb70_keeps_completed_dialog_side_effect_before_error() {
    let mut window = Window::default();
    window.interpreter_configuration.drawing.active_type = 2;
    let initial_preferences = window.interpreter_configuration.drawing.preferences.clone();
    let mut host = DrawingHost {
        messages: vec![DrawingMessage::ResetDefaults],
        result: Err("modal failed"),
    };

    let result = window.drawing_preferences_menu_selected(&mut host);

    assert_eq!(result, Err("modal failed"));
    assert_eq!(window.interpreter_configuration.drawing().active_type, 0);
    assert_eq!(
        window.interpreter_configuration.drawing().preferences,
        initial_preferences
    );
}

#[test]
fn fun_017efbc0_first_open_creates_binds_copies_and_shows_the_viewer() {
    let mut window = Window {
        interpreter_generation: 7,
        symbol_list_text: "pi\nj\nanswer".to_owned(),
        ..Window::default()
    };
    let mut host = SymbolHost {
        exists: false,
        create_calls: 0,
        fallback_calls: 0,
        bindings: Vec::new(),
        show_calls: 0,
        create_result: Ok(()),
        fallback_result: Ok("empty".to_owned()),
        bind_result: Ok(()),
        show_result: Ok(()),
    };

    let result = window.symbol_table_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert!(host.exists);
    assert_eq!(host.create_calls, 1);
    assert_eq!(host.fallback_calls, 0);
    assert_eq!(host.bindings, [(7, "pi\nj\nanswer".to_owned())]);
    assert_eq!(host.show_calls, 1);
    assert!(!window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017efbc0_repeat_open_only_shows_the_existing_viewer() {
    let mut window = Window {
        interpreter_generation: 8,
        symbol_list_text: "new runtime text".to_owned(),
        ..Window::default()
    };
    let mut host = SymbolHost {
        exists: true,
        create_calls: 0,
        fallback_calls: 0,
        bindings: Vec::new(),
        show_calls: 0,
        create_result: Ok(()),
        fallback_result: Ok("empty".to_owned()),
        bind_result: Ok(()),
        show_result: Ok(()),
    };

    let result = window.symbol_table_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(host.create_calls, 0);
    assert_eq!(host.fallback_calls, 0);
    assert!(host.bindings.is_empty());
    assert_eq!(host.show_calls, 1);
}

#[test]
fn fun_017efbc0_empty_display_list_adds_localized_fallback_before_binding() {
    let mut window = Window {
        interpreter_generation: 9,
        ..Window::default()
    };
    let mut host = SymbolHost {
        exists: false,
        create_calls: 0,
        fallback_calls: 0,
        bindings: Vec::new(),
        show_calls: 0,
        create_result: Ok(()),
        fallback_result: Ok("No symbols available".to_owned()),
        bind_result: Ok(()),
        show_result: Ok(()),
    };

    let result = window.symbol_table_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(window.symbol_list_text, "No symbols available");
    assert_eq!(host.fallback_calls, 1);
    assert_eq!(host.bindings, [(9, "No symbols available".to_owned())]);
    assert_eq!(host.show_calls, 1);
}

#[test]
fn fun_017efbc0_binding_error_keeps_registered_viewer_and_fallback() {
    let mut window = Window {
        interpreter_generation: 10,
        ..Window::default()
    };
    let mut host = SymbolHost {
        exists: false,
        create_calls: 0,
        fallback_calls: 0,
        bindings: Vec::new(),
        show_calls: 0,
        create_result: Ok(()),
        fallback_result: Ok("No symbols".to_owned()),
        bind_result: Err("binding failed"),
        show_result: Ok(()),
    };

    let result = window.symbol_table_menu_selected(&mut host);

    assert_eq!(result, Err("binding failed"));
    assert!(host.exists);
    assert_eq!(window.symbol_list_text, "No symbols");
    assert_eq!(host.show_calls, 0);

    host.bind_result = Ok(());
    let repeat_result = window.symbol_table_menu_selected(&mut host);

    assert_eq!(repeat_result, Ok(()));
    assert_eq!(host.create_calls, 1);
    assert_eq!(host.fallback_calls, 1);
    assert_eq!(host.bindings.len(), 1);
    assert_eq!(host.show_calls, 1);
}

#[test]
fn fun_017f17c0_reports_each_handled_engine_failure_and_runs_cleanup() {
    for outcome in [
        InterpreterRunOutcome::FirstParserFailed("first parser error".to_owned()),
        InterpreterRunOutcome::SecondParserFailed("second parser error".to_owned()),
        InterpreterRunOutcome::RuntimeFailed("runtime error".to_owned()),
    ] {
        let expected_diagnostic = match &outcome {
            InterpreterRunOutcome::FirstParserFailed(diagnostic)
            | InterpreterRunOutcome::SecondParserFailed(diagnostic)
            | InterpreterRunOutcome::RuntimeFailed(diagnostic) => diagnostic.clone(),
            InterpreterRunOutcome::Completed | InterpreterRunOutcome::Cancelled => {
                unreachable!("the test contains only failure outcomes")
            }
        };
        let mut window = Window {
            program: text_editor::Content::with_text("first line\nsecond line"),
            document_modified: true,
            interpreter_configuration: InterpreterConfiguration::new(vec![4, 8, 15, 16]),
            ..Window::default()
        };
        window
            .program
            .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
        let mut host = RunHost {
            observed_modes: Vec::new(),
            observed_source: Vec::new(),
            observed_configurations: Vec::new(),
            observed_saved_lines: Vec::new(),
            result: Ok(InterpreterRunReport {
                outcome,
                cursor_policy: InterpreterCursorPolicy::SavedLine,
            }),
        };

        let result = window.compile_and_execute(&mut host, InterpreterRunMode::Normal);

        assert_eq!(result, Ok(()));
        assert_eq!(host.observed_source, ["first line\nsecond line\n"]);
        assert_eq!(host.observed_configurations[0].values(), [4, 8, 15, 16]);
        assert_eq!(host.observed_saved_lines, [1]);
        assert_eq!(window.program.cursor_position(), (1, 0));
        assert!(window.status.contains(&expected_diagnostic));
        assert!(!window.progress_timer_enabled());
        assert!(!window.progress_feedback_enabled());
        assert!(window.document_modified);
    }
}

#[test]
fn fun_017f17c0_cooperative_cancel_uses_the_handled_success_cleanup_path() {
    let mut window = Window {
        program: text_editor::Content::with_text("first line\nsecond line"),
        document_modified: true,
        ..Window::default()
    };
    let mut host = RunHost {
        observed_modes: Vec::new(),
        observed_source: Vec::new(),
        observed_configurations: Vec::new(),
        observed_saved_lines: Vec::new(),
        result: Ok(InterpreterRunReport {
            outcome: InterpreterRunOutcome::Cancelled,
            cursor_policy: InterpreterCursorPolicy::FinalLine,
        }),
    };

    let result = window.compile_and_execute(&mut host, InterpreterRunMode::Normal);

    assert_eq!(result, Ok(()));
    assert_eq!(window.program.cursor_position(), (1, 0));
    assert!(window.status.contains("Successfully compiled"));
    assert!(!window.progress_timer_enabled());
    assert!(!window.progress_feedback_enabled());
    assert!(window.document_modified);
}

#[test]
fn fun_017efc30_runs_unsaved_source_then_moves_to_the_final_line_start() {
    let mut window = Window {
        program: text_editor::Content::with_text("first line\nfinal line"),
        document_modified: true,
        ..Window::default()
    };
    let mut host = RunHost {
        observed_modes: Vec::new(),
        observed_source: Vec::new(),
        observed_configurations: Vec::new(),
        observed_saved_lines: Vec::new(),
        result: Ok(completed_run(InterpreterCursorPolicy::FinalLine)),
    };

    let result = window.run_menu_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(host.observed_modes, [InterpreterRunMode::Normal]);
    assert_eq!(host.observed_source, ["first line\nfinal line\n"]);
    assert_eq!(host.observed_saved_lines, [0]);
    assert_eq!(window.program.cursor_position(), (1, 0));
    assert_eq!(window.program.text(), "first line\nfinal line\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
    assert!(!window.progress_timer_enabled());
    assert!(!window.progress_feedback_enabled());
}

#[test]
fn fun_017efc30_coordinator_error_skips_the_final_line_override() {
    let mut window = Window {
        program: text_editor::Content::with_text("first line\nfinal line"),
        document_modified: true,
        ..Window::default()
    };
    window
        .program
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
    let cursor = window.program.cursor_position();
    let mut host = RunHost {
        observed_modes: Vec::new(),
        observed_source: Vec::new(),
        observed_configurations: Vec::new(),
        observed_saved_lines: Vec::new(),
        result: Err("run failed"),
    };

    let result = window.run_menu_selected(&mut host);

    assert_eq!(result, Err("run failed"));
    assert_eq!(host.observed_modes, [InterpreterRunMode::Normal]);
    assert_eq!(window.program.cursor_position(), cursor);
    assert_eq!(window.program.text(), "first line\nfinal line\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
    assert!(window.progress_timer_enabled());
    assert!(!window.progress_feedback_enabled());
}

#[test]
fn fun_017efdd0_runs_from_toolbar_without_a_final_line_override() {
    let mut window = Window {
        program: text_editor::Content::with_text("first line\nfinal line"),
        document_modified: true,
        ..Window::default()
    };
    window
        .program
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
    let mut host = RunHost {
        observed_modes: Vec::new(),
        observed_source: Vec::new(),
        observed_configurations: Vec::new(),
        observed_saved_lines: Vec::new(),
        result: Ok(completed_run(InterpreterCursorPolicy::SavedLine)),
    };

    let result = window.run_toolbar_selected(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(host.observed_modes, [InterpreterRunMode::Normal]);
    assert_eq!(host.observed_source, ["first line\nfinal line\n"]);
    assert_eq!(window.program.cursor_position(), (1, 0));
    assert_eq!(window.program.text(), "first line\nfinal line\n");
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017efd70_moves_only_the_caret_to_the_final_line_start() {
    let mut window = Window {
        program: text_editor::Content::with_text("first\nsecond\nfinal"),
        document_modified: true,
        current_file_name: "existing.ipr".to_owned(),
        ..Window::default()
    };
    window.program.perform(text_editor::Action::SelectAll);

    window.move_caret_to_final_line();

    assert_eq!(window.program.cursor_position(), (2, 0));
    assert_eq!(window.program.text(), "first\nsecond\nfinal\n");
    assert!(window.document_modified);
    assert_eq!(window.current_file_name, "existing.ipr");
    assert!(window.undo_history.is_empty());
    assert!(window.redo_history.is_empty());
}

#[test]
fn fun_017efd70_keeps_the_empty_editor_at_its_first_coordinate() {
    let mut window = Window::default();

    window.move_caret_to_final_line();

    assert_eq!(window.program.cursor_position(), (0, 0));
    assert_eq!(window.program.text(), "\n");
    assert!(!window.document_modified);
}

#[test]
fn fun_017efc60_resolves_tina_help_and_opens_fixed_interpreter_context() {
    let window = Window {
        program: text_editor::Content::with_text("unchanged"),
        document_modified: true,
        ..Window::default()
    };
    let mut host = HelpHost {
        resolved_path: std::path::PathBuf::from("C:/TINA/TINA_DE.CHM"),
        resolution_requests: Vec::new(),
        open_requests: Vec::new(),
    };

    window.help_menu_selected(std::path::Path::new("C:/TINA"), &mut host);

    assert_eq!(
        host.resolution_requests,
        [std::path::PathBuf::from("C:/TINA").join("TINA.CHM")]
    );
    assert_eq!(
        host.open_requests,
        [(std::path::PathBuf::from("C:/TINA/TINA_DE.CHM"), 5001)]
    );
    assert_eq!(window.program.text(), "unchanged\n");
    assert_eq!(window.program.cursor_position(), (0, 0));
    assert!(window.document_modified);
    assert!(window.undo_history.is_empty());
}

#[test]
fn fun_017efc60_uses_the_base_file_returned_by_the_shared_resolver() {
    let window = Window::default();
    let base_path = std::path::PathBuf::from("install").join("TINA.CHM");
    let mut host = HelpHost {
        resolved_path: base_path.clone(),
        resolution_requests: Vec::new(),
        open_requests: Vec::new(),
    };

    window.help_menu_selected(std::path::Path::new("install"), &mut host);

    assert_eq!(host.resolution_requests, std::slice::from_ref(&base_path));
    assert_eq!(host.open_requests, [(base_path, 5001)]);
}

#[test]
fn fun_017ef290_success_loads_and_commits_clean_ui_state() {
    let mut window = Window {
        document_modified: true,
        status_detail: "Old detail".to_owned(),
        ..Window::default()
    };
    let selected_path = "C:/examples/demo.ipr";
    let mut host = open_host(Some(selected_path));

    let outcome = window.open_document(&mut host);

    assert_eq!(outcome, Ok(OpenDocumentOutcome::Opened));
    assert_eq!(window.program.text(), "loaded program\n");
    assert_eq!(window.interpreter_configuration.values(), [99]);
    assert!(!window.document_modified);
    assert_eq!(window.current_file_name, selected_path);
    assert_eq!(window.caption, "Interpreter-<demo.ipr>");
    assert_eq!(
        window.status,
        "Line: 1 Col: 1    Successfully compiled    Editing commands"
    );
    assert!(window.status_detail.is_empty());
    assert_eq!(
        window.last_open_directory,
        Some(std::path::PathBuf::from("C:/examples"))
    );
    assert_eq!(host.loaded_paths, [std::path::PathBuf::from(selected_path)]);
}

#[test]
fn fun_017ef290_load_error_keeps_selected_path_without_later_updates() {
    let mut window = Window {
        program: text_editor::Content::with_text("old program"),
        document_modified: true,
        current_file_name: "old.ipr".to_owned(),
        caption: "Interpreter-<old.ipr>".to_owned(),
        status: "Old status".to_owned(),
        last_open_directory: Some(std::path::PathBuf::from("C:/old")),
        ..Window::default()
    };
    let selected_path = "C:/broken/bad.ipr";
    let mut host = open_host(Some(selected_path));
    host.load_error = Some("read failed");

    let outcome = window.open_document(&mut host);

    assert_eq!(outcome, Err("read failed"));
    assert_eq!(window.current_file_name, selected_path);
    assert_eq!(window.program.text(), "old program\n");
    assert!(window.document_modified);
    assert_eq!(window.caption, "Interpreter-<old.ipr>");
    assert_eq!(window.status, "Old status");
    assert_eq!(
        window.last_open_directory,
        Some(std::path::PathBuf::from("C:/old"))
    );
}

#[test]
fn fun_017ef4d0_read_error_preserves_editor_and_configuration() {
    let folder = temporary_folder("ipr_read_error");
    let path = folder.join("missing.ipr");
    let mut program = text_editor::Content::with_text("old program");
    let mut configuration = InterpreterConfiguration::new(vec![7]);
    let mut decoder = RecordingDecoder {
        result: Ok("unused".to_owned()),
        sources: Vec::new(),
        configuration_values: vec![8],
    };

    let result = load_ipr_document_from_utf8(&path, &mut program, &mut configuration, &mut decoder);

    assert!(matches!(result, Err(IprLoadError::Read(_))));
    assert_eq!(program.text(), "old program\n");
    assert_eq!(configuration.values(), [7]);
    assert!(decoder.sources.is_empty());
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn fun_017ef4d0_reads_utf8_then_assigns_decoded_program() {
    let folder = temporary_folder("ipr_success");
    let path = folder.join("program.ipr");
    std::fs::write(&path, "\u{feff}gain = α\n@ Configuration begin\n42").expect("UTF-8 fixture");
    let mut program = text_editor::Content::with_text("old program");
    let mut configuration = InterpreterConfiguration::new(vec![7]);
    let mut decoder = RecordingDecoder {
        result: Ok("gain = α".to_owned()),
        sources: Vec::new(),
        configuration_values: vec![42],
    };

    let result = load_ipr_document_from_utf8(&path, &mut program, &mut configuration, &mut decoder);

    assert!(result.is_ok());
    assert_eq!(decoder.sources, ["gain = α\n@ Configuration begin\n42"]);
    assert_eq!(program.text(), "gain = α\n");
    assert_eq!(configuration.values(), [42]);
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn fun_017ef4d0_decode_error_keeps_empty_editor_and_partial_configuration() {
    let folder = temporary_folder("ipr_decode_error");
    let path = folder.join("program.ipr");
    std::fs::write(&path, "old source").expect("UTF-8 fixture");
    let mut program = text_editor::Content::with_text("old program");
    let mut configuration = InterpreterConfiguration::new(vec![7]);
    let mut decoder = RecordingDecoder {
        result: Err("invalid integer"),
        sources: Vec::new(),
        configuration_values: vec![1, 2],
    };

    let result = load_ipr_document_from_utf8(&path, &mut program, &mut configuration, &mut decoder);

    assert!(matches!(
        result,
        Err(IprLoadError::Decode("invalid integer"))
    ));
    assert_eq!(program.text(), "\n");
    assert_eq!(configuration.values(), [1, 2]);
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn fun_017ef620_passes_editor_lines_and_configuration_to_serializer() {
    let window = Window {
        program: text_editor::Content::with_text("alpha\n\nbeta"),
        interpreter_configuration: InterpreterConfiguration::new(vec![3, 5, 8]),
        document_modified: true,
        current_file_name: "C:/work/demo.ipr".to_owned(),
        caption: "Interpreter-<demo.ipr>".to_owned(),
        ..Window::default()
    };
    let path = std::path::Path::new("C:/work/demo.ipr");
    let mut serializer = RecordingSerializer::default();

    let result = window.write_ipr_document(path, &mut serializer);

    assert_eq!(result, Ok(()));
    assert_eq!(serializer.paths, [path]);
    assert_eq!(serializer.program_lines, [["alpha", "", "beta"]]);
    assert_eq!(serializer.configurations[0].values(), [3, 5, 8]);
    assert_eq!(serializer.include_configuration, [true]);
    assert!(window.document_modified);
    assert_eq!(window.current_file_name, "C:/work/demo.ipr");
    assert_eq!(window.caption, "Interpreter-<demo.ipr>");
}

#[test]
fn fun_017f2850_replaces_target_with_editor_lines_then_appends_configuration() {
    let window = Window {
        program: text_editor::Content::with_text("alpha\n\nbeta"),
        interpreter_configuration: InterpreterConfiguration::new(vec![3, 5, 8]),
        document_modified: true,
        ..Window::default()
    };
    let mut target = vec!["old component text".to_owned()];
    let mut appender = RecordingConfigurationAppender {
        lines: vec![
            "@ Configuration begin".to_owned(),
            "configuration value".to_owned(),
            ".@ Configuration end".to_owned(),
        ],
        ..RecordingConfigurationAppender::default()
    };

    let result = window.serialize_component_text(&mut target, &mut appender);

    assert_eq!(result, Ok(()));
    assert_eq!(
        target,
        [
            "alpha",
            "",
            "beta",
            "@ Configuration begin",
            "configuration value",
            ".@ Configuration end",
        ]
    );
    assert_eq!(appender.configurations[0].values(), [3, 5, 8]);
    assert_eq!(window.program.text(), "alpha\n\nbeta\n");
    assert!(window.document_modified);
}

#[test]
fn fun_017f2850_keeps_source_and_partial_configuration_after_append_error() {
    let window = Window {
        program: text_editor::Content::with_text("live source"),
        document_modified: true,
        ..Window::default()
    };
    let mut target = vec!["old text".to_owned()];
    let mut appender = RecordingConfigurationAppender {
        lines: vec!["@ Configuration begin".to_owned()],
        error: Some("configuration failed"),
        ..RecordingConfigurationAppender::default()
    };

    let result = window.serialize_component_text(&mut target, &mut appender);

    assert_eq!(result, Err("configuration failed"));
    assert_eq!(target, ["live source", "@ Configuration begin"]);
    assert_eq!(window.program.text(), "live source\n");
    assert!(window.document_modified);
}

#[test]
fn fun_017f28b0_updates_component_then_schematic_menu_and_close_in_order() {
    let font = InterpreterEditorFont {
        family: "Iosevka".to_owned(),
        ..InterpreterEditorFont::default()
    };
    let mut window = Window {
        program: text_editor::Content::with_text("line one\nline two"),
        interpreter_configuration: InterpreterConfiguration::new(vec![2, 7, 1, 8]),
        editor_font: font.clone(),
        document_modified: true,
        ..Window::default()
    };
    window.begin_component_edit(true);
    let mut host = ComponentUpdateHost {
        actions: Vec::new(),
        source_lines: Vec::new(),
        configurations: Vec::new(),
        fonts: Vec::new(),
        bounds: iced::Rectangle {
            x: 10.0,
            y: 20.0,
            width: 30.0,
            height: 40.0,
        },
        fail_on: None,
    };

    let result = window.close_and_update_component(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(
        host.actions,
        ["replace", "mark", "bounds", "update", "close"]
    );
    assert_eq!(host.source_lines, ["line one", "line two"]);
    assert_eq!(host.configurations[0].values(), [2, 7, 1, 8]);
    assert_eq!(host.fonts, [font]);
    assert!(!window.component_edit_active());
    assert!(!window.close_and_update_enabled());
    assert!(window.document_modified);
}

#[test]
fn fun_017f28b0_false_gate_skips_only_component_copy() {
    let mut window = Window::default();
    window.begin_component_edit(false);
    let mut host = ComponentUpdateHost {
        actions: Vec::new(),
        source_lines: Vec::new(),
        configurations: Vec::new(),
        fonts: Vec::new(),
        bounds: iced::Rectangle::default(),
        fail_on: None,
    };

    let result = window.close_and_update_component(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(host.actions, ["mark", "bounds", "update", "close"]);
    assert!(host.source_lines.is_empty());
    assert!(!window.component_edit_active());
    assert!(!window.close_and_update_enabled());
}

#[test]
fn fun_017f28b0_error_keeps_prior_component_and_mode_changes_without_rollback() {
    let mut window = Window::default();
    window.begin_component_edit(true);
    let mut host = ComponentUpdateHost {
        actions: Vec::new(),
        source_lines: Vec::new(),
        configurations: Vec::new(),
        fonts: Vec::new(),
        bounds: iced::Rectangle::default(),
        fail_on: Some("mark"),
    };

    let result = window.close_and_update_component(&mut host);

    assert_eq!(result, Err("mark"));
    assert_eq!(host.actions, ["replace", "mark"]);
    assert!(!window.component_edit_active());
    assert!(window.close_and_update_enabled());
}

#[test]
fn fun_017f2a00_clears_modified_then_routes_normal_state_to_new_placement() {
    let font = InterpreterEditorFont::default();
    let mut window = Window {
        program: text_editor::Content::with_text("place me"),
        interpreter_configuration: InterpreterConfiguration::new(vec![6, 2, 6]),
        editor_font: font.clone(),
        document_modified: true,
        ..Window::default()
    };
    let mut host = ComponentUpdateHost {
        actions: Vec::new(),
        source_lines: Vec::new(),
        configurations: Vec::new(),
        fonts: Vec::new(),
        bounds: iced::Rectangle::default(),
        fail_on: None,
    };

    let result = window.place_to_schematic(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(host.actions, ["append", "insert", "close"]);
    assert_eq!(
        host.source_lines,
        [
            "place me",
            "@ Configuration begin",
            "configuration value",
            ".@ Configuration end",
        ]
    );
    assert_eq!(host.configurations[0].values(), [6, 2, 6]);
    assert_eq!(host.fonts, [font]);
    assert!(!window.document_modified);
}

#[test]
fn fun_017f2a00_routes_close_and_update_state_to_existing_component_pipeline() {
    let mut window = Window {
        program: text_editor::Content::with_text("update me"),
        document_modified: true,
        ..Window::default()
    };
    window.begin_component_edit(true);
    let mut host = ComponentUpdateHost {
        actions: Vec::new(),
        source_lines: Vec::new(),
        configurations: Vec::new(),
        fonts: Vec::new(),
        bounds: iced::Rectangle::default(),
        fail_on: None,
    };

    let result = window.place_to_schematic(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(
        host.actions,
        ["replace", "mark", "bounds", "update", "close"]
    );
    assert!(!window.document_modified);
    assert!(!window.component_edit_active());
    assert!(!window.close_and_update_enabled());
}

#[test]
fn fun_017f2a50_serializes_editor_inserts_subtype_one_then_requests_close() {
    let mut window = Window {
        program: text_editor::Content::with_text("first\nsecond"),
        interpreter_configuration: InterpreterConfiguration::new(vec![1, 1, 2, 3]),
        document_modified: true,
        ..Window::default()
    };
    window
        .program
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
    let mut host = ComponentUpdateHost {
        actions: Vec::new(),
        source_lines: Vec::new(),
        configurations: Vec::new(),
        fonts: Vec::new(),
        bounds: iced::Rectangle::default(),
        fail_on: None,
    };

    let result = window.place_new_schematic_component(&mut host);

    assert_eq!(result, Ok(()));
    assert_eq!(host.actions, ["append", "insert", "close"]);
    assert_eq!(host.configurations[0].values(), [1, 1, 2, 3]);
    assert_eq!(window.program.text(), host.source_lines.join("\n") + "\n");
    assert_eq!(window.program.cursor_position(), (0, 0));
    assert!(!window.document_modified);
}

#[test]
fn fun_017f2a50_insert_error_keeps_serialized_clean_editor_and_skips_close() {
    let mut window = Window {
        program: text_editor::Content::with_text("source"),
        document_modified: true,
        ..Window::default()
    };
    let mut host = ComponentUpdateHost {
        actions: Vec::new(),
        source_lines: Vec::new(),
        configurations: Vec::new(),
        fonts: Vec::new(),
        bounds: iced::Rectangle::default(),
        fail_on: Some("insert"),
    };

    let result = window.place_new_schematic_component(&mut host);

    assert_eq!(result, Err("insert"));
    assert_eq!(host.actions, ["append", "insert"]);
    assert_eq!(window.program.text(), host.source_lines.join("\n") + "\n");
    assert!(!window.document_modified);
}

#[test]
fn fun_017f2a50_configuration_error_preserves_live_editor_and_modified_state() {
    let mut window = Window {
        program: text_editor::Content::with_text("source"),
        document_modified: true,
        ..Window::default()
    };
    let mut host = ComponentUpdateHost {
        actions: Vec::new(),
        source_lines: Vec::new(),
        configurations: Vec::new(),
        fonts: Vec::new(),
        bounds: iced::Rectangle::default(),
        fail_on: Some("append"),
    };

    let result = window.place_new_schematic_component(&mut host);

    assert_eq!(result, Err("append"));
    assert_eq!(host.actions, ["append"]);
    assert_eq!(window.program.text(), "source\n");
    assert!(window.document_modified);
}

#[test]
fn fun_017ef620_propagates_write_error_without_clearing_modified() {
    let window = Window {
        program: text_editor::Content::with_text("source"),
        document_modified: true,
        ..Window::default()
    };
    let mut serializer = RecordingSerializer {
        error: Some("disk full"),
        ..RecordingSerializer::default()
    };

    let result =
        window.write_ipr_document(std::path::Path::new("C:/work/demo.ipr"), &mut serializer);

    assert_eq!(result, Err("disk full"));
    assert!(window.document_modified);
    assert_eq!(window.program.text(), "source\n");
}

#[test]
fn fun_017ef6c0_routes_unnamed_document_to_void_save_as() {
    let mut window = Window {
        document_modified: true,
        ..Window::default()
    };
    let mut serializer = RecordingSerializer::default();
    let mut save_as = RecordingSaveAs::default();

    let result = window.save_document(&mut serializer, &mut save_as);

    assert_eq!(result, Ok(()));
    assert_eq!(save_as.calls, 1);
    assert!(serializer.paths.is_empty());
    assert!(window.document_modified);
    assert_eq!(window.current_file_name, "noname.ipr");
}

#[test]
fn fun_017ef6c0_writes_named_document_then_clears_modified() {
    let mut window = Window {
        program: text_editor::Content::with_text("source"),
        document_modified: true,
        current_file_name: "C:/work/demo.ipr".to_owned(),
        ..Window::default()
    };
    let mut serializer = RecordingSerializer::default();
    let mut save_as = RecordingSaveAs::default();

    let result = window.save_document(&mut serializer, &mut save_as);

    assert_eq!(result, Ok(()));
    assert_eq!(serializer.paths, [std::path::Path::new("C:/work/demo.ipr")]);
    assert_eq!(save_as.calls, 0);
    assert!(!window.document_modified);
}

#[test]
fn fun_017ef8e0_forwards_file_save_to_the_shared_router() {
    let mut window = Window {
        program: text_editor::Content::with_text("source"),
        document_modified: true,
        current_file_name: "C:/work/demo.ipr".to_owned(),
        ..Window::default()
    };
    let mut serializer = RecordingSerializer::default();
    let mut save_as = RecordingSaveAs::default();

    let result = window.save_menu_selected(&mut serializer, &mut save_as);

    assert_eq!(result, Ok(()));
    assert_eq!(serializer.paths, [std::path::Path::new("C:/work/demo.ipr")]);
    assert_eq!(save_as.calls, 0);
    assert!(!window.document_modified);
}

#[test]
fn fun_017efd60_forwards_toolbar_save_to_the_shared_router() {
    let mut window = Window {
        program: text_editor::Content::with_text("toolbar source"),
        document_modified: true,
        current_file_name: "C:/work/toolbar.ipr".to_owned(),
        ..Window::default()
    };
    let mut serializer = RecordingSerializer::default();
    let mut save_as = RecordingSaveAs::default();

    let result = window.save_toolbar_selected(&mut serializer, &mut save_as);

    assert_eq!(result, Ok(()));
    assert_eq!(
        serializer.paths,
        [std::path::Path::new("C:/work/toolbar.ipr")]
    );
    assert_eq!(save_as.calls, 0);
    assert!(!window.document_modified);
}

#[test]
fn fun_017ef6c0_write_error_keeps_named_document_modified() {
    let mut window = Window {
        document_modified: true,
        current_file_name: "C:/work/demo.ipr".to_owned(),
        ..Window::default()
    };
    let mut serializer = RecordingSerializer {
        error: Some("disk full"),
        ..RecordingSerializer::default()
    };
    let mut save_as = RecordingSaveAs::default();

    let result = window.save_document(&mut serializer, &mut save_as);

    assert_eq!(result, Err("disk full"));
    assert!(window.document_modified);
    assert_eq!(save_as.calls, 0);
}

#[test]
fn fun_017ef730_cancel_preserves_form_and_disk_state() {
    let mut window = Window {
        document_modified: true,
        current_file_name: "C:/Work/Existing.IPR".to_owned(),
        caption: "Interpreter-<Existing.IPR>".to_owned(),
        ..Window::default()
    };
    let mut dialog = RecordingSaveDialog {
        selection: Ok(None),
        proposed_names: Vec::new(),
    };
    let mut serializer = RecordingSerializer::default();

    let result = window.save_document_as(&mut dialog, &mut serializer);

    assert_eq!(result, Ok(()));
    assert_eq!(dialog.proposed_names, ["Existing.IPR"]);
    assert!(serializer.paths.is_empty());
    assert_eq!(window.current_file_name, "C:/Work/Existing.IPR");
    assert_eq!(window.caption, "Interpreter-<Existing.IPR>");
    assert!(window.document_modified);
}

#[test]
fn fun_017ef8f0_forwards_file_save_as_to_the_shared_coordinator() {
    let mut window = Window {
        document_modified: true,
        current_file_name: "C:/Work/Existing.IPR".to_owned(),
        caption: "Interpreter-<Existing.IPR>".to_owned(),
        ..Window::default()
    };
    let mut dialog = RecordingSaveDialog {
        selection: Ok(None),
        proposed_names: Vec::new(),
    };
    let mut serializer = RecordingSerializer::default();

    let result = window.save_as_menu_selected(&mut dialog, &mut serializer);

    assert_eq!(result, Ok(()));
    assert_eq!(dialog.proposed_names, ["Existing.IPR"]);
    assert!(serializer.paths.is_empty());
    assert_eq!(window.current_file_name, "C:/Work/Existing.IPR");
    assert!(window.document_modified);
}

#[test]
fn fun_017ef730_accept_lowercases_path_writes_and_clears_modified() {
    let mut window = Window {
        program: text_editor::Content::with_text("source"),
        document_modified: true,
        current_file_name: "noname.ipr".to_owned(),
        ..Window::default()
    };
    let mut dialog = RecordingSaveDialog {
        selection: Ok(Some(std::path::PathBuf::from("C:/Work/MyFILE.IPR"))),
        proposed_names: Vec::new(),
    };
    let mut serializer = RecordingSerializer::default();

    let result = window.save_document_as(&mut dialog, &mut serializer);

    assert_eq!(result, Ok(()));
    assert_eq!(dialog.proposed_names, ["noname.ipr"]);
    assert_eq!(window.current_file_name, "c:/work/myfile.ipr");
    assert_eq!(window.caption, "Interpreter-<myfile.ipr>");
    assert_eq!(
        serializer.paths,
        [std::path::Path::new("c:/work/myfile.ipr")]
    );
    assert!(!window.document_modified);
}

#[test]
fn fun_017ef730_write_error_keeps_new_path_caption_and_modified_state() {
    let mut window = Window {
        document_modified: true,
        current_file_name: "old.ipr".to_owned(),
        caption: "Interpreter-<old.ipr>".to_owned(),
        ..Window::default()
    };
    let mut dialog = RecordingSaveDialog {
        selection: Ok(Some(std::path::PathBuf::from("D:/NEW/Target.IPR"))),
        proposed_names: Vec::new(),
    };
    let mut serializer = RecordingSerializer {
        error: Some("disk full"),
        ..RecordingSerializer::default()
    };

    let result = window.save_document_as(&mut dialog, &mut serializer);

    assert_eq!(result, Err("disk full"));
    assert_eq!(window.current_file_name, "d:/new/target.ipr");
    assert_eq!(window.caption, "Interpreter-<target.ipr>");
    assert!(window.document_modified);
}
