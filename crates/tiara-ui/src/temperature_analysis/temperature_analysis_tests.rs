use super::{Message, TEMPERATURE, TITLE, UNIT, Window};

#[test]
fn it_carries_the_three_fields_the_resource_carries() {
    let window = Window::default();
    assert_eq!(TITLE, "Temperature Analysis");
    assert_eq!(UNIT, "[C]");
    // Analysis Parameters ships 27 C as the environment's temperature,
    // so a sweep starts where a plain run sits.
    assert_eq!(window.start(), "27");
    assert!(!window.end().is_empty());
    assert!(!window.points().is_empty());
}

#[test]
fn the_temperature_is_swept_the_way_a_source_is() {
    let mut window = Window::default();
    window.update(Message::StartChanged("0".to_owned()));
    window.update(Message::EndChanged("100".to_owned()));
    window.update(Message::PointsChanged("11".to_owned()));

    assert_eq!(window.asking().directive(), ".DC TEMP 0 100 10");
    assert_eq!(TEMPERATURE, "TEMP");
}

#[test]
fn a_range_that_cannot_be_read_asks_for_the_coarsest_sweep() {
    let mut window = Window::default();
    window.update(Message::EndChanged("hot".to_owned()));
    assert_eq!(window.step(), "hot");
}

#[test]
fn one_point_is_no_sweep_at_all() {
    let mut window = Window::default();
    window.update(Message::PointsChanged("1".to_owned()));
    assert_eq!(window.step(), window.end());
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
