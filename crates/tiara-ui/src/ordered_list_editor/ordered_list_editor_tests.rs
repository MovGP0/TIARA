use super::*;

fn window() -> Window<String> {
    Window::new(vec![
        String::from("Pin A"),
        String::from("Pin B"),
        String::from("Pin C"),
    ])
}

#[test]
fn iced_selection_then_up_moves_value_and_selection_together() {
    let mut window = window();
    assert_eq!(window.update(Message::Select(2)), MoveOutcome::Unchanged);

    assert_eq!(window.update(Message::MoveUp), MoveOutcome::Moved);
    assert_eq!(window.values(), ["Pin A", "Pin C", "Pin B"]);
    assert_eq!(window.selected(), Some(1));
}

#[test]
fn iced_selection_then_down_moves_value_and_selection_together() {
    let mut window = window();
    let _ = window.update(Message::Select(0));

    assert_eq!(window.update(Message::MoveDown), MoveOutcome::Moved);
    assert_eq!(window.values(), ["Pin B", "Pin A", "Pin C"]);
    assert_eq!(window.selected(), Some(1));
}

#[test]
fn boundary_messages_are_noops_and_keep_selection() {
    let mut window = window();
    let _ = window.update(Message::Select(0));
    assert_eq!(window.update(Message::MoveUp), MoveOutcome::Unchanged);
    assert_eq!(window.selected(), Some(0));

    let _ = window.update(Message::Select(2));
    assert_eq!(window.update(Message::MoveDown), MoveOutcome::Unchanged);
    assert_eq!(window.values(), ["Pin A", "Pin B", "Pin C"]);
    assert_eq!(window.selected(), Some(2));
}

#[test]
fn narrow_value_api_returns_the_reordered_values() {
    let mut window = window();
    let _ = window.update(Message::Select(1));
    let _ = window.update(Message::MoveDown);

    assert_eq!(window.into_values(), ["Pin A", "Pin C", "Pin B"]);
}
