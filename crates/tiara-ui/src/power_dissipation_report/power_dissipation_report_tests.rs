use super::*;

fn record(
    name: &str,
    role_code: u8,
    role_text: &str,
    reported: f64,
    reference: f64,
) -> PowerReportRecord {
    PowerReportRecord {
        display_name: name.to_owned(),
        power_role_code: role_code,
        power_role_text: role_text.to_owned(),
        reported_power_watts: reported,
        state_code: 1,
        state_text: "State".to_owned(),
        reference_power_watts: reference,
    }
}

#[test]
fn rebuild_filters_non_power_records_and_sorts_by_role() {
    let mut window = Window::new(
        vec![
            record("plain", 0, "None", 2.0, 4.0),
            record("source", 3, "Source", 3.0, 6.0),
            record("loss", 1, "Loss", 1.0, 2.0),
        ],
        2,
    );

    assert_eq!(window.rows.len(), 2);
    assert_eq!(window.rows[0].cells[0], "loss");
    assert_eq!(window.rows[1].cells[0], "source");
    assert!(window.filter_enabled());

    window.change_show_all_filter(true);
    assert_eq!(window.rows.len(), 3);
}

#[test]
fn zero_denominators_leave_percentage_cells_empty() {
    let window = Window::new(vec![record("zero", 3, "Source", 1.0, 0.0)], 2);

    assert_eq!(window.rows[0].cells[3], "");
    assert_eq!(window.rows[0].cells[6], "");
}

#[test]
fn export_keeps_source_order_and_has_seven_fields_without_a_header() {
    let window = Window::new(
        vec![
            record("second", 2, "Sink", 2.0, 4.0),
            record("first", 1, "Loss", 1.0, 2.0),
        ],
        2,
    );
    let lines = window.export_lines();

    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("second\tSink\t"));
    assert!(lines[1].starts_with("first\tLoss\t"));
    assert_eq!(lines[0].split('\t').count(), 7);
    assert!(!lines[0].contains("Component"));
}

#[test]
fn tsv_writer_uses_windows_line_endings_and_period_decimals() -> std::io::Result<()> {
    let window = Window::new(vec![record("part", 1, "Loss", 1.25, 2.5)], 2);
    let mut bytes = Vec::new();

    write_export_lines(&mut bytes, &window.export_lines())?;

    let text = String::from_utf8(bytes).map_err(std::io::Error::other)?;
    assert!(text.contains("1.25"));
    assert!(text.ends_with("\r\n"));
    Ok(())
}

#[test]
fn canceled_export_and_close_do_not_write_or_retain_report_state() {
    let mut window = Window::new(vec![record("part", 1, "Loss", 1.0, 2.0)], 2);

    let _task = window.update(Message::ExportPathSelected(None));
    assert!(window.last_export_path.is_none());
    assert!(window.last_error.is_none());

    window.close_and_release();
    assert!(window.released());
    assert!(window.records.is_empty());
    assert!(window.rows().is_empty());
}

#[test]
fn owner_load_derives_role_totals_precision_and_header() {
    let records = vec![
        record("input", 1, "Loss", 4.0, 5.0),
        record("load", 2, "Sink", 3.0, 4.0),
        record("other", 3, "Source", 9.0, 10.0),
    ];
    assert_eq!(
        calculate_power_totals(&records),
        PowerTotals {
            input_watts: 4.0,
            load_watts: 3.0,
        }
    );

    let window = Window::new(records, 1);

    assert!((window.total_input_watts - 4.0).abs() < f64::EPSILON);
    assert!((window.total_load_watts - 3.0).abs() < f64::EPSILON);
    assert!(window.header_text.contains("Efficiency: 75%"));
    assert!(window.header_text.contains("Total input: 4 W"));
}

#[test]
fn fixed_header_click_toggles_direction_and_non_header_click_is_a_noop() {
    let mut window = Window::new(
        vec![
            record("a", 1, "Loss", 1.0, 2.0),
            record("b", 1, "Loss", 3.0, 4.0),
        ],
        2,
    );

    window.fixed_cell_click(SortColumn::ReportedPower, 1);
    assert_eq!(window.rows[0].cells[0], "a");

    window.fixed_cell_click(SortColumn::ReportedPower, 0);
    assert_eq!(window.rows[0].cells[0], "a");
    window.fixed_cell_click(SortColumn::ReportedPower, 0);
    assert_eq!(window.rows[0].cells[0], "b");
}

#[test]
fn state_rank_uses_three_localized_entries_and_returns_three_for_unknown() {
    let order = ["On".to_owned(), "Off".to_owned(), "Other".to_owned()];

    assert_eq!(state_sort_rank("On", &order), 0);
    assert_eq!(state_sort_rank("Other", &order), 2);
    assert_eq!(state_sort_rank("Unknown", &order), 3);
}

#[test]
fn close_lifecycle_selects_release_and_clears_sort_and_header_state() {
    let mut window = Window::new(vec![record("part", 1, "Loss", 1.0, 2.0)], 2);

    assert_eq!(window.select_close_action(), CloseAction::Release);
    window.destroy_report_state();

    assert!(window.released());
    assert!(window.header_text.is_empty());
    assert_eq!(window.sort_column, SortColumn::Component);
}

#[test]
fn draw_presentation_styles_headers_alignment_and_state_values() {
    let mut positive = record("positive", 1, "Loss", 1.0, 2.0);
    positive.state_code = 1;
    positive.state_text = "On".to_owned();
    let mut alert = record("alert", 1, "Loss", 1.0, 2.0);
    alert.state_code = 0;
    alert.state_text = "Off".to_owned();
    let mut neutral = record("neutral", 1, "Loss", 1.0, 2.0);
    neutral.state_code = 2;
    neutral.state_text = "Other".to_owned();
    let window = Window::new(vec![positive, alert, neutral], 2);

    assert_eq!(
        window.cell_presentation(SortColumn::Component, 0),
        CellPresentation {
            alignment: CellAlignment::Center,
            tone: CellTone::Default,
            bold: true,
            sort_indicator: SortIndicator::Ascending,
        }
    );
    assert_eq!(
        window.cell_presentation(SortColumn::Component, 1).alignment,
        CellAlignment::Left
    );
    assert_eq!(
        window
            .cell_presentation(SortColumn::ReportedPower, 1)
            .alignment,
        CellAlignment::Right
    );
    assert_eq!(
        window.cell_presentation(SortColumn::State, 1).tone,
        CellTone::Positive
    );
    assert_eq!(
        window.cell_presentation(SortColumn::State, 2).tone,
        CellTone::Alert
    );
    assert_eq!(
        window.cell_presentation(SortColumn::State, 3).tone,
        CellTone::Default
    );
}

#[test]
fn sort_columns_and_optional_numbers_cover_every_comparison_kind() {
    let columns = [
        (SortColumn::Component, 0),
        (SortColumn::PowerRole, 1),
        (SortColumn::ReportedPower, 2),
        (SortColumn::InputShare, 3),
        (SortColumn::State, 4),
        (SortColumn::ReferencePower, 5),
        (SortColumn::Loss, 6),
    ];
    for (column, expected) in columns {
        assert_eq!(column.index(), expected);
    }

    assert_eq!(
        compare_optional_number(Some(1.0), Some(2.0)),
        Ordering::Less
    );
    assert_eq!(compare_optional_number(Some(1.0), None), Ordering::Less);
    assert_eq!(compare_optional_number(None, Some(1.0)), Ordering::Greater);
    assert_eq!(compare_optional_number(None, None), Ordering::Equal);
}

#[test]
fn view_builds_rows_indicators_status_messages_and_released_state() {
    let mut positive = record("positive", 1, "Loss", 1.0, 2.0);
    positive.state_code = 1;
    positive.state_text = "On".to_owned();
    let mut alert = record("alert", 1, "Loss", 1.0, 2.0);
    alert.state_code = 0;
    alert.state_text = "Off".to_owned();
    let mut neutral = record("neutral", 1, "Loss", 1.0, 2.0);
    neutral.state_code = 2;
    neutral.state_text = "Other".to_owned();
    let mut window = Window::new(vec![positive, alert, neutral], 2);
    window.last_export_path = Some(PathBuf::from("report.tsv"));
    window.last_error = Some("export failed".to_owned());

    drop(window.view());
    window.sort_report(SortColumn::Component, SortDirection::Descending);
    drop(window.view());

    let disabled_filter = Window::new(vec![record("plain", 0, "None", 1.0, 2.0)], 2);
    drop(disabled_filter.view());

    window.destroy_report_state();
    drop(window.view());
}

#[test]
fn update_routes_every_power_report_message() {
    let mut window = Window::new(vec![record("part", 1, "Loss", 1.0, 2.0)], 2);

    drop(window.update(Message::ShowAllChanged(true)));
    drop(window.update(Message::ExportPressed));
    drop(window.update(Message::ExportPathSelected(None)));
    drop(
        window.update(Message::ExportPathSelected(Some(PathBuf::from(
            "report.tsv",
        )))),
    );
    drop(window.update(Message::ExportCompleted(Ok(PathBuf::from("saved.tsv")))));
    drop(window.update(Message::ExportCompleted(Err("export failed".to_owned()))));
    drop(window.update(Message::SortColumnPressed(SortColumn::Loss)));
    drop(window.update(Message::ClosePressed));

    assert!(window.released());
}

#[test]
fn export_file_wrapper_writes_lines_and_reports_create_errors() {
    let temporary_directory = PathBuf::from(".temp");
    std::fs::create_dir_all(&temporary_directory).expect("temporary directory should be created");
    let path = temporary_directory.join(format!("power-report-export-{}.tsv", std::process::id()));
    let lines = vec!["one".to_owned(), "two".to_owned()];

    assert_eq!(write_export_file(path.clone(), &lines), Ok(path.clone()));
    assert_eq!(
        std::fs::read_to_string(&path).expect("export should be readable"),
        "one\r\ntwo\r\n"
    );
    std::fs::remove_file(&path).expect("temporary export should be removed");

    let missing_parent = temporary_directory
        .join(format!("missing-{}", std::process::id()))
        .join("report.tsv");
    assert!(write_export_file(missing_parent, &lines).is_err());
}
