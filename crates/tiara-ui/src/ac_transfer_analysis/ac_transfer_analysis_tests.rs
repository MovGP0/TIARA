use super::{Diagram, Message, SweepType, TITLE, UNIT, Window};

#[test]
fn it_opens_on_a_bode_plot_as_the_resource_does() {
    let window = Window::default();
    // `BodeCB` is the one control the resource ships checked.
    assert!(window.draws(Diagram::Bode));
    for other in [
        Diagram::Amplitude,
        Diagram::Phase,
        Diagram::Nyquist,
        Diagram::GroupDelay,
    ] {
        assert!(!window.draws(other), "{other:?} should start unticked");
    }
    assert!(!window.loop_gain_only());
    assert_eq!(TITLE, "AC Transfer Characteristic");
    assert_eq!(UNIT, "[Hz]");
}

#[test]
fn the_sweep_types_are_the_two_the_resource_offers() {
    let captions: Vec<&str> = SweepType::ALL.iter().map(|it| it.caption()).collect();
    assert_eq!(captions, ["Linear", "Logarithmic"]);
    // And the resource starts on the logarithmic one, which is what a
    // Bode plot wants.
    assert_eq!(Window::default().sweep_type(), SweepType::Logarithmic);
}

#[test]
fn a_logarithmic_sweep_is_written_by_the_decade() {
    assert_eq!(
        SweepType::Logarithmic.as_sweep(),
        tiara_core::spice_netlist::Sweep::Decade
    );
    assert_eq!(
        SweepType::Linear.as_sweep(),
        tiara_core::spice_netlist::Sweep::Linear
    );
}

#[test]
fn what_is_typed_is_what_is_asked_for() {
    let mut window = Window::default();
    window.update(Message::StartFrequencyChanged("1".to_owned()));
    window.update(Message::EndFrequencyChanged("10meg".to_owned()));
    window.update(Message::PointsChanged("50".to_owned()));
    window.update(Message::SweepTypeSelected(SweepType::Linear));

    assert_eq!(window.asking().directive(), ".AC LIN 50 1 10meg");
}

#[test]
fn a_number_of_points_that_is_not_a_number_falls_back_rather_than_refusing() {
    // The original's own EditIntError puts the field back; nothing is
    // written wrong and nothing stops.
    let mut window = Window::default();
    window.update(Message::PointsChanged("not a number".to_owned()));
    assert!(window.asking().directive().contains(" 100 "));
}

#[test]
fn the_diagrams_are_ticked_and_unticked_one_at_a_time() {
    let mut window = Window::default();
    window.update(Message::DiagramToggled(Diagram::Nyquist, true));
    assert!(window.draws(Diagram::Nyquist));
    assert!(window.draws(Diagram::Bode));

    window.update(Message::DiagramToggled(Diagram::Bode, false));
    assert!(!window.draws(Diagram::Bode));
    assert!(window.draws(Diagram::Nyquist));

    // Ticking one twice does not put it on the list twice.
    window.update(Message::DiagramToggled(Diagram::Nyquist, true));
    assert!(window.draws(Diagram::Nyquist));
}

#[test]
fn the_bode_caption_carries_one_ampersand_not_the_resources_two() {
    // Delphi writes a literal ampersand doubled; this is the text.
    assert_eq!(Diagram::Bode.caption(), "Ampl & Phase (Bode)");
}

#[test]
fn the_buttons_leave_the_settings_alone() {
    let before = Window::default();
    let mut window = Window::default();
    for message in [
        Message::Accepted,
        Message::Cancelled,
        Message::HelpRequested,
    ] {
        window.update(message);
    }
    assert_eq!(window, before);
}
