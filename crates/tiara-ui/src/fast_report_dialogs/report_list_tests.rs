use super::*;

#[test]
fn eof_is_true_only_at_exact_item_count() {
    assert!(!report_data_eof(3, 4));
    assert!(report_data_eof(4, 4));
    assert!(!report_data_eof(5, 4));
}

#[test]
fn first_always_selects_row_one() {
    let mut current_row = -3;

    report_data_first(&mut current_row);
    assert_eq!(current_row, 1);

    current_row = 9;
    report_data_first(&mut current_row);
    assert_eq!(current_row, 1);

    report_data_first(&mut current_row);
    assert_eq!(current_row, 1);
}

#[test]
fn value_provider_maps_every_recovered_field() {
    let rows = [[
        "2".to_owned(),
        "R1".to_owned(),
        "10 kOhm".to_owned(),
        "0603".to_owned(),
        "P1".to_owned(),
        "P2".to_owned(),
        "P3".to_owned(),
        "P4".to_owned(),
    ]];

    assert_eq!(
        report_data_value(&rows, 1, "index"),
        Some(ReportDataValue::Index(1))
    );
    for (field, value) in [
        ("quantity", "2"),
        ("label", "R1"),
        ("value", "10 kOhm"),
        ("footprint", "0603"),
        ("parameter1", "P1"),
        ("parameter2", "P2"),
        ("parameter3", "P3"),
        ("parameter4", "P4"),
    ] {
        assert_eq!(
            report_data_value(&rows, 1, field),
            Some(ReportDataValue::Text(value))
        );
    }
}

#[test]
fn value_provider_preserves_missing_and_unknown_behavior() {
    let rows: [[String; 8]; 0] = [];

    assert_eq!(
        report_data_value(&rows, 1, "quantity"),
        Some(ReportDataValue::Text(""))
    );
    assert_eq!(
        report_data_value(&rows, 0, "parameter4"),
        Some(ReportDataValue::Text(""))
    );
    assert_eq!(report_data_value(&rows, 1, "Quantity"), None);
    assert_eq!(report_data_value(&rows, 1, "unknown"), None);
}

#[test]
fn next_advances_without_clamping_and_preserves_integer_wraparound() {
    let mut current_row = 1;

    report_data_next(&mut current_row);
    assert_eq!(current_row, 2);

    current_row = i32::MAX;
    report_data_next(&mut current_row);
    assert_eq!(current_row, i32::MIN);
}

#[test]
fn prior_decrements_without_clamping_and_preserves_integer_wraparound() {
    let mut current_row = 2;

    report_data_prior(&mut current_row);
    assert_eq!(current_row, 1);

    current_row = i32::MIN;
    report_data_prior(&mut current_row);
    assert_eq!(current_row, i32::MAX);
}
