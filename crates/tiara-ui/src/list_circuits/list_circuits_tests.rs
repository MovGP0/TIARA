use super::*;

fn window_with_selection() -> Window {
    let mut window = Window::new(["first.tsc".to_owned(), "second.tsc".to_owned()]);
    drop(window.update(Message::CircuitSelected(1)));
    window
}

#[test]
fn cancel_requests_close_without_reading_or_changing_the_list_selection() {
    let mut window = window_with_selection();
    let circuits = window.circuits().to_vec();

    drop(window.update(Message::CancelPressed));

    assert!(window.close_requested());
    assert_eq!(window.circuits(), circuits);
    assert_eq!(window.selected_index(), Some(1));
    assert_eq!(window.selected_circuit(), Some("second.tsc"));
}

#[test]
fn ok_requests_the_same_non_transactional_close_as_cancel() {
    let mut ok_window = window_with_selection();
    let mut cancel_window = window_with_selection();

    drop(ok_window.update(Message::OkPressed));
    drop(cancel_window.update(Message::CancelPressed));

    assert_eq!(ok_window, cancel_window);
    assert!(ok_window.close_requested());
}

#[test]
fn both_buttons_request_close_when_the_list_is_empty() {
    let mut ok_window = Window::default();
    let mut cancel_window = Window::default();

    ok_window.request_ok_close();
    cancel_window.request_cancel_close();

    assert!(ok_window.close_requested());
    assert!(cancel_window.close_requested());
    assert_eq!(ok_window.selected_circuit(), None);
    assert_eq!(cancel_window.selected_circuit(), None);
}

#[test]
fn selection_updates_do_not_request_close_or_modify_the_source_list() {
    let mut window = Window::new(["one".to_owned(), "two".to_owned()]);
    let circuits = window.circuits().to_vec();

    drop(window.update(Message::CircuitSelected(8)));
    assert_eq!(window.selected_index(), None);
    drop(window.update(Message::CircuitSelected(0)));

    assert_eq!(window.selected_index(), Some(0));
    assert_eq!(window.circuits(), circuits);
    assert!(!window.close_requested());
}

#[test]
fn close_clears_the_cached_window_and_requests_release() {
    let mut cached_window = Some(window_with_selection());

    let action = Window::on_close(&mut cached_window);

    assert_eq!(action, CloseAction::Free);
    assert_eq!(cached_window, None);
}

#[test]
fn form_creation_allocates_fresh_empty_owned_state() {
    let first = Window::initialize_form();
    let second = Window::initialize_form();

    assert!(first.circuits().is_empty());
    assert_eq!(first.selected_index(), None);
    assert!(!first.close_requested());
    assert_eq!(first, second);
}

#[test]
fn double_click_queues_only_the_selected_source_row() {
    let mut window = Window::new(["first.tsc".to_owned(), "second.tsc".to_owned()]);

    drop(window.update(Message::CircuitDoubleClicked));
    assert_eq!(window.take_open_circuit_request(), None);

    drop(window.update(Message::CircuitSelected(1)));
    drop(window.update(Message::CircuitDoubleClicked));
    assert_eq!(
        window.take_open_circuit_request().as_deref(),
        Some("second.tsc")
    );
    assert_eq!(window.take_open_circuit_request(), None);
}
