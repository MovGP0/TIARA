use super::{Message, Parameter, Showing, SweepValue, WAVEFORMS, Waveform, Window};

#[test]
fn it_opens_on_what_the_original_shows() {
    let window = Window::default();
    assert_eq!(window.waveform, Waveform::Dc);
    assert_eq!(window.showing, Showing::Parameter(Parameter::Frequency));
    assert_eq!(window.reading(), "0,0000");
    assert!(!window.running);
    assert!(!window.sweeping);
}

#[test]
fn the_reading_follows_whichever_parameter_is_chosen() {
    let mut window = Window::default();
    window.update(Message::ReadingChanged("1k".to_owned()));
    assert_eq!(window.reading(), "1k");

    window.update(Message::ParameterChosen(Parameter::Amplitude));
    assert_eq!(window.reading(), "");

    window.update(Message::ReadingChanged("5".to_owned()));
    assert_eq!(window.reading(), "5");

    // The frequency is still where it was left.
    window.update(Message::ParameterChosen(Parameter::Frequency));
    assert_eq!(window.reading(), "1k");
}

#[test]
fn the_sweep_buttons_point_the_same_reading_at_their_own_value() {
    let mut window = Window::default();
    window.update(Message::ReadingChanged("1k".to_owned()));

    window.update(Message::SweepValueChosen(SweepValue::Time));
    assert_eq!(window.reading(), "");
    assert_eq!(window.unit(), "s");

    window.update(Message::ReadingChanged("10m".to_owned()));
    assert_eq!(window.reading(), "10m");

    // The frequency the parameter half was showing is untouched.
    window.update(Message::ParameterChosen(Parameter::Frequency));
    assert_eq!(window.reading(), "1k");
    assert_eq!(window.unit(), "Hz");
}

#[test]
fn every_parameter_and_sweep_value_keeps_an_independent_reading() {
    let mut window = Window::default();
    let parameters = [
        (Parameter::Frequency, "frequency"),
        (Parameter::Amplitude, "amplitude"),
        (Parameter::Offset, "offset"),
        (Parameter::Phase, "phase"),
    ];
    for (parameter, value) in parameters {
        window.update(Message::ParameterChosen(parameter));
        window.update(Message::ReadingChanged(value.to_owned()));
        assert_eq!(window.reading(), value);
    }

    let sweep_values = [
        (SweepValue::Start, "start"),
        (SweepValue::Stop, "stop"),
        (SweepValue::Time, "time"),
        (SweepValue::Steps, "steps"),
    ];
    for (sweep_value, value) in sweep_values {
        window.update(Message::SweepValueChosen(sweep_value));
        window.update(Message::ReadingChanged(value.to_owned()));
        assert_eq!(window.reading(), value);
    }

    for (parameter, value) in parameters {
        window.update(Message::ParameterChosen(parameter));
        assert_eq!(window.reading(), value);
    }
    for (sweep_value, value) in sweep_values {
        window.update(Message::SweepValueChosen(sweep_value));
        assert_eq!(window.reading(), value);
    }
}

#[test]
fn each_parameter_carries_its_own_unit() {
    assert_eq!(Parameter::Frequency.unit(), "Hz");
    assert_eq!(Parameter::Amplitude.unit(), "V");
    assert_eq!(Parameter::Offset.unit(), "V");
    assert_eq!(Parameter::Phase.unit(), "\u{b0}");
}

#[test]
fn the_five_waveforms_are_the_ones_the_resource_lays_out() {
    assert_eq!(WAVEFORMS.len(), 5);
    assert_eq!(Waveform::Dc.hint(), "DC Level");
    assert_eq!(Waveform::Arbitrary.hint(), "Userdefined waveform");
}

#[test]
fn starting_and_stopping_are_one_state() {
    let mut window = Window::default();
    window.update(Message::Started);
    assert!(window.running);

    window.update(Message::Stopped);
    assert!(!window.running);
}

#[test]
fn the_sweep_group_keeps_its_own_switches() {
    let mut window = Window::default();
    window.update(Message::SweepToggled);
    window.update(Message::ContinuousToggled);
    window.update(Message::LogarithmicToggled);

    assert!(window.sweeping);
    assert!(window.continuous);
    assert!(window.logarithmic);

    window.update(Message::SweepValueChosen(SweepValue::Time));
    assert_eq!(window.showing, Showing::Sweep(SweepValue::Time));
    assert_eq!(SweepValue::Time.hint(), "Sweep Time");
}

#[test]
fn the_spinner_has_nothing_to_step_until_there_is_a_signal() {
    let mut window = Window::default();
    window.update(Message::ReadingChanged("1k".to_owned()));

    window.update(Message::StepUp);
    window.update(Message::StepDown);
    assert_eq!(window.reading(), "1k");
}
