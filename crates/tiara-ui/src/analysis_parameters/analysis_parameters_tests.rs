use super::{DEFAULT_DESCRIPTION, MENU_COMMANDS, Message, SETTINGS, Window};

#[test]
fn it_opens_on_the_values_the_original_ships() {
    let window = Window::default();
    assert_eq!(window.values().len(), SETTINGS.len());
    for (value, setting) in window.values().iter().zip(SETTINGS) {
        assert_eq!(value, setting.shipped);
    }
}

#[test]
fn the_grid_reads_as_the_original_writes_it() {
    assert_eq!(SETTINGS[0].caption, "Temperature of environment [C]");
    assert_eq!(SETTINGS[0].shipped, "27");
    assert_eq!(SETTINGS[9].caption, "Max. no. of saved TR points [-]");
    assert_eq!(SETTINGS[9].shipped, "1000000");
}

#[test]
fn it_opens_with_the_shipped_description_showing() {
    let window = Window::default();
    assert!(window.description_is_shown());
    assert_eq!(window.description(), DEFAULT_DESCRIPTION);
}

#[test]
fn a_row_keeps_what_is_typed_into_it() {
    let mut window = Window::default();
    window.update(Message::ValueChanged(0, "40".to_owned()));
    assert_eq!(window.values()[0], "40");
}

#[test]
fn typing_into_a_row_that_is_not_there_changes_nothing() {
    let mut window = Window::default();
    let before = window.clone();
    window.update(Message::ValueChanged(99, "40".to_owned()));
    assert_eq!(window, before);
}

#[test]
fn the_default_set_puts_every_value_back() {
    let mut window = Window::default();
    window.update(Message::ValueChanged(0, "40".to_owned()));
    window.update(Message::MenuCommandChosen("Tina default"));

    assert_eq!(window.values()[0], "27");
    assert!(!window.menu_is_open());
}

#[test]
fn the_menu_opens_and_shuts() {
    let mut window = Window::default();
    assert!(!window.menu_is_open());

    window.update(Message::MenuToggled);
    assert!(window.menu_is_open());

    window.update(Message::MenuCommandChosen(MENU_COMMANDS[0]));
    assert!(!window.menu_is_open());
}

#[test]
fn the_commands_leave_the_values_alone() {
    let mut window = Window::default();
    window.update(Message::ValueChanged(1, "2n".to_owned()));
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
