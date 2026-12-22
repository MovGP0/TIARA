use super::{EDIT_TOOLS, Message, Mode, POPUP_COMMANDS, VIEW_TOOLS, Window};

#[test]
fn it_opens_ready_to_be_typed_into() {
    let window = Window::default();
    assert_eq!(window.mode(), Mode::Edit);
    assert!(window.body().is_empty());
}

#[test]
fn the_strip_follows_the_mode() {
    let mut window = Window::default();
    assert_eq!(window.tools(), EDIT_TOOLS);

    window.update(Message::ModeSelected(Mode::View));
    assert_eq!(window.tools(), VIEW_TOOLS);
}

#[test]
fn the_seven_tools_are_named_by_the_hints_the_resource_gives_them() {
    assert_eq!(
        EDIT_TOOLS,
        [
            "Fraction",
            "Exponent",
            "Special character",
            "Index",
            "Symbol",
            "Anchor",
            "Action link",
        ]
    );
}

#[test]
fn the_text_keeps_what_is_typed_into_it() {
    let mut window = Window::default();
    window.update(Message::BodyChanged("R1 = 1k".to_owned()));
    assert_eq!(window.body(), "R1 = 1k");
}

#[test]
fn wrapping_is_off_until_it_is_asked_for() {
    let mut window = Window::default();
    assert!(!window.wraps());

    window.update(Message::AutoWrapToggled(true));
    assert!(window.wraps());
}

#[test]
fn the_popup_offers_the_thirteen_the_resource_lists() {
    assert_eq!(POPUP_COMMANDS.len(), 13);
    assert_eq!(POPUP_COMMANDS[0], "Open");
    assert_eq!(POPUP_COMMANDS[12], "Font");
}

#[test]
fn the_commands_leave_the_text_alone() {
    let mut window = Window::default();
    window.update(Message::BodyChanged("kept".to_owned()));
    let before = window.clone();

    for message in [
        Message::ToolChosen(EDIT_TOOLS[0]),
        Message::Accepted,
        Message::Cancelled,
        Message::HelpRequested,
        Message::FontRequested,
        Message::PropertiesRequested,
    ] {
        window.update(message);
    }

    assert_eq!(window, before);
}
