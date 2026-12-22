use super::*;

#[test]
fn fun_017bc9c0_sets_help_context_on_create() {
    let mut window = Window::default();
    assert_eq!(window.help_context(), 0);

    drop(window.update(Message::Created));

    assert_eq!(window.help_context(), HELP_CONTEXT);
    assert_eq!(Window::new("Output").help_context(), HELP_CONTEXT);
}
