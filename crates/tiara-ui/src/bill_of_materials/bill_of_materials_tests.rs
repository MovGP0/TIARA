use super::*;
use std::cell::RefCell;
use std::rc::Rc;

fn record(label: &str, value: &str, footprint: &str, parameters: [&str; 4]) -> ComponentRecord {
    ComponentRecord {
        eligible: true,
        fields: [
            label.to_owned(),
            value.to_owned(),
            footprint.to_owned(),
            parameters[0].to_owned(),
            parameters[1].to_owned(),
            parameters[2].to_owned(),
            parameters[3].to_owned(),
        ],
    }
}

#[test]
fn tab_field_parser_consumes_separator_or_complete_remainder() {
    let mut source = "one\ttwo\tthree".to_owned();

    assert_eq!(take_first_tab_field(&mut source), "one");
    assert_eq!(source, "two\tthree");
    assert_eq!(take_first_tab_field(&mut source), "two");
    assert_eq!(take_first_tab_field(&mut source), "three");
    assert!(source.is_empty());
}

#[test]
fn form_create_initializes_headers_labels_ordering_help_and_report_binding() {
    let initialization = initialize_form(["Tolerance", "Power", "Voltage", "Comment"]);

    assert_eq!(
        initialization.grid_headers,
        [
            "#",
            "Quantity",
            "Label",
            "Value",
            "Footprint",
            "Tolerance",
            "Power",
            "Voltage",
            "Comment",
        ]
    );
    assert_eq!(
        initialization.parameter_checkbox_captions,
        ["&1: Tolerance", "&2: Power", "&3: Voltage", "&4: Comment",]
    );
    assert_eq!(initialization.order_by_fields, OrderBy::ALL);
    assert!(initialization.order_by_fields.contains(&OrderBy::Footprint));
    assert_eq!(initialization.selected_order_by, OrderBy::Value);
    assert_eq!(initialization.help_context, HELP_CONTEXT);
    assert_eq!(initialization.report_data_binding, "QRListForm.ReportDS");

    let window = Window::default();
    assert_eq!(window.settings().order_by, OrderBy::Value);
    assert_eq!(
        window.form_initialization(),
        &initialize_form(DEFAULT_PARAMETER_NAMES)
    );
}

#[test]
fn form_destroy_releases_owned_helpers_in_recovered_order() {
    struct DropProbe {
        name: &'static str,
        events: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Drop for DropProbe {
        fn drop(&mut self) {
            self.events.borrow_mut().push(self.name);
        }
    }

    let events = Rc::new(RefCell::new(Vec::new()));
    let row_storage = DropProbe {
        name: "row-storage",
        events: Rc::clone(&events),
    };
    let report_adapter = DropProbe {
        name: "report-adapter",
        events: Rc::clone(&events),
    };

    destroy_form_resources(row_storage, report_adapter);

    assert_eq!(*events.borrow(), ["row-storage", "report-adapter"]);
}

#[test]
fn generator_sorts_single_rows_and_cleans_only_space_comma_fields() {
    let records = [
        record("R2", " , , ", "0603", ["x,y", "", "", ""]),
        record("R1", "10k", "0603", ["", "", "", ""]),
    ];
    let settings = ReportSettings {
        included_fields: [true, true, false, true, false, false, false],
        ..ReportSettings::default()
    };

    assert_eq!(
        generate_report_rows(&records, &settings),
        ["1\tR1\t10k\t", "1\tR2\t\tx,y"]
    );
}

#[test]
fn grouped_generator_counts_equal_selected_rows_and_skips_ineligible_records() {
    let mut skipped = record("R1", "10k", "0603", ["", "", "", ""]);
    skipped.eligible = false;
    let records = [
        record("R1", "10k", "0603", ["", "", "", ""]),
        record("R1", "10k", "0603", ["", "", "", ""]),
        record("C1", "1u", "0603", ["", "", "", ""]),
        skipped,
    ];
    let settings = ReportSettings {
        single_component_per_line: false,
        included_fields: [true, true, false, false, false, false, false],
        ..ReportSettings::default()
    };

    assert_eq!(
        generate_report_rows(&records, &settings),
        ["1\tC1\t1u", "2\tR1\t10k"]
    );
}

#[test]
fn rebuild_keeps_parameter_four_internal_but_leaves_visible_cell_empty() {
    let mut window = Window::new(
        vec![record("U1", "MCU", "QFN", ["A", "B", "C", "D"])],
        PathBuf::from("install"),
    );
    window.update(Message::CreatePressed);

    assert_eq!(window.generated_rows()[0], "1\tU1\tMCU\tQFN\tA\tB\tC\tD");
    assert_eq!(
        window.grid().headers.last().map(String::as_str),
        Some("Parameter 4")
    );
    assert_eq!(window.grid().rows[0].last().map(String::as_str), Some(""));
    assert_eq!(window.grid().row_count(), 2);
    assert!(window.save_enabled());
    assert!(window.print_enabled());
}

#[test]
fn empty_rebuild_keeps_two_grid_rows_and_disables_output_actions() {
    let window = Window::default();

    assert_eq!(window.grid().row_count(), 2);
    assert!(window.generated_rows().is_empty());
    assert!(!window.save_enabled());
    assert!(!window.print_enabled());
}

#[test]
fn save_text_uses_accumulated_headers_and_numbered_internal_rows() -> io::Result<()> {
    let headers = vec!["#".to_owned(), "Quantity".to_owned(), "Label".to_owned()];
    let rows = vec!["2\tR1".to_owned()];
    let mut output = Vec::new();

    write_report_text(&mut output, &headers, &rows)?;

    assert_eq!(
        String::from_utf8(output).map_err(io::Error::other)?,
        "#\t\r\n#\tQuantity\t\r\n#\tQuantity\tLabel\t\r\n1.\t2\tR1\r\n"
    );
    Ok(())
}

#[test]
fn save_report_skips_empty_data_and_writes_or_reports_real_file_paths() -> io::Result<()> {
    let folder = std::env::current_dir()?
        .join(".temp")
        .join(format!("bill-of-materials-save-{}", std::process::id()));
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    std::fs::create_dir_all(&folder)?;
    let path = folder.join("report.txt");

    Window::default().save_report(&path)?;
    assert!(!path.exists());

    let populated = Window::new(
        vec![record("R1", "10k", "0603", ["", "", "", ""])],
        PathBuf::new(),
    );
    populated.save_report(&path)?;
    let contents = std::fs::read_to_string(&path)?;
    assert!(contents.contains("1.\t1\tR1\t10k"));
    assert!(
        populated
            .save_report(&folder.join("missing/report.txt"))
            .is_err()
    );

    std::fs::remove_dir_all(folder)?;
    Ok(())
}

#[test]
fn save_and_dialog_cancellation_are_noops_for_empty_or_missing_paths() {
    let mut window = Window::default();
    window.update(Message::SavePressed);
    window.update(Message::SavePathSelected(None));

    assert!(!window.save_dialog_requested());
    assert!(window.take_save_request().is_none());
}

#[test]
fn print_wrapper_reenables_only_after_normal_report_return() {
    let mut window = Window::new(
        vec![record("R1", "10k", "0603", ["", "", "", ""])],
        PathBuf::new(),
    );
    window.update(Message::PrintPressed);
    assert!(!window.print_enabled());
    assert!(window.take_report_request().is_some());

    window.update(Message::ReportCompleted(Err("report failed".to_owned())));
    assert!(!window.print_enabled());
    assert_eq!(window.last_error(), Some("report failed"));

    window.update(Message::CreatePressed);
    window.update(Message::PrintPressed);
    window.update(Message::ReportCompleted(Ok(())));
    assert!(window.print_enabled());
}

#[derive(Default)]
struct Presenter {
    calls: Vec<&'static str>,
}

impl ReportPresenter for Presenter {
    type Error = &'static str;

    fn prepare(&mut self) -> Result<(), Self::Error> {
        self.calls.push("prepare");
        Ok(())
    }

    fn present(&mut self) -> Result<(), Self::Error> {
        self.calls.push("present");
        Ok(())
    }

    fn defer(&mut self) -> Result<(), Self::Error> {
        self.calls.push("defer");
        Ok(())
    }
}

#[test]
fn show_report_prepares_when_needed_and_defers_while_busy() -> Result<(), &'static str> {
    let mut presenter = Presenter::default();
    assert_eq!(
        show_report(ReportState::NeedsPreparation, &mut presenter)?,
        ReportPresentation::Presented
    );
    assert_eq!(presenter.calls, ["prepare", "present"]);

    presenter.calls.clear();
    assert_eq!(
        show_report(ReportState::Busy, &mut presenter)?,
        ReportPresentation::Deferred
    );
    assert_eq!(presenter.calls, ["defer"]);
    Ok(())
}

#[derive(Default)]
struct Help {
    resolved: Option<PathBuf>,
    opened: Option<(PathBuf, u32)>,
}

impl HelpAdapter for Help {
    fn resolve_localized_file(&mut self, base_help_file: &Path) -> PathBuf {
        self.resolved = Some(base_help_file.to_owned());
        base_help_file.with_file_name("TINA_DE.CHM")
    }

    fn open_context(&mut self, help_file: &Path, context: u32) {
        self.opened = Some((help_file.to_owned(), context));
    }
}

#[test]
fn help_uses_localized_resolver_and_fixed_lom_context() {
    let mut help = Help::default();
    open_bill_of_materials_help(Path::new("install"), &mut help);

    assert_eq!(help.resolved, Some(PathBuf::from("install/TINA.CHM")));
    assert_eq!(
        help.opened,
        Some((PathBuf::from("install/TINA_DE.CHM"), HELP_CONTEXT))
    );
}

#[test]
fn close_sets_modal_cancel_without_changing_report() {
    let mut window = Window::new(
        vec![record("R1", "10k", "0603", ["", "", "", ""])],
        PathBuf::new(),
    );
    let rows = window.generated_rows().to_vec();

    window.update(Message::ClosePressed);

    assert_eq!(window.modal_result(), Some(ModalResult::Cancel));
    assert_eq!(window.generated_rows(), rows);
}

#[test]
fn update_routes_all_report_settings_save_and_help_messages() {
    let mut window = Window::new(
        vec![record("R1", "10k", "0603", ["1%", "0.1W", "50V", ""])],
        PathBuf::from("install"),
    );

    window.update(Message::SingleComponentChanged(false));
    window.update(Message::EliminateExtraCommasChanged(false));
    for field in ReportField::ALL {
        window.update(Message::IncludeFieldChanged(field, false));
    }
    for order in OrderBy::ALL {
        window.update(Message::OrderByChanged(order));
    }
    assert!(!window.settings().single_component_per_line);
    assert!(!window.settings().eliminate_extra_commas);
    assert_eq!(window.settings().included_fields, [false; 7]);
    assert_eq!(window.settings().order_by, OrderBy::Parameter4);

    window.update(Message::SavePressed);
    assert!(window.save_dialog_requested());
    window.update(Message::SavePathSelected(Some(PathBuf::from("report.txt"))));
    assert_eq!(
        window.take_save_request(),
        Some(PathBuf::from("report.txt"))
    );

    window.update(Message::HelpPressed);
    assert_eq!(
        window.take_help_request(),
        Some(HelpRequest {
            base_help_file: PathBuf::from("install/TINA.CHM"),
            context: HELP_CONTEXT,
        })
    );
}

#[test]
fn order_labels_and_view_cover_every_open_and_closed_state() {
    assert_eq!(
        OrderBy::ALL.map(|order| order.to_string()),
        [
            "Label",
            "Value",
            "Footprint",
            "Parameter 1",
            "Parameter 2",
            "Parameter 3",
            "Parameter 4",
        ]
    );

    let empty = Window::default();
    drop(empty.view());

    let mut populated = Window::new(
        vec![record("R1", "10k", "0603", ["", "", "", ""])],
        PathBuf::new(),
    );
    drop(populated.view());
    populated.update(Message::ClosePressed);
    drop(populated.view());
}
