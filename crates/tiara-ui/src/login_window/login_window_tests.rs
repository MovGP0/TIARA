use super::*;

#[test]
fn show_clears_only_the_transient_prompt() {
    let mut window = Window::default();
    let _task = window.update(Message::NameChanged("user".to_owned()));
    let _task = window.update(Message::PasswordChanged("secret".to_owned()));

    window.form_show();

    assert!(window.prompt().is_empty());
    assert_eq!(window.name(), "user");
    assert_eq!(window.password(), "secret");
}

#[test]
fn modal_buttons_set_the_matching_result() {
    let mut window = Window::default();
    let _task = window.update(Message::Accept);
    assert_eq!(window.modal_result(), Some(ModalResult::Accepted));
    let _task = window.update(Message::Cancel);
    assert_eq!(window.modal_result(), Some(ModalResult::Cancelled));
}
