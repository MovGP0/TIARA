use super::*;

#[test]
fn create_handler_is_an_explicit_no_op() {
    let before = Window::new("Working");
    Window::initialize_message_window();
    let after = Window::new("Working");

    assert_eq!(before, after);
}
