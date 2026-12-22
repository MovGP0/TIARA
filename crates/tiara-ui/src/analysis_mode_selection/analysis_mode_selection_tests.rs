use super::{Message, Mode, Stepping, SweepType, Window, WorstCaseMethod};

#[test]
fn sweep_types_have_stable_captions() {
    assert_eq!(SweepType::Linear.caption(), "Linear");
    assert_eq!(SweepType::Logarithmic.caption(), "Logarithmic");
    assert_eq!(SweepType::List.caption(), "List");
}

#[test]
fn the_dialog_opens_on_a_single_run() {
    assert_eq!(Window::default().mode(), Mode::Single);
}

#[test]
fn the_resource_lists_five_modes_in_this_order() {
    let captions: Vec<&str> = Mode::ALL.iter().map(|mode| mode.caption()).collect();
    assert_eq!(
        captions,
        [
            "Single",
            "Temperature stepping",
            "Parameter stepping",
            "Worst Case",
            "Monte Carlo",
        ]
    );
}

#[test]
fn choosing_a_mode_keeps_it() {
    let mut window = Window::default();
    window.update(Message::ModeSelected(Mode::MonteCarlo));
    assert_eq!(window.mode(), Mode::MonteCarlo);
}

#[test]
fn the_settings_keep_what_is_typed_into_them() {
    let mut window = Window::default();
    window.update(Message::TemperatureStartChanged("-40".to_owned()));
    window.update(Message::TemperatureEndChanged("125".to_owned()));
    window.update(Message::TemperatureCasesChanged("10".to_owned()));
    window.update(Message::SweepTypeSelected(SweepType::Logarithmic));
    window.update(Message::TemperatureSeparateViewsToggled(true));

    assert_eq!(window.settings().temperature_start, "-40");
    assert_eq!(window.settings().temperature_end, "125");
    assert_eq!(window.settings().temperature_cases, "10");
    assert_eq!(window.settings().sweep_type, SweepType::Logarithmic);
    assert!(window.settings().temperature_separate_views);
}

#[test]
fn parameter_stepping_starts_combinational_as_the_resource_marks_it() {
    let mut window = Window::default();
    assert_eq!(window.settings().stepping, Stepping::Combinational);

    window.update(Message::SteppingSelected(Stepping::Parallel));
    assert_eq!(window.settings().stepping, Stepping::Parallel);
}

#[test]
fn the_worst_case_is_looked_for_stochastically_until_told_otherwise() {
    let mut window = Window::default();
    assert_eq!(
        window.settings().worst_case_method,
        WorstCaseMethod::Stochastic
    );

    window.update(Message::WorstCaseMethodSelected(WorstCaseMethod::Analytic));
    assert_eq!(
        window.settings().worst_case_method,
        WorstCaseMethod::Analytic
    );
}

#[test]
fn the_commands_leave_the_settings_alone() {
    let mut window = Window::default();
    window.update(Message::MonteCarloCasesChanged("50".to_owned()));
    let before = window.clone();

    for message in [
        Message::EditListPressed,
        Message::Accepted,
        Message::Cancelled,
        Message::HelpRequested,
    ] {
        window.update(message);
    }

    assert_eq!(window, before);
}
