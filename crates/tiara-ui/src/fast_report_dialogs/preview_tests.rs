use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostError {
    Print,
    Copy,
    Paste,
}

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    fail_print: bool,
}

struct OpenHost {
    path: Option<PathBuf>,
    report_title: Option<String>,
    calls: Vec<String>,
}

struct PageSettingsHost {
    page_exists: bool,
    apply_path: Option<PageSettingsApplyPath>,
    calls: Vec<String>,
}

struct PageEditorHost {
    page_exists: bool,
    accepted: bool,
    calls: Vec<String>,
}

#[derive(Default)]
struct CloseHost {
    calls: Vec<String>,
}

#[derive(Default)]
struct ExportHost {
    calls: Vec<String>,
}

#[derive(Default)]
struct CopyHost {
    calls: Vec<String>,
    fail: bool,
}

struct PasteHost {
    available: Result<bool, HostError>,
    fail_paste: bool,
    calls: Vec<String>,
}

impl PreviewPasteHost for PasteHost {
    type Error = HostError;

    fn can_paste_preview_selection(&mut self) -> Result<bool, Self::Error> {
        self.calls.push("can-paste".to_owned());
        self.available
    }

    fn paste_preview_selection(&mut self) -> Result<(), Self::Error> {
        self.calls.push("paste-selection".to_owned());
        if self.fail_paste {
            Err(HostError::Paste)
        } else {
            Ok(())
        }
    }
}

impl PreviewCopyHost for CopyHost {
    type Error = HostError;

    fn copy_preview_selection(&mut self) -> Result<(), Self::Error> {
        self.calls.push("copy-selection".to_owned());
        if self.fail {
            Err(HostError::Copy)
        } else {
            Ok(())
        }
    }
}

impl PreviewExportHost for ExportHost {
    type Error = HostError;

    fn select_prepared_report_page(&mut self, page: i32) -> Result<(), Self::Error> {
        self.calls.push(format!("page:{page}"));
        Ok(())
    }

    fn export_prepared_report(&mut self, exporter: &str) -> Result<(), Self::Error> {
        self.calls.push(format!("export:{exporter}"));
        Ok(())
    }

    fn signal_preview_update(&mut self, active: bool) -> Result<(), Self::Error> {
        self.calls.push(format!("preview-update:{active}"));
        Ok(())
    }
}

impl PreviewCloseHost for CloseHost {
    type Error = HostError;

    fn notify_report_closed(&mut self) -> Result<(), Self::Error> {
        self.calls.push("notify-report".to_owned());
        Ok(())
    }

    fn release_owned_resource(&mut self) -> Result<(), Self::Error> {
        self.calls.push("release-resource".to_owned());
        Ok(())
    }
}

impl PreviewCloseOrCancelHost for CloseHost {
    type Error = HostError;

    fn request_window_close(&mut self) -> Result<(), Self::Error> {
        self.calls.push("close-window".to_owned());
        Ok(())
    }

    fn request_report_cancellation(&mut self) -> Result<(), Self::Error> {
        self.calls.push("cancel-report".to_owned());
        Ok(())
    }
}

impl PreviewPageEditorHost for PageEditorHost {
    type Error = HostError;

    fn current_page_exists(&mut self, page_index: i32) -> Result<bool, Self::Error> {
        self.calls.push(format!("exists:{page_index}"));
        Ok(self.page_exists)
    }

    fn edit_page_in_temporary_report(&mut self, page_index: i32) -> Result<bool, Self::Error> {
        self.calls.push(format!("edit:{page_index}"));
        Ok(self.accepted)
    }

    fn begin_page_replacement(&mut self) -> Result<(), Self::Error> {
        self.calls.push("begin-replace".to_owned());
        Ok(())
    }

    fn replace_page_from_editor(&mut self, page_index: i32) -> Result<(), Self::Error> {
        self.calls.push(format!("replace:{page_index}"));
        Ok(())
    }

    fn signal_preview_change(&mut self, active: bool) -> Result<(), Self::Error> {
        self.calls.push(format!("preview-change:{active}"));
        Ok(())
    }
}

impl PreviewPageSettingsHost for PageSettingsHost {
    type Error = HostError;

    fn current_page_exists(&mut self, page_index: i32) -> Result<bool, Self::Error> {
        self.calls.push(format!("exists:{page_index}"));
        Ok(self.page_exists)
    }

    fn show_page_settings(
        &mut self,
        page_index: i32,
    ) -> Result<Option<PageSettingsApplyPath>, Self::Error> {
        self.calls.push(format!("show:{page_index}"));
        Ok(self.apply_path)
    }

    fn replace_prepared_page(&mut self, page_index: i32) -> Result<(), Self::Error> {
        self.calls.push(format!("replace:{page_index}"));
        Ok(())
    }

    fn refresh_prepared_page(&mut self) -> Result<(), Self::Error> {
        self.calls.push("refresh".to_owned());
        Ok(())
    }
}

impl PreviewOpenHost for OpenHost {
    type Error = HostError;

    fn choose_prepared_report(&mut self, filter: &str) -> Result<Option<PathBuf>, Self::Error> {
        self.calls.push(format!("choose:{filter}"));
        Ok(self.path.clone())
    }

    fn clear_preview(&mut self) -> Result<(), Self::Error> {
        self.calls.push("clear".to_owned());
        Ok(())
    }

    fn show_loading_state(&mut self) -> Result<(), Self::Error> {
        self.calls.push("loading".to_owned());
        Ok(())
    }

    fn load_prepared_report(&mut self, path: &Path) -> Result<(), Self::Error> {
        self.calls.push(format!("load:{}", path.display()));
        Ok(())
    }

    fn select_preview_page(&mut self, page: i32) -> Result<(), Self::Error> {
        self.calls.push(format!("page:{page}"));
        Ok(())
    }

    fn refresh_preview(&mut self) -> Result<(), Self::Error> {
        self.calls.push("refresh".to_owned());
        Ok(())
    }

    fn signal_preview_update(&mut self) -> Result<(), Self::Error> {
        self.calls.push("preview-update".to_owned());
        Ok(())
    }

    fn report_title(&mut self) -> Result<Option<String>, Self::Error> {
        self.calls.push("title".to_owned());
        Ok(self.report_title.clone())
    }

    fn localized_preview_title(&mut self) -> Result<String, Self::Error> {
        self.calls.push("fallback-title".to_owned());
        Ok("Preview".to_owned())
    }
}

impl PreviewPrintHost for Host {
    type Error = HostError;

    fn select_prepared_report_page(&mut self, page: i32) -> Result<(), Self::Error> {
        self.calls.push(format!("page:{page}"));
        Ok(())
    }

    fn print_prepared_report(&mut self) -> Result<(), Self::Error> {
        self.calls.push("print".to_owned());
        if self.fail_print {
            Err(HostError::Print)
        } else {
            Ok(())
        }
    }

    fn signal_preview_update(&mut self) -> Result<(), Self::Error> {
        self.calls.push("preview-update".to_owned());
        Ok(())
    }

    fn update_form(&mut self, active: bool) -> Result<(), Self::Error> {
        self.calls.push(format!("form-update:{active}"));
        Ok(())
    }
}

#[test]
fn form_create_configures_preview_surface_and_handlers() {
    let mut form = PreviewForm::default();

    form.form_create();

    assert_eq!(
        form.surface,
        Some(PreviewSurfaceState {
            fill_available_space: true,
            borderless: true,
            tab_stop: false,
            progress_handler_connected: true,
            page_change_handler_connected: true,
        })
    );
    assert!(form.active_control_is_preview);
    assert!(form.status_click_handler_wrapped);
    assert!(form.zoom_change_handler_connected);
    assert!(form.page_number_digits_only);
    assert_eq!(form.inherited_menu_links_cleared, 3);
    assert!(form.toolbar_fills_width);
}

#[test]
fn form_create_resets_transient_preview_state() {
    let mut form = PreviewForm {
        full_screen: true,
        pdf_exporter: Some("pdf".to_owned()),
        email_exporter: Some("mail".to_owned()),
        ..PreviewForm::default()
    };

    form.form_create();

    assert!(!form.full_screen);
    assert_eq!(form.pdf_exporter, None);
    assert_eq!(form.email_exporter, None);
}

#[test]
fn print_starts_from_current_page_and_updates_form() -> Result<(), HostError> {
    let form = PreviewForm {
        current_page: 4,
        ..PreviewForm::default()
    };
    let mut host = Host::default();

    assert_eq!(form.print(&mut host)?, PreviewPrintOutcome::Started);
    assert_eq!(
        host.calls,
        ["page:4", "print", "preview-update", "form-update:true"]
    );
    Ok(())
}

#[test]
fn print_while_busy_only_updates_form() -> Result<(), HostError> {
    let form = PreviewForm {
        preview_busy: true,
        current_page: 4,
        ..PreviewForm::default()
    };
    let mut host = Host::default();

    assert_eq!(form.print(&mut host)?, PreviewPrintOutcome::SkippedBusy);
    assert_eq!(host.calls, ["form-update:true"]);
    Ok(())
}

#[test]
fn print_error_stops_preview_and_form_updates() {
    let form = PreviewForm {
        current_page: 4,
        ..PreviewForm::default()
    };
    let mut host = Host {
        fail_print: true,
        ..Host::default()
    };

    assert_eq!(form.print(&mut host), Err(HostError::Print));
    assert_eq!(host.calls, ["page:4", "print"]);
}

#[test]
fn open_loads_selected_fp3_and_uses_report_title() -> Result<(), HostError> {
    let mut form = PreviewForm::default();
    let mut host = OpenHost {
        path: Some(PathBuf::from("report.fp3")),
        report_title: Some("Quarterly report".to_owned()),
        calls: Vec::new(),
    };

    assert_eq!(
        form.open_prepared_report(&mut host)?,
        PreviewOpenOutcome::Loaded
    );
    assert_eq!(form.current_page, 1);
    assert_eq!(form.title, "Quarterly report");
    assert_eq!(
        host.calls,
        [
            "choose:FastReport prepared reports (*.fp3)|*.fp3",
            "clear",
            "loading",
            "load:report.fp3",
            "page:1",
            "refresh",
            "preview-update",
            "title",
        ]
    );
    Ok(())
}

#[test]
fn open_uses_fallback_title_when_report_title_is_empty() -> Result<(), HostError> {
    let mut form = PreviewForm::default();
    let mut host = OpenHost {
        path: Some(PathBuf::from("report.fp3")),
        report_title: None,
        calls: Vec::new(),
    };

    assert_eq!(
        form.open_prepared_report(&mut host)?,
        PreviewOpenOutcome::Loaded
    );
    assert_eq!(form.title, "Preview");
    assert_eq!(
        host.calls.last().map(String::as_str),
        Some("fallback-title")
    );
    Ok(())
}

#[test]
fn open_cancel_and_busy_are_noops() -> Result<(), HostError> {
    let mut form = PreviewForm::default();
    let mut host = OpenHost {
        path: None,
        report_title: None,
        calls: Vec::new(),
    };

    assert_eq!(
        form.open_prepared_report(&mut host)?,
        PreviewOpenOutcome::Cancelled
    );
    assert_eq!(host.calls.len(), 1);

    form.preview_busy = true;
    host.calls.clear();
    assert_eq!(
        form.open_prepared_report(&mut host)?,
        PreviewOpenOutcome::SkippedBusy
    );
    assert!(host.calls.is_empty());
    Ok(())
}

#[test]
fn find_toggle_enables_search_controls_and_requests_changed_update() {
    let mut form = PreviewForm {
        search_result_count: 4,
        ..PreviewForm::default()
    };

    assert_eq!(
        form.toggle_find(true),
        FindToggleOutcome {
            state_changed: true,
            invoke_disabled_preview_method: false,
        }
    );
    assert!(form.find_mode);
    assert!(form.find_button_down);
    assert!(form.search_form_visible);
    assert!(form.search_splitter_visible);
    assert!(form.search_callbacks_connected);
    assert_eq!(form.search_result_count, 0);
    assert!(form.preview_update_requested);
}

#[test]
fn unchanged_disabled_find_still_synchronizes_and_requests_follow_up() {
    let mut form = PreviewForm {
        search_result_count: 4,
        ..PreviewForm::default()
    };

    assert_eq!(
        form.toggle_find(false),
        FindToggleOutcome {
            state_changed: false,
            invoke_disabled_preview_method: true,
        }
    );
    assert!(!form.search_form_visible);
    assert!(!form.search_splitter_visible);
    assert!(form.search_callbacks_connected);
    assert_eq!(form.search_result_count, 0);
    assert!(!form.preview_update_requested);
}

#[test]
fn zoom_in_adds_quarter_scale_without_maximum_clamp() {
    let mut form = PreviewForm {
        current_page: 7,
        zoom_scale: 10.0,
        zoom_mode: ZoomMode::WholePage,
        ..PreviewForm::default()
    };

    form.zoom_in();

    assert!((form.zoom_scale - 10.25).abs() < f64::EPSILON);
    assert_eq!(form.zoom_mode, ZoomMode::Custom);
    assert!(form.layout_refresh_requested);
    assert!(form.preview_focus_requested);
    assert_eq!(form.zoom_combo_text, "1025%");
    assert_eq!(form.page_redraw_requested, Some(7));
}

#[test]
fn zoom_out_stops_at_quarter_scale_and_requests_synchronization() {
    let mut form = PreviewForm {
        current_page: 9,
        zoom_scale: 0.25,
        zoom_mode: ZoomMode::WholePage,
        ..PreviewForm::default()
    };

    form.zoom_out();

    assert!((form.zoom_scale - 0.25).abs() < f64::EPSILON);
    assert_eq!(form.zoom_mode, ZoomMode::Custom);
    assert!(form.layout_refresh_requested);
    assert!(form.preview_focus_requested);
    assert_eq!(form.zoom_combo_text, "25%");
    assert_eq!(form.page_redraw_requested, Some(9));
}

#[test]
fn highlight_editable_refreshes_only_for_a_changed_button_state() {
    let mut form = PreviewForm::default();

    assert!(form.set_highlight_editable(true));
    assert!(form.highlight_editable);
    assert!(form.highlight_refresh_requested);

    assert!(!form.set_highlight_editable(true));
    assert!(form.highlight_editable);
    assert!(!form.highlight_refresh_requested);
}

#[test]
fn zoom_combo_rows_select_fit_modes_and_redraw_current_page() {
    let mut form = PreviewForm {
        current_page: 3,
        zoom_scale: 1.5,
        ..PreviewForm::default()
    };

    assert!(form.apply_zoom_combo(6, "ignored").is_ok());
    assert_eq!(form.zoom_mode, ZoomMode::PageWidth);
    assert_eq!(form.zoom_combo_selected_index, Some(6));
    assert_eq!(form.zoom_combo_text, "Page Width");
    assert_eq!(form.page_redraw_requested, Some(3));
    assert_eq!(form.zoom_staged_page, None);

    assert!(form.apply_zoom_combo(7, "ignored").is_ok());
    assert_eq!(form.zoom_mode, ZoomMode::WholePage);
    assert_eq!(form.zoom_combo_selected_index, Some(7));
    assert_eq!(form.zoom_combo_text, "Whole Page");
}

#[test]
fn zoom_combo_parses_percentage_and_clamps_custom_scale() {
    let mut form = PreviewForm {
        current_page: 5,
        zoom_scale: 1.0,
        zoom_mode: ZoomMode::PageWidth,
        ..PreviewForm::default()
    };

    assert!(form.apply_zoom_combo(-1, " 10 % ").is_ok());

    assert!((form.zoom_scale - 0.25).abs() < f64::EPSILON);
    assert_eq!(form.zoom_mode, ZoomMode::Custom);
    assert_eq!(form.zoom_combo_selected_index, None);
    assert_eq!(form.zoom_combo_text, "25%");
    assert!(form.layout_refresh_requested);
    assert!(form.preview_update_requested);
    assert_eq!(form.page_redraw_requested, Some(5));
}

#[test]
fn empty_zoom_combo_text_preserves_zoom_and_still_synchronizes() {
    let mut form = PreviewForm {
        current_page: 6,
        zoom_scale: 2.0,
        zoom_mode: ZoomMode::WholePage,
        ..PreviewForm::default()
    };

    assert!(form.apply_zoom_combo(-1, " % ").is_ok());

    assert!((form.zoom_scale - 2.0).abs() < f64::EPSILON);
    assert_eq!(form.zoom_mode, ZoomMode::WholePage);
    assert!(!form.layout_refresh_requested);
    assert!(form.preview_update_requested);
    assert_eq!(form.page_redraw_requested, Some(6));
}

#[test]
fn invalid_zoom_combo_text_returns_before_redraw_synchronization() {
    let mut form = PreviewForm {
        current_page: 8,
        zoom_scale: 1.0,
        ..PreviewForm::default()
    };

    assert!(form.apply_zoom_combo(-1, "invalid%").is_err());

    assert!(form.preview_focus_requested);
    assert_eq!(form.zoom_staged_page, Some(8));
    assert!(!form.preview_update_requested);
    assert_eq!(form.page_redraw_requested, None);
    assert!((form.zoom_scale - 1.0).abs() < f64::EPSILON);
}

#[test]
fn preview_key_down_maps_escape_and_function_keys() {
    assert_eq!(
        PreviewForm::key_down(PreviewKey::Escape),
        Some(PreviewKeyAction::CloseOrCancel)
    );
    assert_eq!(
        PreviewForm::key_down(PreviewKey::F11),
        Some(PreviewKeyAction::ToggleFullScreen)
    );
    assert_eq!(
        PreviewForm::key_down(PreviewKey::F1),
        Some(PreviewKeyAction::ShowContextHelp)
    );
}

#[test]
fn preview_key_down_ignores_other_keys() {
    assert_eq!(PreviewForm::key_down(PreviewKey::Other), None);
}

#[test]
fn preview_enter_submits_the_active_editor() {
    assert_eq!(
        PreviewForm::key_press('\r', PreviewActiveControl::ZoomCombo),
        Some(PreviewCharacterAction::ApplyZoomCombo)
    );
    assert_eq!(
        PreviewForm::key_press('\r', PreviewActiveControl::PageNumber),
        Some(PreviewCharacterAction::SelectEnteredPage)
    );
}

#[test]
fn preview_key_press_ignores_other_input() {
    assert_eq!(
        PreviewForm::key_press('x', PreviewActiveControl::ZoomCombo),
        None
    );
    assert_eq!(
        PreviewForm::key_press('\r', PreviewActiveControl::Other),
        None
    );
}

#[test]
fn page_settings_skip_busy_missing_page_and_cancel() -> Result<(), HostError> {
    let busy_form = PreviewForm {
        preview_busy: true,
        current_page: 4,
        ..PreviewForm::default()
    };
    let mut host = PageSettingsHost {
        page_exists: true,
        apply_path: Some(PageSettingsApplyPath::ReplacePreparedPage),
        calls: Vec::new(),
    };
    assert_eq!(
        busy_form.edit_current_page_settings(&mut host)?,
        PageSettingsOutcome::SkippedBusy
    );
    assert!(host.calls.is_empty());

    let form = PreviewForm {
        current_page: 4,
        ..PreviewForm::default()
    };
    host.page_exists = false;
    assert_eq!(
        form.edit_current_page_settings(&mut host)?,
        PageSettingsOutcome::SkippedMissingPage
    );
    assert_eq!(host.calls, ["exists:3"]);

    host.page_exists = true;
    host.apply_path = None;
    host.calls.clear();
    assert_eq!(
        form.edit_current_page_settings(&mut host)?,
        PageSettingsOutcome::Cancelled
    );
    assert_eq!(host.calls, ["exists:3", "show:3"]);
    Ok(())
}

#[test]
fn accepted_page_settings_use_the_selected_apply_path() -> Result<(), HostError> {
    let form = PreviewForm {
        current_page: 2,
        ..PreviewForm::default()
    };

    for (apply_path, expected_call) in [
        (PageSettingsApplyPath::ReplacePreparedPage, "replace:1"),
        (PageSettingsApplyPath::RefreshPreparedPage, "refresh"),
    ] {
        let mut host = PageSettingsHost {
            page_exists: true,
            apply_path: Some(apply_path),
            calls: Vec::new(),
        };

        assert_eq!(
            form.edit_current_page_settings(&mut host)?,
            PageSettingsOutcome::Applied(apply_path)
        );
        assert_eq!(host.calls, ["exists:1", "show:1", expected_call]);
    }
    Ok(())
}

#[test]
fn first_page_selects_page_one_and_synchronizes_views() {
    let mut form = PreviewForm {
        current_page: 4,
        page_count: 8,
        main_preview_page: Some(4),
        thumbnail_preview_page: Some(4),
        ..PreviewForm::default()
    };

    assert_eq!(form.select_first_page(), PageSelectionOutcome::Selected(1));
    assert_eq!(form.current_page, 1);
    assert_eq!(form.main_preview_page, Some(1));
    assert_eq!(form.thumbnail_preview_page, Some(1));
    assert!(form.scroll_adjustment_requested);
    assert!(form.page_change_callback_requested);
    assert!(!form.page_update_guard_active);
}

#[test]
fn first_page_with_no_pages_keeps_visible_page() {
    let mut form = PreviewForm {
        current_page: 4,
        page_count: 0,
        main_preview_page: Some(4),
        thumbnail_preview_page: Some(4),
        ..PreviewForm::default()
    };

    assert_eq!(
        form.select_first_page(),
        PageSelectionOutcome::SkippedNoPages
    );
    assert_eq!(form.current_page, 4);
    assert_eq!(form.main_preview_page, Some(4));
    assert_eq!(form.thumbnail_preview_page, Some(4));
    assert!(form.scroll_adjustment_requested);
    assert!(form.page_change_callback_requested);
    assert!(!form.page_update_guard_active);
}

#[test]
fn previous_page_decrements_and_clamps_page_one() {
    let mut form = PreviewForm {
        current_page: 3,
        page_count: 5,
        ..PreviewForm::default()
    };

    assert_eq!(
        form.select_previous_page(),
        PageSelectionOutcome::Selected(2)
    );
    assert_eq!(form.main_preview_page, Some(2));
    assert_eq!(form.thumbnail_preview_page, Some(2));

    form.current_page = 1;
    assert_eq!(
        form.select_previous_page(),
        PageSelectionOutcome::Selected(1)
    );
    assert_eq!(form.main_preview_page, Some(1));
    assert_eq!(form.thumbnail_preview_page, Some(1));
    assert!(form.scroll_adjustment_requested);
    assert!(form.page_change_callback_requested);
    assert!(!form.page_update_guard_active);
}

#[test]
fn next_page_increments_and_clamps_the_last_page() {
    let mut form = PreviewForm {
        current_page: 2,
        page_count: 5,
        ..PreviewForm::default()
    };

    assert_eq!(form.select_next_page(), PageSelectionOutcome::Selected(3));
    assert_eq!(form.main_preview_page, Some(3));
    assert_eq!(form.thumbnail_preview_page, Some(3));

    form.current_page = 5;
    assert_eq!(form.select_next_page(), PageSelectionOutcome::Selected(5));
    assert_eq!(form.main_preview_page, Some(5));
    assert_eq!(form.thumbnail_preview_page, Some(5));
    assert!(form.scroll_adjustment_requested);
    assert!(form.page_change_callback_requested);
    assert!(!form.page_update_guard_active);
}

#[test]
fn last_page_selects_page_count_and_preserves_no_pages() {
    let mut form = PreviewForm {
        current_page: 2,
        page_count: 6,
        ..PreviewForm::default()
    };

    assert_eq!(form.select_last_page(), PageSelectionOutcome::Selected(6));
    assert_eq!(form.main_preview_page, Some(6));
    assert_eq!(form.thumbnail_preview_page, Some(6));

    form.page_count = 0;
    assert_eq!(
        form.select_last_page(),
        PageSelectionOutcome::SkippedNoPages
    );
    assert_eq!(form.current_page, 6);
    assert_eq!(form.main_preview_page, Some(6));
    assert_eq!(form.thumbnail_preview_page, Some(6));
    assert!(form.scroll_adjustment_requested);
    assert!(form.page_change_callback_requested);
    assert!(!form.page_update_guard_active);
}

#[test]
fn valid_preview_wheel_event_is_forwarded_as_vertical() {
    assert_eq!(
        PreviewForm::mouse_wheel_request(120, 4, [32, 64]),
        Some(PreviewWheelRequest {
            delta: 120,
            modifiers: 4,
            position: [32, 64],
            horizontal: false,
        })
    );
}

#[test]
fn preview_wheel_rejects_each_invalid_coordinate_sentinel() {
    assert_eq!(PreviewForm::mouse_wheel_request(120, 0, [0x7fff, 64]), None);
    assert_eq!(
        PreviewForm::mouse_wheel_request(-120, 0, [32, 0x7fff]),
        None
    );
}

#[test]
fn page_editor_skips_missing_page_and_cancel() -> Result<(), HostError> {
    let form = PreviewForm {
        current_page: 3,
        ..PreviewForm::default()
    };
    let mut host = PageEditorHost {
        page_exists: false,
        accepted: true,
        calls: Vec::new(),
    };

    assert_eq!(
        form.edit_current_page(&mut host)?,
        PageEditOutcome::SkippedMissingPage
    );
    assert_eq!(host.calls, ["exists:2"]);

    host.page_exists = true;
    host.accepted = false;
    host.calls.clear();
    assert_eq!(
        form.edit_current_page(&mut host)?,
        PageEditOutcome::Cancelled
    );
    assert_eq!(host.calls, ["exists:2", "edit:2"]);
    Ok(())
}

#[test]
fn accepted_page_editor_replaces_page_and_signals_change() -> Result<(), HostError> {
    let form = PreviewForm {
        current_page: 3,
        ..PreviewForm::default()
    };
    let mut host = PageEditorHost {
        page_exists: true,
        accepted: true,
        calls: Vec::new(),
    };

    assert_eq!(form.edit_current_page(&mut host)?, PageEditOutcome::Applied);
    assert_eq!(
        host.calls,
        [
            "exists:2",
            "edit:2",
            "begin-replace",
            "replace:2",
            "preview-change:true",
        ]
    );
    Ok(())
}

#[test]
fn close_query_allows_only_an_idle_preview() {
    let mut form = PreviewForm::default();
    assert!(form.can_close());

    form.preview_busy = true;
    assert!(!form.can_close());
}

#[test]
fn close_can_release_window_notify_report_and_release_resource() -> Result<(), HostError> {
    let mut form = PreviewForm {
        release_window_on_close: true,
        report_close_callback_available: true,
        owned_close_resource_present: true,
        ..PreviewForm::default()
    };
    let mut host = CloseHost::default();

    assert_eq!(
        form.close(&mut host, PreviewCloseAction::Hide)?,
        PreviewCloseAction::ReleaseWindow
    );
    assert!(form.close_completed);
    assert!(!form.owned_close_resource_present);
    assert_eq!(host.calls, ["notify-report", "release-resource"]);
    Ok(())
}

#[test]
fn close_preserves_action_when_optional_cleanup_is_absent() -> Result<(), HostError> {
    let mut form = PreviewForm::default();
    let mut host = CloseHost::default();

    assert_eq!(
        form.close(&mut host, PreviewCloseAction::Minimize)?,
        PreviewCloseAction::Minimize
    );
    assert!(form.close_completed);
    assert!(host.calls.is_empty());
    Ok(())
}

#[test]
fn close_or_cancel_selects_the_busy_or_idle_path() -> Result<(), HostError> {
    let mut form = PreviewForm::default();
    let mut host = CloseHost::default();

    assert_eq!(
        form.close_or_cancel(&mut host)?,
        CloseOrCancelOutcome::WindowCloseRequested
    );
    assert_eq!(host.calls, ["close-window"]);

    form.preview_busy = true;
    host.calls.clear();
    assert_eq!(
        form.close_or_cancel(&mut host)?,
        CloseOrCancelOutcome::ReportCancellationRequested
    );
    assert_eq!(host.calls, ["cancel-report"]);
    Ok(())
}

#[test]
fn designer_right_mouse_up_opens_popup_at_control_origin() {
    assert_eq!(
        PreviewForm::designer_mouse_up(PreviewMouseButton::Right, [371, 2]),
        Some(PopupRequest {
            screen_position: [371, 2],
        })
    );
}

#[test]
fn designer_mouse_up_ignores_other_buttons() {
    for button in [
        PreviewMouseButton::Left,
        PreviewMouseButton::Middle,
        PreviewMouseButton::Other,
    ] {
        assert_eq!(PreviewForm::designer_mouse_up(button, [371, 2]), None);
    }
}

#[test]
fn show_template_discards_temporary_items_without_state_change() {
    let form = PreviewForm {
        current_page: 2,
        page_count: 4,
        ..PreviewForm::default()
    };
    let before = form.clone();

    form.show_template(&["page", "band", "memo"]);
    form.show_template::<&str>(&[]);

    assert_eq!(form, before);
}

#[test]
fn full_screen_toggle_saves_and_restores_window_state() {
    let mut form = PreviewForm {
        primary_bar_visible: true,
        secondary_bar_visible: true,
        window_border_visible: true,
        window_maximized: false,
        ..PreviewForm::default()
    };

    form.toggle_full_screen();

    assert!(form.full_screen);
    assert!(!form.primary_bar_visible);
    assert!(!form.secondary_bar_visible);
    assert!(!form.window_border_visible);
    assert!(form.window_maximized);
    assert!(form.saved_window_border_visible);
    assert!(!form.saved_window_maximized);

    form.toggle_full_screen();

    assert!(!form.full_screen);
    assert!(form.primary_bar_visible);
    assert!(form.secondary_bar_visible);
    assert!(form.window_border_visible);
    assert!(!form.window_maximized);
}

#[test]
fn pdf_export_skips_unconfigured_and_busy_preview() -> Result<(), HostError> {
    let mut form = PreviewForm::default();
    let mut host = ExportHost::default();

    assert_eq!(
        form.export_pdf(&mut host)?,
        PreviewExportOutcome::SkippedUnconfigured
    );
    assert!(host.calls.is_empty());

    form.pdf_exporter = Some("PDF".to_owned());
    form.preview_busy = true;
    assert_eq!(
        form.export_pdf(&mut host)?,
        PreviewExportOutcome::SkippedBusy
    );
    assert!(host.calls.is_empty());
    Ok(())
}

#[test]
fn pdf_export_selects_page_exports_and_signals_update() -> Result<(), HostError> {
    let form = PreviewForm {
        pdf_exporter: Some("PDF".to_owned()),
        current_page: 7,
        ..PreviewForm::default()
    };
    let mut host = ExportHost::default();

    assert_eq!(form.export_pdf(&mut host)?, PreviewExportOutcome::Exported);
    assert_eq!(host.calls, ["page:7", "export:PDF", "preview-update:true"]);
    Ok(())
}

#[test]
fn email_export_uses_the_common_export_pipeline() -> Result<(), HostError> {
    let form = PreviewForm {
        email_exporter: Some("Email".to_owned()),
        current_page: 5,
        ..PreviewForm::default()
    };
    let mut host = ExportHost::default();

    assert_eq!(
        form.export_email(&mut host)?,
        PreviewExportOutcome::Exported
    );
    assert_eq!(
        host.calls,
        ["page:5", "export:Email", "preview-update:true"]
    );
    Ok(())
}

#[test]
fn outline_enable_hides_thumbnails_and_refreshes_layout() {
    let mut form = PreviewForm {
        thumbnail_pane_visible: true,
        ..PreviewForm::default()
    };

    assert!(form.set_outline_visible(true));
    assert!(form.outline_pane_visible);
    assert!(form.outline_button_down);
    assert!(!form.thumbnail_pane_visible);
    assert!(form.navigation_pane_visible);
    assert!(form.layout_refresh_requested);

    assert!(!form.set_outline_visible(true));
    assert!(!form.layout_refresh_requested);
}

#[test]
fn outline_disable_keeps_navigation_only_when_thumbnails_are_visible() {
    let mut form = PreviewForm {
        outline_pane_visible: true,
        outline_button_down: true,
        thumbnail_pane_visible: false,
        navigation_pane_visible: true,
        ..PreviewForm::default()
    };

    assert!(form.set_outline_visible(false));
    assert!(!form.outline_pane_visible);
    assert!(!form.outline_button_down);
    assert!(!form.navigation_pane_visible);
    assert!(form.layout_refresh_requested);
}

#[test]
fn thumbnails_enable_hides_outline_and_restores_scroll_positions() {
    let mut form = PreviewForm {
        outline_pane_visible: true,
        thumbnail_horizontal_scroll: 14,
        thumbnail_vertical_scroll: 28,
        ..PreviewForm::default()
    };

    assert!(form.set_thumbnails_visible(true));
    assert!(form.thumbnail_pane_visible);
    assert!(form.thumbnail_button_down);
    assert!(!form.outline_pane_visible);
    assert!(form.navigation_pane_visible);
    assert_eq!(form.thumbnail_scroll_restore_requested, Some([14, 28]));
    assert!(form.layout_refresh_requested);

    assert!(!form.set_thumbnails_visible(true));
    assert_eq!(form.thumbnail_scroll_restore_requested, Some([14, 28]));
    assert!(!form.layout_refresh_requested);
}

#[test]
fn thumbnails_disable_keeps_navigation_only_when_outline_is_visible() {
    let mut form = PreviewForm {
        outline_pane_visible: false,
        thumbnail_pane_visible: true,
        thumbnail_button_down: true,
        navigation_pane_visible: true,
        ..PreviewForm::default()
    };

    assert!(form.set_thumbnails_visible(false));
    assert!(!form.thumbnail_pane_visible);
    assert!(!form.thumbnail_button_down);
    assert!(!form.navigation_pane_visible);
    assert_eq!(form.thumbnail_scroll_restore_requested, None);
    assert!(form.layout_refresh_requested);
}

#[test]
fn collapse_all_changes_only_eligible_expanded_components() {
    let mut form = PreviewForm::default();
    let mut components = [
        PreparedPreviewComponent {
            expandable: true,
            expanded: true,
        },
        PreparedPreviewComponent {
            expandable: true,
            expanded: false,
        },
        PreparedPreviewComponent {
            expandable: false,
            expanded: true,
        },
    ];

    assert!(form.collapse_all(&mut components));
    assert!(!components[0].expanded);
    assert!(!components[1].expanded);
    assert!(components[2].expanded);
    assert!(form.collection_refresh_requested);
    assert_eq!(form.collapse_page_requested, Some(1));
    assert!(form.component_refresh_requested);
    assert!(form.collection_update_changed);
    assert!(!form.collection_update_active);
}

#[test]
fn collapse_all_unchanged_collection_only_completes_update() {
    let mut form = PreviewForm {
        collection_refresh_requested: true,
        collapse_page_requested: Some(1),
        component_refresh_requested: true,
        ..PreviewForm::default()
    };
    let mut components = [PreparedPreviewComponent {
        expandable: true,
        expanded: false,
    }];

    assert!(!form.collapse_all(&mut components));
    assert!(!form.collection_refresh_requested);
    assert_eq!(form.collapse_page_requested, None);
    assert!(!form.component_refresh_requested);
    assert!(!form.collection_update_changed);
    assert!(!form.collection_update_active);
}

#[test]
fn expand_all_changes_only_eligible_collapsed_components() {
    let mut form = PreviewForm {
        collapse_page_requested: Some(1),
        ..PreviewForm::default()
    };
    let mut components = [
        PreparedPreviewComponent {
            expandable: true,
            expanded: false,
        },
        PreparedPreviewComponent {
            expandable: true,
            expanded: true,
        },
        PreparedPreviewComponent {
            expandable: false,
            expanded: false,
        },
    ];

    assert!(form.expand_all(&mut components));
    assert!(components[0].expanded);
    assert!(components[1].expanded);
    assert!(!components[2].expanded);
    assert!(form.collection_refresh_requested);
    assert!(form.component_refresh_requested);
    assert_eq!(form.collapse_page_requested, None);
    assert!(form.collection_update_changed);
    assert!(!form.collection_update_active);
}

#[test]
fn expand_all_unchanged_collection_only_completes_update() {
    let mut form = PreviewForm {
        collection_refresh_requested: true,
        component_refresh_requested: true,
        collapse_page_requested: Some(1),
        ..PreviewForm::default()
    };
    let mut components = [PreparedPreviewComponent {
        expandable: true,
        expanded: true,
    }];

    assert!(!form.expand_all(&mut components));
    assert!(!form.collection_refresh_requested);
    assert!(!form.component_refresh_requested);
    assert_eq!(form.collapse_page_requested, None);
    assert!(!form.collection_update_changed);
    assert!(!form.collection_update_active);
}

#[test]
fn resize_preserves_nonzero_client_size_and_centers_status_panels() {
    let mut form = PreviewForm {
        status_panel_widths: [203, 0, 0],
        ..PreviewForm::default()
    };

    form.resize(PreviewResize {
        client_width: 804,
        client_height: 600,
    });

    assert_eq!(form.client_size, [804, 600]);
    assert_eq!(form.status_panel_widths, [203, 300, 300]);
}

#[test]
fn resize_restores_default_size_when_one_dimension_is_zero() {
    let mut form = PreviewForm {
        status_panel_widths: [203, 99, 101],
        ..PreviewForm::default()
    };

    form.resize(PreviewResize {
        client_width: 0,
        client_height: 600,
    });

    assert_eq!(form.client_size, [803, 583]);
    assert_eq!(form.status_panel_widths, [203, 300, 300]);
}

#[test]
fn copy_selection_delegates_once_to_preview_host() {
    let form = PreviewForm::default();
    let mut host = CopyHost::default();

    assert_eq!(form.copy_selection(&mut host), Ok(()));
    assert_eq!(host.calls, ["copy-selection"]);
}

#[test]
fn copy_selection_returns_host_error_without_retry() {
    let form = PreviewForm::default();
    let mut host = CopyHost {
        fail: true,
        ..CopyHost::default()
    };

    assert_eq!(form.copy_selection(&mut host), Err(HostError::Copy));
    assert_eq!(host.calls, ["copy-selection"]);
}

#[test]
fn paste_selection_checks_availability_before_pasting() {
    let form = PreviewForm::default();
    let mut host = PasteHost {
        available: Ok(true),
        fail_paste: false,
        calls: Vec::new(),
    };

    assert_eq!(
        form.paste_selection(&mut host),
        Ok(PreviewPasteOutcome::Pasted)
    );
    assert_eq!(host.calls, ["can-paste", "paste-selection"]);
}

#[test]
fn paste_selection_skips_unavailable_data() {
    let form = PreviewForm::default();
    let mut host = PasteHost {
        available: Ok(false),
        fail_paste: false,
        calls: Vec::new(),
    };

    assert_eq!(
        form.paste_selection(&mut host),
        Ok(PreviewPasteOutcome::SkippedUnavailable)
    );
    assert_eq!(host.calls, ["can-paste"]);
}

#[test]
fn paste_selection_returns_check_error_without_pasting() {
    let form = PreviewForm::default();
    let mut host = PasteHost {
        available: Err(HostError::Paste),
        fail_paste: false,
        calls: Vec::new(),
    };

    assert_eq!(form.paste_selection(&mut host), Err(HostError::Paste));
    assert_eq!(host.calls, ["can-paste"]);
}

#[test]
fn paste_selection_returns_paste_error_without_retry() {
    let form = PreviewForm::default();
    let mut host = PasteHost {
        available: Ok(true),
        fail_paste: true,
        calls: Vec::new(),
    };

    assert_eq!(form.paste_selection(&mut host), Err(HostError::Paste));
    assert_eq!(host.calls, ["can-paste", "paste-selection"]);
}

#[test]
fn prepare_context_menu_updates_visible_enabled_and_shortcut_state() {
    let mut form = PreviewForm::default();

    form.prepare_context_menu(PreviewContextMenuInput {
        selection_active: true,
        copy_supported: true,
        paste_supported: true,
        selected_item_count: 2,
        paste_available: true,
    });

    assert_eq!(
        form.context_menu,
        PreviewContextMenuState {
            copy_visible: true,
            paste_visible: true,
            copy_enabled: true,
            paste_enabled: true,
            copy_shortcut: Some(PreviewShortcut {
                control: true,
                key: 'C',
            }),
            paste_shortcut: Some(PreviewShortcut {
                control: true,
                key: 'V',
            }),
        }
    );
}

#[test]
fn prepare_context_menu_preserves_recovered_paste_enablement_gate() {
    let mut form = PreviewForm::default();

    form.prepare_context_menu(PreviewContextMenuInput {
        selection_active: true,
        copy_supported: false,
        paste_supported: true,
        selected_item_count: 0,
        paste_available: true,
    });

    assert!(!form.context_menu.copy_visible);
    assert!(form.context_menu.paste_visible);
    assert!(!form.context_menu.copy_enabled);
    assert!(!form.context_menu.paste_enabled);
}
