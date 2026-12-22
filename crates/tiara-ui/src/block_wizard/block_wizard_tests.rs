use super::*;

#[test]
fn update_routes_valid_and_invalid_wizard_control_indexes() {
    let mut window = Window::default();
    window.update(Message::TextChanged(0, "Block".to_owned()));
    window.update(Message::TextChanged(usize::MAX, "ignored".to_owned()));
    window.update(Message::Toggle(0, true));
    window.update(Message::Toggle(usize::MAX, true));
    window.update(Message::NoOp);
    assert_eq!(window.values[0], "Block");
    assert!(window.checks[0]);
}
