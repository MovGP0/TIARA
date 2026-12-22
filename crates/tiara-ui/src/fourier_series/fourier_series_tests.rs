use super::{CONDITIONS, FORMATS, Message, SAMPLE_COUNTS, Window};

#[test]
fn update_routes_every_fourier_series_message() {
    let mut window = Window::default();
    for message in [
        Message::StartTimeChanged("1".to_owned()),
        Message::BaseFrequencyChanged("2".to_owned()),
        Message::SamplesChosen("128".to_owned()),
        Message::HarmonicsChanged("3".to_owned()),
        Message::FormatChosen(FORMATS[0].to_owned()),
        Message::OutputChosen("out".to_owned()),
        Message::ConditionSelected(1),
        Message::ConditionSelected(usize::MAX),
        Message::Calculate,
        Message::Draw,
        Message::Cancelled,
        Message::HelpRequested,
    ] {
        window.update(message);
    }
    assert!(window.can_draw());
}

#[test]
fn drawing_waits_until_something_is_worked_out() {
    let mut window = Window::default();
    assert!(!window.can_draw());

    window.update(Message::Calculate);
    assert!(window.can_draw());
}

#[test]
fn changing_a_setting_puts_drawing_back_out_of_reach() {
    let mut window = Window::default();
    window.update(Message::Calculate);
    window.update(Message::BaseFrequencyChanged("1k".to_owned()));

    assert!(!window.can_draw());
    assert!(window.coefficients().is_empty());
}

#[test]
fn choosing_how_to_write_a_coefficient_does_not_invalidate_the_result() {
    let mut window = Window::default();
    window.update(Message::Calculate);
    window.update(Message::FormatChosen(FORMATS[3].to_owned()));

    assert!(window.can_draw());
}

#[test]
fn the_resource_lists_ten_sample_counts_doubling_from_128() {
    assert_eq!(SAMPLE_COUNTS.len(), 10);
    assert_eq!(SAMPLE_COUNTS[0], "128");
    assert_eq!(SAMPLE_COUNTS[9], "65536");
}

#[test]
fn the_run_starts_from_the_operating_point_until_told_otherwise() {
    assert_eq!(Window::default().condition(), 0);
    assert_eq!(CONDITIONS[0], "Calculate operating point");
}

#[test]
fn a_condition_that_is_not_offered_is_ignored() {
    let mut window = Window::default();
    window.update(Message::ConditionSelected(9));
    assert_eq!(window.condition(), 0);
}

#[test]
fn the_conditions_read_as_the_transient_dialog_writes_them() {
    assert_eq!(
        CONDITIONS,
        [
            "Calculate operating point",
            "Use initial conditions",
            "Zero initial values",
        ]
    );
}
