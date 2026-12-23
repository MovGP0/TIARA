use super::*;

fn record(label: &str, value: &str, footprint: &str) -> ComponentRecord {
    ComponentRecord {
        eligible: true,
        fields: [
            label.into(),
            value.into(),
            footprint.into(),
            "A".into(),
            "B".into(),
            "C".into(),
            "D".into(),
        ],
    }
}

#[test]
fn parser_consumes_unicode_fields_and_the_last_remainder() {
    let mut source = "Ω\tµF\t".to_owned();
    assert_eq!(take_first_tab_field(&mut source), "Ω");
    assert_eq!(take_first_tab_field(&mut source), "µF");
    assert_eq!(take_first_tab_field(&mut source), "");
    assert!(source.is_empty());
}

#[test]
fn grouping_counts_eligible_records_by_selected_fields_and_orders_by_value() {
    let mut excluded = record("Ignored", "10k", "0603");
    excluded.eligible = false;
    let records = [
        record("R2", "10k", "0603"),
        record("R1", "1k", "0603"),
        record("R3", "10k", "0603"),
        excluded,
    ];
    let settings = ReportSettings {
        single_component_per_line: false,
        included_fields: [false, true, true, false, false, false, false],
        order_by: OrderBy::Value,
        ..ReportSettings::default()
    };
    assert_eq!(
        generate_report_rows(&records, &settings),
        ["2\t10k\t0603", "1\t1k\t0603"]
    );
    let without_fields = ReportSettings {
        included_fields: [false; 7],
        ..settings
    };
    let eligible = records.iter().filter(|record| record.eligible).count();
    assert_eq!(
        generate_report_rows(&records, &without_fields),
        [format!("{eligible}\t")]
    );
}

#[test]
fn single_rows_sort_by_label_and_only_comma_space_fields_are_cleaned() {
    let records = [record("R2", " , , ", "0603"), record("R1", "1,2", "0603")];
    let settings = ReportSettings {
        included_fields: [true, true, false, false, false, false, false],
        ..ReportSettings::default()
    };
    assert_eq!(
        generate_report_rows(&records, &settings),
        ["1\tR1\t1,2", "1\tR2\t"]
    );
    let retained = ReportSettings {
        eliminate_extra_commas: false,
        ..settings
    };
    assert_eq!(generate_report_rows(&records, &retained)[1], "1\tR2\t , , ");
}

#[test]
fn grid_keeps_recovered_parameter_four_limit_without_losing_internal_output() {
    let settings = ReportSettings::default();
    let rows = generate_report_rows(&[record("U1", "MCU", "QFN")], &settings);
    let grid = build_report_grid(&rows, &settings);
    assert_eq!(grid.headers.len(), 2 + ReportField::ALL.len());
    assert_eq!(
        grid.rows[0],
        ["1", "1", "U1", "MCU", "QFN", "A", "B", "C", ""]
    );
    assert!(rows[0].ends_with("\tD"));
    let only_four = ReportSettings {
        included_fields: [false, false, false, false, false, false, true],
        ..settings
    };
    let rows = generate_report_rows(&[record("U1", "MCU", "QFN")], &only_four);
    let grid = build_report_grid(&rows, &only_four);
    assert_eq!(grid.headers, ["#", "Quantity", "Parameter 4"]);
    assert_eq!(grid.rows[0], ["1", "1", ""]);
    assert_eq!(rows, ["1\tD"]);
    assert_eq!(build_report_grid(&[], &only_four).row_count(), 2);
}

#[test]
fn text_output_retains_accumulated_headers_numbering_tabs_and_crlf() -> io::Result<()> {
    let mut output = Vec::new();
    write_report_text(
        &mut output,
        &["#".into(), "Quantity".into(), "Label".into()],
        &["2\tR1".into()],
    )?;
    assert_eq!(
        output,
        b"#\t\r\n#\tQuantity\t\r\n#\tQuantity\tLabel\t\r\n1.\t2\tR1\r\n"
    );
    Ok(())
}

struct FailingWriter {
    output: Vec<u8>,
    remaining: usize,
}

impl Write for FailingWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.remaining == 0 {
            return Err(io::Error::other("Output full"));
        }
        let count = bytes.len().min(self.remaining);
        self.output.extend_from_slice(&bytes[..count]);
        self.remaining -= count;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn writer_failure_propagates_without_rolling_back_previous_output() {
    let mut writer = FailingWriter {
        output: Vec::new(),
        remaining: 7,
    };
    let error = write_report_text(
        &mut writer,
        &["#".into(), "Quantity".into()],
        &["1\tR1".into()],
    );
    assert!(error.is_err());
    assert_eq!(writer.output, b"#\t\r\n#\tQ");
}

#[test]
fn report_port_checks_grid_identity_and_keeps_blank_cells() -> io::Result<()> {
    let bytes = b"#\t\r\n#\tQuantity\t\r\n#\tQuantity\tLabel\t\r\n1.\t3\t\r\n";
    let mut grid = ReportText.import(bytes)?;
    assert_eq!(grid.rows[0], ["1", "3", ""]);
    let mut saved = Vec::new();
    ReportText.export(&grid, &mut saved)?;
    assert_eq!(saved, bytes);
    grid.rows[0][0] = "2".into();
    assert!(ReportText.to_record(&grid).is_err());
    Ok(())
}
