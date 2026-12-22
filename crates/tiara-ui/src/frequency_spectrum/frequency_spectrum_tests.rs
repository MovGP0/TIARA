use super::{CONDITIONS, DIAGRAMS, MODES, Message, SAMPLE_COUNTS, Window};

#[test]
fn it_opens_with_the_complex_amplitude_alone() {
    let window = Window::default();
    assert!(window.diagrams()[0]);
    assert_eq!(window.diagrams().iter().filter(|on| **on).count(), 1);
}

#[test]
fn it_opens_on_the_settings_the_original_shows() {
    let window = Window::default();
    assert_eq!(window.chosen_samples(), "4096");
    assert_eq!(window.mode(), 0);
    assert_eq!(window.condition(), 0);
}

#[test]
fn the_six_diagrams_read_as_the_resource_writes_them() {
    assert_eq!(
        DIAGRAMS,
        [
            "Complex Amplitude",
            "Phase",
            "Real part",
            "Imaginary part",
            "Energy spectrum",
            "Amplitude",
        ]
    );
}

#[test]
fn more_than_one_diagram_can_be_asked_for() {
    let mut window = Window::default();
    window.update(Message::DiagramToggled(1, true));
    window.update(Message::DiagramToggled(4, true));

    assert_eq!(window.diagrams().iter().filter(|on| **on).count(), 3);
}

#[test]
fn a_diagram_that_is_not_there_is_ignored() {
    let mut window = Window::default();
    window.update(Message::DiagramToggled(99, true));
    assert_eq!(window.diagrams().iter().filter(|on| **on).count(), 1);
}

#[test]
fn the_mode_and_the_condition_only_take_what_is_offered() {
    let mut window = Window::default();
    window.update(Message::ModeSelected(MODES.len()));
    window.update(Message::ConditionSelected(CONDITIONS.len()));

    assert_eq!(window.mode(), 0);
    assert_eq!(window.condition(), 0);

    window.update(Message::ModeSelected(1));
    window.update(Message::ConditionSelected(2));
    assert_eq!(window.mode(), 1);
    assert_eq!(window.condition(), 2);
}

#[test]
fn it_offers_the_same_sample_counts_as_the_fourier_series_dialog() {
    assert_eq!(SAMPLE_COUNTS, crate::fourier_series::SAMPLE_COUNTS);
}

#[test]
fn update_routes_every_sampling_field_toggle_and_action() {
    let mut window = Window::default();

    for message in [
        Message::StartTimeChanged("1u".to_owned()),
        Message::EndTimeChanged("2u".to_owned()),
        Message::MinimumFrequencyChanged("10".to_owned()),
        Message::MaximumFrequencyChanged("20k".to_owned()),
        Message::SamplesChosen("8192".to_owned()),
        Message::WindowFunctionChosen("Uniform".to_owned()),
        Message::OutputChosen("V(out)".to_owned()),
        Message::ScaleChosen("Linear".to_owned()),
        Message::PhaseCorrectionToggled(false),
        Message::ReferenceVoltageChanged("2".to_owned()),
        Message::Accepted,
        Message::Cancelled,
        Message::HelpRequested,
    ] {
        window.update(message);
    }

    assert_eq!(window.start_time, "1u");
    assert_eq!(window.end_time, "2u");
    assert_eq!(window.minimum_frequency, "10");
    assert_eq!(window.maximum_frequency, "20k");
    assert_eq!(window.chosen_samples, "8192");
    assert_eq!(window.chosen_taper, "Uniform");
    assert_eq!(window.chosen_output, "V(out)");
    assert_eq!(window.chosen_scale, "Linear");
    assert!(!window.phase_correction);
    assert_eq!(window.reference_voltage, "2");
}

#[test]
fn view_builds_all_spectrum_controls() {
    let window = Window::default();
    drop(window.view());
}
