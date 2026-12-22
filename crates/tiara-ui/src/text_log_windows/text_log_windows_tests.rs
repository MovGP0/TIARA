use super::*;

#[derive(Debug, Default)]
struct CursorStatusHost {
    calls: usize,
}

impl CursorStatusAdapter for CursorStatusHost {
    fn cursor_status(
        &mut self,
        line_label_resource: u16,
        column_label_resource: u16,
    ) -> CursorStatus {
        self.calls += 1;
        CursorStatus {
            line: 12,
            column: 7,
            display_text: format!("{line_label_resource:04X}:12 {column_label_resource:04X}:7"),
        }
    }
}

fn temporary_folder(name: &str) -> PathBuf {
    std::env::current_dir()
        .expect("current directory")
        .join(".temp")
        .join(format!("text_log_windows_{name}_{}", std::process::id()))
}

#[test]
fn select_all_prepares_the_complete_log_for_copy_without_changing_text() {
    let mut window = LogWindow::new("first\nsecond");
    assert_eq!(window.selected_text(), None);
    let _empty_copy = window.copy_selection();

    window.select_all();

    assert_eq!(window.selected_text().as_deref(), Some("first\nsecond"));
    assert_eq!(window.text(), "first\nsecond");
    let _selected_copy = window.copy_selection();
    assert_eq!(window.selected_text().as_deref(), Some("first\nsecond"));
}

#[test]
fn content_right_click_requests_the_popup_at_screen_coordinates() {
    let window = LogWindow::new("entry");

    let request = window.content_mouse_down(
        mouse::Button::Right,
        Point::new(12.0, 8.0),
        Point::new(100.0, 40.0),
    );

    assert_eq!(
        request,
        Some(ContextMenuRequest {
            screen_position: Point::new(112.0, 48.0),
        })
    );
    assert_eq!(window.text(), "entry");
}

#[test]
fn content_non_right_click_does_not_request_the_popup() {
    let window = LogWindow::new("entry");

    assert_eq!(
        window.content_mouse_down(
            mouse::Button::Left,
            Point::new(12.0, 8.0),
            Point::new(100.0, 40.0),
        ),
        None
    );
    assert_eq!(
        window.content_mouse_down(
            mouse::Button::Middle,
            Point::new(12.0, 8.0),
            Point::new(100.0, 40.0),
        ),
        None
    );
}

#[test]
fn collapsed_layout_uses_the_bottom_panel_height_and_defers_initialization() {
    let mut window = HdlMessageWindow::new(PathBuf::new(), 600, 150, 0, 20, 10);

    window.apply_layout().expect("collapsed layout");

    assert_eq!(window.current_height(), 180);
    assert!(!window.source_initialized());
    assert_eq!(window.source_view_request(), None);
}

#[test]
fn form_create_records_geometry_defaults_and_embedded_syntax_definitions() {
    let window = HdlMessageWindow::form_create(PathBuf::from("source.vhd"), 563, 771, 150, 24);

    assert!(!window.source_initialized());
    assert_eq!(window.initial_client_width(), 563);
    assert_eq!(window.full_height(), 771);
    assert_eq!(window.collapsed_height(), 180);
    assert_eq!(window.current_height(), 771);
    assert_eq!(window.display_state(), 1);
    assert_eq!(window.error_line(), -1);
    assert_eq!(window.source_view_request(), None);
    assert_eq!(
        window.syntax_definitions(),
        [HdlSyntaxDefinition::Vhdl, HdlSyntaxDefinition::Verilog]
    );
}

#[test]
fn form_destroy_releases_only_the_owned_syntax_catalog() {
    let mut window = HdlMessageWindow::form_create(PathBuf::from("source.vhd"), 563, 771, 150, 24);

    window.form_destroy();

    assert!(window.syntax_definitions().is_empty());
    assert_eq!(window.initial_client_width(), 563);
    assert_eq!(window.full_height(), 771);
    assert_eq!(window.collapsed_height(), 180);
    assert_eq!(window.display_state(), 1);
    assert_eq!(window.error_line(), -1);
}

#[test]
fn form_show_enables_the_editor_option_before_applying_collapsed_layout() {
    let mut window = HdlMessageWindow::new(PathBuf::new(), 771, 150, 0, -1, 24);

    window.form_show().expect("show collapsed window");

    assert!(window.editor_show_option_enabled());
    assert_eq!(window.current_height(), 180);
    assert!(!window.source_initialized());
}

#[test]
fn form_show_keeps_the_editor_option_enabled_when_source_loading_fails() {
    let folder = temporary_folder("show_invalid_utf8");
    std::fs::create_dir_all(&folder).expect("temporary directory");
    let path = folder.join("source.vhd");
    std::fs::write(&path, [0xff]).expect("invalid UTF-8 fixture");
    let mut window = HdlMessageWindow::new(path, 771, 150, 1, -1, 24);

    assert!(window.form_show().is_err());

    assert!(window.editor_show_option_enabled());
    assert!(!window.source_initialized());
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn editor_key_up_refreshes_the_localised_line_and_column_status() {
    let mut window = HdlMessageWindow::new(PathBuf::new(), 771, 150, 1, -1, 24);
    let mut adapter = CursorStatusHost::default();

    window.editor_key_up(&mut adapter);

    assert_eq!(adapter.calls, 1);
    assert_eq!(
        window.cursor_status(),
        Some(&CursorStatus {
            line: 12,
            column: 7,
            display_text: "03E5:12 03E6:7".to_owned(),
        })
    );
}

#[test]
fn editor_mouse_down_refreshes_the_localised_line_and_column_status() {
    let mut window = HdlMessageWindow::new(PathBuf::new(), 771, 150, 1, -1, 24);
    let mut adapter = CursorStatusHost::default();

    window.editor_mouse_down(&mut adapter);

    assert_eq!(adapter.calls, 1);
    assert_eq!(window.cursor_status().map(|status| status.line), Some(12));
    assert_eq!(window.cursor_status().map(|status| status.column), Some(7));
}

#[test]
fn editor_mouse_up_refreshes_the_localised_line_and_column_status() {
    let mut window = HdlMessageWindow::new(PathBuf::new(), 771, 150, 1, -1, 24);
    let mut adapter = CursorStatusHost::default();

    window.editor_mouse_up(&mut adapter);

    assert_eq!(adapter.calls, 1);
    assert_eq!(window.cursor_status().map(|status| status.line), Some(12));
    assert_eq!(window.cursor_status().map(|status| status.column), Some(7));
}

#[test]
fn only_the_recorded_error_line_receives_the_recovered_background() {
    let window = HdlMessageWindow::new(PathBuf::new(), 771, 150, 1, 12, 24);

    assert_eq!(
        window.special_line_background(12),
        Some(Color::from_rgb8(0xEA, 0xA8, 0xAD))
    );
    assert_eq!(window.special_line_background(11), None);
}

#[test]
fn first_expanded_layout_loads_source_and_centers_the_recorded_error_line() {
    let folder = temporary_folder("source_once");
    std::fs::create_dir_all(&folder).expect("temporary directory");
    let path = folder.join("source.vhd");
    std::fs::write(&path, "entity\tfirst").expect("source fixture");
    let mut window = HdlMessageWindow::new(path.clone(), 600, 150, 1, 20, 10);

    window.apply_layout().expect("expanded layout");
    std::fs::write(&path, "entity replacement").expect("replacement fixture");
    window.toggle_code_area().expect("collapse");
    window.toggle_code_area().expect("expand again");

    assert_eq!(window.current_height(), 600);
    assert_eq!(window.source_text(), "entity        first");
    assert!(window.source_initialized());
    assert_eq!(
        window.source_view_request(),
        Some(SourceViewRequest {
            highlighted_line: Some(20),
            requested_top_line: 15,
        })
    );
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn absent_source_is_marked_initialized_and_is_not_retried() {
    let folder = temporary_folder("missing_source");
    std::fs::create_dir_all(&folder).expect("temporary directory");
    let path = folder.join("later.vhd");
    let mut window = HdlMessageWindow::new(path.clone(), 600, 150, 1, -1, 10);

    window.apply_layout().expect("missing source is a no-op");
    std::fs::write(path, "entity later").expect("late source fixture");
    window.toggle_code_area().expect("collapse");
    window.toggle_code_area().expect("expand again");

    assert!(window.source_initialized());
    assert_eq!(window.source_text(), "");
    assert_eq!(
        window.source_view_request(),
        Some(SourceViewRequest {
            highlighted_line: None,
            requested_top_line: 1,
        })
    );
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn toggle_treats_only_state_one_as_expanded_and_restores_captured_heights() {
    let mut window = HdlMessageWindow::new(PathBuf::new(), 640, 155, 7, -1, 10);
    window.apply_layout().expect("non-expanded state");
    assert_eq!(window.current_height(), 185);

    window.toggle_code_area().expect("expand");
    assert_eq!(window.display_state(), 1);
    assert_eq!(window.current_height(), 640);
    window.toggle_code_area().expect("collapse");
    assert_eq!(window.display_state(), 0);
    assert_eq!(window.current_height(), 185);
}

#[test]
fn compile_log_uses_the_fixed_path_and_exact_success_message() {
    let folder = temporary_folder("save_log");
    std::fs::create_dir_all(&folder).expect("temporary directory");
    let window = TextWindow::new(folder.clone(), "warning β\nerror".to_owned());

    let confirmation = window.save_compile_log().expect("compile-log save");

    let expected_path = folder.join(COMPILE_LOG_FILE_NAME);
    assert_eq!(confirmation.path, expected_path);
    assert_eq!(
        confirmation.message,
        format!("Logfile saved to: {}", expected_path.display())
    );
    assert_eq!(
        std::fs::read_to_string(expected_path).expect("saved UTF-8 log"),
        "warning β\nerror"
    );
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn failed_fixed_path_save_returns_before_a_confirmation_exists() {
    let folder = temporary_folder("save_failure");
    std::fs::create_dir_all(&folder).expect("temporary directory");
    let not_a_directory = folder.join("file");
    std::fs::write(&not_a_directory, "occupied").expect("blocking file");
    let window = TextWindow::new(not_a_directory, "log".to_owned());

    assert!(window.save_compile_log().is_err());

    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}
