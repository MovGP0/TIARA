use super::*;

struct Backend {
    duplex: i32,
    selected: Vec<usize>,
    info: PrinterInfo,
}

#[derive(Default)]
struct HideHost {
    chosen_file: Option<PathBuf>,
    calls: Vec<String>,
}

impl PrintDialogHideHost for HideHost {
    type Error = std::convert::Infallible;

    fn choose_print_file(&mut self) -> Result<Option<PathBuf>, Self::Error> {
        self.calls.push("choose-file".to_owned());
        Ok(self.chosen_file.clone())
    }

    fn set_print_file(&mut self, path: Option<&Path>) -> Result<(), Self::Error> {
        self.calls.push(path.map_or_else(
            || "clear-file".to_owned(),
            |path| format!("set-file:{}", path.display()),
        ));
        Ok(())
    }

    fn restore_printer(&mut self, printer_index: usize) -> Result<(), Self::Error> {
        self.calls.push(format!("restore-printer:{printer_index}"));
        Ok(())
    }
}

impl PrinterBackend for Backend {
    fn open_properties(&mut self, _printer_index: usize) -> i32 {
        self.duplex
    }

    fn select_printer(&mut self, printer_index: usize) -> PrinterInfo {
        self.selected.push(printer_index);
        self.info.clone()
    }
}

fn dialog() -> PrintDialog {
    let mut dialog = PrintDialog::new(vec!["A".to_owned(), "B".to_owned()], 0, "Default");
    dialog
        .paper_choices
        .extend([PaperChoice::paper(9, "A4"), PaperChoice::paper(5, "Legal")]);
    dialog
}

fn backend() -> Backend {
    Backend {
        duplex: 1,
        selected: Vec::new(),
        info: PrinterInfo {
            location: "Office".to_owned(),
            papers: vec![PaperChoice::paper(5, "Legal"), PaperChoice::paper(9, "A4")],
        },
    }
}

#[test]
fn printer_properties_maps_supported_duplex_and_ignores_unsupported_value() {
    let mut dialog = dialog();
    let mut backend = backend();
    dialog.open_printer_properties(&mut backend);
    assert_eq!(dialog.duplex_selection, 3);

    backend.duplex = 0;
    dialog.open_printer_properties(&mut backend);
    assert_eq!(dialog.duplex_selection, 3);
}

#[test]
fn printer_switch_restores_supported_paper_code_and_updates_location() {
    let mut dialog = dialog();
    dialog.selected_paper = 2;
    let mut backend = backend();
    dialog.switch_printer(1, "Printer default", &mut backend);

    assert_eq!(backend.selected, vec![1]);
    assert_eq!(dialog.selected_printer, 1);
    assert_eq!(dialog.printer_location, "Office");
    assert_eq!(dialog.paper_choices[0].code, None);
    assert_eq!(dialog.paper_choices[dialog.selected_paper].code, Some(5));
}

#[test]
fn page_number_click_focuses_only_when_allowed_and_preserves_text() {
    let mut dialog = dialog();
    dialog.page_numbers = "1,3,5-12".to_owned();
    dialog.select_page_numbers(false);
    assert!(!dialog.page_numbers_focused);
    dialog.select_page_numbers(true);
    assert!(dialog.page_numbers_focused);
    assert_eq!(dialog.page_numbers, "1,3,5-12");
}

#[test]
fn collate_click_repaints_with_the_matching_complete_image_pair() {
    let mut dialog = dialog();
    dialog.replacement_preview_pair = true;
    dialog.set_collate(false);
    assert_eq!(dialog.copy_preview.kind, CopyPreviewKind::NonCollated);
    assert_eq!(dialog.copy_preview.source, CopyPreviewSource::Replacement);

    dialog.replacement_preview_pair = false;
    dialog.paint_copies_preview();
    assert_eq!(dialog.copy_preview.source, CopyPreviewSource::Embedded);
}

#[test]
fn print_mode_controls_paper_selection_and_prefers_supported_code_nine() {
    let mut dialog = dialog();
    dialog.set_print_mode(2);
    assert!(dialog.paper_selection_enabled);
    assert_eq!(dialog.paper_choices[dialog.selected_paper].code, Some(9));

    dialog.set_print_mode(0);
    assert!(!dialog.paper_selection_enabled);
    assert_eq!(dialog.selected_paper, 0);
}

#[test]
fn form_create_initializes_inputs_printer_preview_and_layout() {
    let mut dialog = dialog();
    dialog.collate = false;
    dialog.replacement_preview_pair = true;
    let mut backend = backend();

    dialog.form_create(
        vec!["Office A".to_owned(), "Office B".to_owned()],
        1,
        "Printer default",
        true,
        &mut backend,
    );

    assert!(dialog.page_numbers_key_filter_connected);
    assert!(dialog.copies_digits_only);
    assert_eq!(dialog.printer_names, ["Office A", "Office B"]);
    assert_eq!(backend.selected, [1]);
    assert_eq!(dialog.selected_printer, 1);
    assert_eq!(dialog.original_printer, 1);
    assert_eq!(dialog.printer_location, "Office");
    assert_eq!(dialog.paper_choices[0].code, None);
    assert_eq!(dialog.selected_paper, 0);
    assert_eq!(dialog.copy_preview.kind, CopyPreviewKind::NonCollated);
    assert_eq!(dialog.copy_preview.source, CopyPreviewSource::Replacement);
    assert!(dialog.children_mirrored);
}

#[test]
fn form_show_restores_saved_controls_and_supported_target_paper() {
    let mut dialog = dialog();
    let settings = SavedPrintSettings {
        copies: 4,
        collate: false,
        page_numbers: "1,3,5-7".to_owned(),
        print_mode: 1,
        target_paper_code: 5,
        print_pages_selection: 2,
        duplex: true,
    };

    dialog.form_show(&settings, 1);

    assert_eq!(dialog.copies, 4);
    assert!(!dialog.collate);
    assert_eq!(dialog.page_numbers, "1,3,5-7");
    assert_eq!(dialog.page_range_selection, PageRangeSelection::Numbers);
    assert_eq!(dialog.print_pages_selection, 2);
    assert_eq!(dialog.duplex_selection, 1);
    assert_eq!(dialog.order_selection, 1);
    assert_eq!(dialog.print_mode, 1);
    assert!(dialog.paper_selection_enabled);
    assert_eq!(dialog.paper_choices[dialog.selected_paper].code, Some(5));
}

#[test]
fn form_show_keeps_mode_default_when_saved_paper_is_unavailable() {
    let mut dialog = dialog();
    let settings = SavedPrintSettings {
        copies: 1,
        collate: true,
        page_numbers: String::new(),
        print_mode: 1,
        target_paper_code: 999,
        print_pages_selection: 0,
        duplex: false,
    };

    dialog.form_show(&settings, 0);

    assert_eq!(dialog.page_range_selection, PageRangeSelection::All);
    assert_eq!(dialog.paper_choices[dialog.selected_paper].code, Some(9));
}

#[test]
fn form_hide_selects_print_file_and_commits_controls() {
    let mut dialog = dialog();
    dialog.copies = 3;
    dialog.collate = false;
    dialog.page_range_selection = PageRangeSelection::Current;
    dialog.print_pages_selection = 2;
    dialog.duplex_selection = 1;
    dialog.print_mode = 2;
    dialog.selected_paper = 2;
    dialog.print_to_file = true;
    let mut settings = SavedPrintSettings {
        copies: 1,
        collate: true,
        page_numbers: "old".to_owned(),
        print_mode: 0,
        target_paper_code: 0x100,
        print_pages_selection: 0,
        duplex: false,
    };
    let mut host = HideHost {
        chosen_file: Some(PathBuf::from("report.tmp")),
        ..HideHost::default()
    };

    assert_eq!(
        dialog.form_hide(true, 7, &mut settings, &mut host),
        Ok(PrintDialogHideOutcome::Committed)
    );
    assert_eq!(
        host.calls,
        ["clear-file", "choose-file", "set-file:report.prn"]
    );
    assert_eq!(settings.copies, 3);
    assert!(!settings.collate);
    assert_eq!(settings.page_numbers, "7");
    assert_eq!(settings.print_pages_selection, 2);
    assert!(settings.duplex);
    assert_eq!(settings.print_mode, 2);
    assert_eq!(settings.target_paper_code, 5);
}

#[test]
fn form_hide_cancelled_file_picker_skips_saved_setting_writes() {
    let mut dialog = dialog();
    dialog.print_to_file = true;
    let mut settings = SavedPrintSettings {
        copies: 9,
        collate: false,
        page_numbers: "unchanged".to_owned(),
        print_mode: 2,
        target_paper_code: 5,
        print_pages_selection: 1,
        duplex: true,
    };
    let original = settings.clone();
    let mut host = HideHost::default();

    assert_eq!(
        dialog.form_hide(true, 4, &mut settings, &mut host),
        Ok(PrintDialogHideOutcome::CancelledFileSelection)
    );
    assert_eq!(settings, original);
    assert_eq!(host.calls, ["clear-file", "choose-file"]);
}

#[test]
fn form_hide_rejection_restores_original_printer_only() {
    let dialog = PrintDialog::new(vec!["A".to_owned()], 3, "Default");
    let mut settings = SavedPrintSettings {
        copies: 1,
        collate: true,
        page_numbers: String::new(),
        print_mode: 0,
        target_paper_code: 0x100,
        print_pages_selection: 0,
        duplex: false,
    };
    let original = settings.clone();
    let mut host = HideHost::default();

    assert_eq!(
        dialog.form_hide(false, 1, &mut settings, &mut host),
        Ok(PrintDialogHideOutcome::Rejected)
    );
    assert_eq!(settings, original);
    assert_eq!(host.calls, ["restore-printer:3"]);
}

#[test]
fn printer_row_preserves_recovered_icon_and_text_layout() {
    let dialog = dialog();

    assert_eq!(
        dialog.printer_row(1),
        Some(PrinterRowPresentation {
            label: "B",
            icon_index: 2,
            fill_background: true,
            icon_offset: [2, 0],
            text_offset_after_icon: [8, 1],
        })
    );
}

#[test]
fn printer_row_returns_none_for_invalid_index() {
    assert_eq!(dialog().printer_row(2), None);
}

#[test]
fn page_number_enter_selects_custom_range_and_preserves_text() {
    let mut dialog = dialog();
    dialog.page_numbers = "2,4-6".to_owned();

    dialog.enter_page_numbers();

    assert_eq!(dialog.page_range_selection, PageRangeSelection::Numbers);
    assert_eq!(dialog.page_numbers, "2,4-6");
}

#[test]
fn f1_requests_print_dialog_context_help() {
    let mut dialog = dialog();

    assert!(dialog.handle_key(PrintDialogKey::F1));
    assert!(dialog.context_help_requested);
}

#[test]
fn unrelated_key_is_a_no_op() {
    let mut dialog = dialog();
    dialog.context_help_requested = true;

    assert!(!dialog.handle_key(PrintDialogKey::Other));
    assert!(dialog.context_help_requested);
}

#[test]
fn print_mode_row_uses_row_icon_and_recovered_layout() {
    assert_eq!(
        PrintDialog::print_mode_row(2, "Fit to paper"),
        PrintModeRowPresentation {
            label: "Fit to paper",
            icon_index: 2,
            fill_background: true,
            icon_offset: [2, 1],
            text_offset: [74, 10],
        }
    );
}

#[test]
fn update_routes_every_print_dialog_message() {
    let mut dialog = dialog();

    drop(dialog.update(Message::PageNumbersSelected));
    drop(dialog.update(Message::PageNumbersFocused));
    drop(dialog.update(Message::CollateChanged(false)));
    drop(dialog.update(Message::PrintModeChanged(2)));
    drop(dialog.update(Message::KeyPressed(PrintDialogKey::F1)));

    assert_eq!(dialog.page_range_selection, PageRangeSelection::Numbers);
    assert!(dialog.page_numbers_focused);
    assert!(!dialog.collate);
    assert_eq!(dialog.print_mode, 2);
    assert!(dialog.context_help_requested);
}
