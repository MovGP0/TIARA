use super::*;

#[test]
fn cancel_click_sets_request_flag_only_and_is_idempotent() {
    let mut window = Window {
        status: "Working".to_owned(),
        cancel_requested: false,
        help_context: 0x4B4,
    };

    window.update(Message::Cancel);
    window.update(Message::Cancel);

    assert!(window.cancel_requested());
    assert_eq!(window.status, "Working");
}

#[test]
fn form_create_clears_status_and_cancel_request_and_sets_help_context() {
    let mut window = Window {
        status: "Working".to_owned(),
        cancel_requested: true,
        help_context: 0,
    };

    window.update(Message::Created);

    assert_eq!(window.status, "");
    assert!(!window.cancel_requested());
    assert_eq!(window.help_context(), 0x4B4);
}
