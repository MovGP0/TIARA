use super::{OptimizationParameter, OptimizationSettings, OrderedRange, RangeError, SearchMethod};

#[test]
fn pattern_search_clamps_each_value_to_its_own_bounds() {
    let mut settings = OptimizationSettings {
        method: SearchMethod::Pattern,
        parameters: vec![
            OptimizationParameter {
                name: "low".to_owned(),
                lower_bound: 1.0,
                upper_bound: 2.0,
                value: 0.0,
            },
            OptimizationParameter {
                name: "high".to_owned(),
                lower_bound: 3.0,
                upper_bound: 4.0,
                value: 5.0,
            },
        ],
        ..OptimizationSettings::default()
    };

    settings.clamp_pattern_parameters();

    assert!((settings.parameters[0].value - 1.0).abs() <= f64::EPSILON);
    assert!((settings.parameters[1].value - 4.0).abs() <= f64::EPSILON);
}

#[test]
fn frequency_range_enforces_all_three_recovered_limits() {
    let valid = OrderedRange {
        points: 10,
        start: 1.0,
        end: 2.0,
    };
    assert_eq!(valid.validate_frequency(), Ok(valid));
    assert_eq!(
        OrderedRange {
            points: 10,
            start: 0.0,
            end: 2.0,
        }
        .validate_frequency(),
        Err(RangeError::Frequency)
    );
    assert_eq!(
        OrderedRange {
            points: 10,
            start: 2.0,
            end: 1.0,
        }
        .validate_frequency(),
        Err(RangeError::Frequency)
    );
}
