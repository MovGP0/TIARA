use super::*;

fn range(start: f64, stop: f64, numeric_format: u16, unit: &str) -> ConfiguredSourceRange {
    ConfiguredSourceRange {
        start,
        stop,
        numeric_format,
        unit: Some(unit.to_owned()),
    }
}

#[test]
fn selector_zero_returns_primary_and_enabled_secondary_ranges() {
    let configuration = SourceRangeConfiguration {
        primary: range(-10.0, 10.0, 3, "Voltage"),
        secondary: range(0.0, 0.25, 7, "Current"),
        secondary_enabled: true,
    };

    let ranges = read_configured_source_ranges(&configuration, 0).unwrap();

    assert_eq!(
        ranges.primary,
        Some(SourceRange {
            start: -10.0,
            stop: 10.0,
            numeric_format: 3,
            unit: "Voltage".to_owned(),
        })
    );
    assert_eq!(
        ranges.secondary,
        Some(SourceRange {
            start: 0.0,
            stop: 0.25,
            numeric_format: 7,
            unit: "Current".to_owned(),
        })
    );
}

#[test]
fn disabled_secondary_range_is_omitted_without_hiding_primary() {
    let configuration = SourceRangeConfiguration {
        primary: range(1.0, 2.0, 4, "primary"),
        secondary: range(3.0, 4.0, 5, "secondary"),
        secondary_enabled: false,
    };

    let ranges = read_configured_source_ranges(&configuration, 0).unwrap();

    assert!(ranges.primary.is_some());
    assert_eq!(ranges.secondary, None);
}

#[test]
fn missing_units_omit_only_their_ranges() {
    let configuration = SourceRangeConfiguration {
        primary: ConfiguredSourceRange {
            start: 1.0,
            stop: 2.0,
            numeric_format: 4,
            unit: None,
        },
        secondary: range(3.0, 4.0, 5, "secondary"),
        secondary_enabled: true,
    };

    let ranges = read_configured_source_ranges(&configuration, 0).unwrap();

    assert_eq!(ranges.primary, None);
    assert!(ranges.secondary.is_some());
}

#[test]
fn nonzero_selector_does_not_read_or_synthesize_ranges() {
    let configuration = SourceRangeConfiguration {
        primary: range(1.0, 2.0, 4, "primary"),
        secondary: range(3.0, 4.0, 5, "secondary"),
        secondary_enabled: true,
    };

    assert_eq!(read_configured_source_ranges(&configuration, 1), None);
    assert_eq!(
        read_configured_source_ranges(&configuration, u32::MAX),
        None
    );
}
