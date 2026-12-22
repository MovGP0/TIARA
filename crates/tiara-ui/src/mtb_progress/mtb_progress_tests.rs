use super::*;

#[test]
fn create_clears_only_the_cancellation_request() {
    let mut window = Window {
        primary_status: "File 2".to_owned(),
        secondary_status: "Circuit 8".to_owned(),
        cancel_requested: true,
    };

    window.initialize_progress_window();

    assert!(!window.is_cancellation_requested());
    assert_eq!(window.primary_status, "File 2");
    assert_eq!(window.secondary_status, "Circuit 8");
}

#[test]
fn repeated_cancel_requests_are_idempotent_and_do_not_close_the_window() {
    let mut window = Window::new("Running", "Item 1");

    window.request_cancellation();
    window.request_cancellation();

    assert!(window.is_cancellation_requested());
    assert_eq!(window.primary_status, "Running");
    assert_eq!(window.secondary_status, "Item 1");
}
