use super::{
    COUPLINGS, Cursor, HORIZONTAL_MODES, Message, READOUTS, STORAGE_COMMANDS, TRIGGER_MODES,
    TRIGGER_SOURCES, TriggerHalf, Window,
};

#[test]
fn it_opens_on_what_the_original_shows() {
    let window = Window::default();
    assert_eq!(window.trigger_half, TriggerHalf::Mode);
    assert_eq!(window.chosen_trigger_mode, "Auto");
    assert_eq!(window.time_per_division, "100n");
    assert_eq!(window.volts_per_division, "100p");
    assert_eq!(window.horizontal_mode, 0);
    assert_eq!(window.coupling, 0);
    assert!(!window.running);
}

#[test]
fn the_trigger_group_swaps_its_list_rather_than_showing_both() {
    let mut window = Window::default();
    assert_eq!(window.trigger_half, TriggerHalf::Mode);

    window.update(Message::TriggerHalfChosen(TriggerHalf::Source));
    assert_eq!(window.trigger_half, TriggerHalf::Source);
}

#[test]
fn the_two_lists_hold_what_the_resource_lists() {
    assert_eq!(TRIGGER_MODES, ["Single", "Auto"]);
    assert_eq!(TRIGGER_SOURCES, ["Internal", "External", "Input"]);
    assert_eq!(HORIZONTAL_MODES, ["Y/T", "Y/X"]);
    assert_eq!(COUPLINGS, ["DC", "GND", "AC"]);
    assert_eq!(STORAGE_COMMANDS, ["Run", "Stop", "Store", "Erase"]);
    assert_eq!(READOUTS.len(), 8);
}

#[test]
fn run_and_stop_are_one_state_rather_than_two_buttons() {
    let mut window = Window::default();
    window.update(Message::StorageCommand("Run"));
    assert!(window.running);

    window.update(Message::StorageCommand("Stop"));
    assert!(!window.running);
}

#[test]
fn store_and_erase_leave_the_run_alone() {
    let mut window = Window::default();
    window.update(Message::StorageCommand("Run"));

    window.update(Message::StorageCommand("Store"));
    window.update(Message::StorageCommand("Erase"));
    assert!(window.running);
}

#[test]
fn a_coupling_that_is_not_offered_is_ignored() {
    let mut window = Window::default();
    window.update(Message::CouplingChosen(COUPLINGS.len()));
    assert_eq!(window.coupling, 0);

    window.update(Message::CouplingChosen(2));
    assert_eq!(window.coupling, 2);
}

#[test]
fn the_cursor_group_works_on_one_cursor_at_a_time() {
    let mut window = Window::default();
    assert_eq!(window.cursor, Cursor::A);

    window.update(Message::CursorChosen(Cursor::B));
    assert_eq!(window.cursor, Cursor::B);
}

#[test]
fn the_channel_can_be_switched_off_and_on_again() {
    let mut window = Window::default();
    assert!(window.channel_on);

    window.update(Message::ChannelOnToggled);
    assert!(!window.channel_on);

    window.update(Message::ChannelOnToggled);
    assert!(window.channel_on);
}

#[test]
fn the_settings_keep_what_is_typed_into_them() {
    let mut window = Window::default();
    window.update(Message::TimePerDivisionChanged("1m".to_owned()));
    window.update(Message::VoltsPerDivisionChanged("5".to_owned()));
    window.update(Message::TriggerLevelChanged("2".to_owned()));

    assert_eq!(window.time_per_division, "1m");
    assert_eq!(window.volts_per_division, "5");
    assert_eq!(window.trigger_level, "2");
}

#[test]
fn update_routes_the_remaining_scope_messages() {
    let mut window = Window::default();

    window.update(Message::TriggerModeChosen("Single".to_owned()));
    window.update(Message::TriggerSourceChosen("External".to_owned()));
    window.update(Message::SlopeChosen(false));
    window.update(Message::ChannelChosen("B".to_owned()));
    window.update(Message::VerticalPositionChanged("-2".to_owned()));
    window.update(Message::HorizontalPositionChanged("3".to_owned()));
    window.update(Message::HorizontalModeChosen(HORIZONTAL_MODES.len()));
    window.update(Message::HorizontalModeChosen(1));
    window.update(Message::XSourceChosen("#3".to_owned()));
    window.update(Message::CursorsToggled);
    window.update(Message::LineOrDotToggled);

    for message in [
        Message::CursorLeft,
        Message::CursorRight,
        Message::PreviousCurve,
        Message::NextCurve,
        Message::DataSaved,
        Message::DataLoaded,
        Message::AddCurves,
        Message::Auto,
    ] {
        window.update(message);
    }

    assert_eq!(window.chosen_trigger_mode, "Single");
    assert_eq!(window.chosen_trigger_source, "External");
    assert!(!window.rising_edge);
    assert_eq!(window.chosen_channel.as_deref(), Some("B"));
    assert_eq!(window.vertical_position, "-2");
    assert_eq!(window.horizontal_position, "3");
    assert_eq!(window.horizontal_mode, 1);
    assert_eq!(window.chosen_x_source, "#3");
    assert!(window.cursors_on);
    assert!(window.dotted);

    let _view = window.view();
}
