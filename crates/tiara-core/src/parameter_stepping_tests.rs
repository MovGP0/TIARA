use super::{
    LogarithmicInterpretation, ParameterStepRecord, StepValidationError, SweepMode,
    calculate_sweep_value,
};

fn assert_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1.0e-12,
        "{actual} != {expected}"
    );
}

#[test]
fn fun_017c58f0_returns_start_when_interval_count_is_zero() {
    assert_eq!(
        calculate_sweep_value(
            4.5,
            90.0,
            &[],
            0,
            20,
            SweepMode::List,
            LogarithmicInterpretation::DecadeSteps,
        )
        .to_bits(),
        4.5_f64.to_bits()
    );
}

#[test]
fn fun_017c58f0_calculates_linear_and_endpoint_logarithmic_values() {
    assert_near(
        calculate_sweep_value(
            -100.0,
            500.0,
            &[],
            4,
            2,
            SweepMode::Linear,
            LogarithmicInterpretation::EndPointRatio,
        ),
        200.0,
    );
    assert_near(
        calculate_sweep_value(
            1.0,
            100.0,
            &[],
            4,
            2,
            SweepMode::Logarithmic,
            LogarithmicInterpretation::EndPointRatio,
        ),
        10.0,
    );
}

#[test]
fn fun_017c58f0_calculates_decade_steps_without_using_end() {
    assert_near(
        calculate_sweep_value(
            2.0,
            99_999.0,
            &[],
            2,
            2,
            SweepMode::Logarithmic,
            LogarithmicInterpretation::DecadeSteps,
        ),
        20.0,
    );
}

#[test]
fn fun_017c58f0_reads_list_and_returns_zero_outside_it() {
    let values = [2.5, 7.5];
    assert_near(
        calculate_sweep_value(
            1.0,
            2.0,
            &values,
            1,
            1,
            SweepMode::List,
            LogarithmicInterpretation::EndPointRatio,
        ),
        7.5,
    );
    for index in [-1, 2] {
        assert_eq!(
            calculate_sweep_value(
                1.0,
                2.0,
                &values,
                1,
                index,
                SweepMode::List,
                LogarithmicInterpretation::EndPointRatio,
            )
            .to_bits(),
            0.0_f64.to_bits()
        );
    }
}

#[test]
fn logarithmic_sweep_requires_positive_distinct_endpoints() {
    let mut record = ParameterStepRecord::defaults("R".to_owned(), 10.0);
    record.sweep_mode = SweepMode::Logarithmic;
    record.start = 0.0;
    assert_eq!(
        record.validate(),
        Err(StepValidationError::NonPositiveLogarithmicEndpoint)
    );
    record.start = 10.0;
    record.end = 10.0;
    assert_eq!(record.validate(), Err(StepValidationError::EqualEndpoints));
}

#[test]
fn empty_list_mode_is_stored_as_linear() {
    let mut record = ParameterStepRecord::defaults("R".to_owned(), 10.0);
    record.sweep_mode = SweepMode::List;

    record.normalize_list_ownership();

    assert_eq!(record.sweep_mode, SweepMode::Linear);
}

#[test]
fn sweep_modes_have_stable_labels() {
    let labels = ["Linear", "Logarithmic", "List"];
    for (mode, label) in SweepMode::ALL.into_iter().zip(labels) {
        assert_eq!(mode.to_string(), label);
    }
}
