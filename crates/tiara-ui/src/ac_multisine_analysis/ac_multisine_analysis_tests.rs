use super::{CONDITIONS, InputSignal, Message, WINDOW_FUNCTIONS, Window};

#[test]
fn update_routes_every_multisine_message() {
    let mut window = Window::default();
    for message in [
        Message::InputSignalSelected(InputSignal::Impulse),
        Message::SourceChosen("source".to_owned()),
        Message::AmplitudeChanged("1".to_owned()),
        Message::PulseWidthChanged("2".to_owned()),
        Message::CyclesChanged("3".to_owned()),
        Message::SteadyStateTimeChanged("4".to_owned()),
        Message::WindowFunctionChosen(WINDOW_FUNCTIONS[0].to_owned()),
        Message::ConditionSelected(1),
        Message::ConditionSelected(usize::MAX),
        Message::ReplaceInputSignalToggled(false),
        Message::TransientResultToggled(true),
        Message::Accepted,
        Message::Cancelled,
        Message::HelpRequested,
    ] {
        window.update(message);
    }
    assert_eq!(window.condition(), 1);
}

#[test]
fn it_opens_driven_by_a_multisine() {
    let window = Window::default();
    assert_eq!(window.input_signal(), InputSignal::Multisine);
    assert!(window.cycles_apply());
    assert!(!window.pulse_width_applies());
}

#[test]
fn choosing_an_impulse_swaps_which_bound_applies() {
    let mut window = Window::default();
    window.update(Message::InputSignalSelected(InputSignal::Impulse));

    assert!(!window.cycles_apply());
    assert!(window.pulse_width_applies());
}

#[test]
fn the_resource_starts_with_the_sheet_excitation_replaced() {
    assert!(Window::default().replaces_input_signal());
}

#[test]
fn the_six_windows_read_as_the_resource_writes_them() {
    assert_eq!(
        WINDOW_FUNCTIONS,
        [
            "Uniform", "Hanning", "Flattop", "Blackman", "Hamming", "Bartlet"
        ]
    );
}

#[test]
fn a_condition_that_is_not_offered_is_ignored() {
    let mut window = Window::default();
    window.update(Message::ConditionSelected(CONDITIONS.len()));
    assert_eq!(window.condition(), 0);

    window.update(Message::ConditionSelected(1));
    assert_eq!(window.condition(), 1);
}

#[test]
fn the_settings_keep_what_is_typed_into_them() {
    let mut window = Window::default();
    window.update(Message::AmplitudeChanged("2".to_owned()));
    window.update(Message::CyclesChanged("16".to_owned()));
    window.update(Message::SteadyStateTimeChanged("1m".to_owned()));

    assert_eq!(window.amplitude, "2");
    assert_eq!(window.cycles, "16");
    assert_eq!(window.steady_state_time, "1m");
}
