use super::{Message, StartingPoint, Window};

#[test]
fn it_opens_on_the_times_the_original_shows() {
    let window = Window::default();
    assert_eq!(window.start_display(), "0");
    assert_eq!(window.end_display(), "1u");
}

#[test]
fn it_opens_on_calculating_the_operating_point() {
    assert_eq!(
        Window::default().starting_point(),
        StartingPoint::CalculateOperatingPoint
    );
}

#[test]
fn the_three_starting_points_read_as_the_original_writes_them() {
    let captions: Vec<&str> = StartingPoint::ALL
        .iter()
        .map(|point| point.caption())
        .collect();
    assert_eq!(
        captions,
        [
            "Calculate operating point",
            "Use initial conditions",
            "Zero initial values",
        ]
    );
}

#[test]
fn the_times_keep_what_is_typed_into_them() {
    let mut window = Window::default();
    window.update(Message::StartDisplayChanged("10n".to_owned()));
    window.update(Message::EndDisplayChanged("5m".to_owned()));

    assert_eq!(window.start_display(), "10n");
    assert_eq!(window.end_display(), "5m");
}

#[test]
fn excitation_is_drawn_until_it_is_turned_off() {
    let mut window = Window::default();
    assert!(window.draw_excitation);

    window.update(Message::DrawExcitationToggled(false));
    assert!(!window.draw_excitation);
}

#[test]
fn the_commands_leave_the_settings_alone() {
    let mut window = Window::default();
    window.update(Message::StartingPointSelected(
        StartingPoint::ZeroInitialValues,
    ));
    let before = window.clone();

    for message in [
        Message::Accepted,
        Message::Cancelled,
        Message::HelpRequested,
    ] {
        window.update(message);
    }

    assert_eq!(window, before);
}
