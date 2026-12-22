use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;

#[derive(Default)]
struct CountingCallback {
    calls: usize,
}

impl CancellationCallback for CountingCallback {
    fn cancellation_requested(&mut self) {
        self.calls += 1;
    }
}

struct PanickingCallback;

impl CancellationCallback for PanickingCallback {
    fn cancellation_requested(&mut self) {
        panic!("owner callback failed");
    }
}

#[derive(Default)]
struct ShowHost {
    calls: Vec<&'static str>,
}

impl DialogShowHost for ShowHost {
    fn localize_dialog(&mut self) {
        self.calls.push("localize");
    }

    fn current_cursor(&mut self) -> CursorToken {
        self.calls.push("cursor");
        CursorToken(7)
    }

    fn install_dialog_message_hook(&mut self) -> MessageHookToken {
        self.calls.push("hook");
        MessageHookToken(9)
    }
}

#[derive(Default)]
struct HideHost {
    removed_hooks: Vec<Option<MessageHookToken>>,
    restored_cursors: Vec<CursorToken>,
}

impl DialogHideHost for HideHost {
    fn remove_dialog_message_hook(&mut self, hook: Option<MessageHookToken>) {
        self.removed_hooks.push(hook);
    }

    fn restore_cursor(&mut self, cursor: CursorToken) {
        self.restored_cursors.push(cursor);
    }
}

#[test]
fn fun_017df0d0_applies_hidden_progress_layout_and_installs_hook() {
    let mut window = Window::default();
    let mut host = ShowHost::default();

    window.show(false, 76, 17, "Running analysis", false, &mut host);

    assert!(!window.progress_visible());
    assert_eq!(window.content_height(), 59);
    assert_eq!(window.status_text(), "Running analysis");
    assert_eq!(window.saved_cursor(), Some(CursorToken(7)));
    assert_eq!(window.message_hook(), Some(MessageHookToken(9)));
    assert_eq!(host.calls, ["localize", "cursor", "hook"]);
}

#[test]
fn fun_017df0d0_skips_hook_only_while_application_is_terminating() {
    let mut window = Window::default();
    let mut host = ShowHost::default();

    window.show(true, 76, 17, "Calculating...", true, &mut host);

    assert!(window.progress_visible());
    assert_eq!(window.content_height(), 76);
    assert_eq!(window.saved_cursor(), Some(CursorToken(7)));
    assert_eq!(window.message_hook(), None);
    assert_eq!(host.calls, ["localize", "cursor"]);
}

#[test]
fn fun_017df180_releases_hook_and_restores_nonzero_cursor() {
    let mut window = Window::default();
    let mut show_host = ShowHost::default();
    let mut hide_host = HideHost::default();
    window.show(true, 76, 17, STATUS_TEXT, false, &mut show_host);

    window.hide(&mut hide_host);

    assert_eq!(hide_host.removed_hooks, [Some(MessageHookToken(9))]);
    assert_eq!(hide_host.restored_cursors, [CursorToken(7)]);
    assert_eq!(window.message_hook(), None);
    assert_eq!(window.saved_cursor(), None);
}

#[test]
fn fun_017df180_skips_zero_cursor_and_accepts_missing_hook() {
    let mut window = Window {
        saved_cursor: Some(CursorToken(0)),
        ..Window::default()
    };
    let mut host = HideHost::default();

    window.hide(&mut host);

    assert_eq!(host.removed_hooks, [None]);
    assert!(host.restored_cursors.is_empty());
    assert_eq!(window.saved_cursor(), None);
}

#[test]
fn fun_017df1c0_owns_the_initial_label_text_as_status() {
    let mut window = Window::default();
    let mut label_text = String::from("Preparing calculation");

    window.on_create(label_text.as_str());
    label_text.clear();

    assert_eq!(window.status_text(), "Preparing calculation");
}

#[test]
fn close_is_vetoed_until_cancellation_is_requested() {
    let mut window = Window::default();

    assert_eq!(window.query_close(), CloseQueryOutcome::Vetoed);
    window.request_cancellation(None);
    assert_eq!(window.query_close(), CloseQueryOutcome::Allowed);
    assert_eq!(window.query_close(), CloseQueryOutcome::Allowed);
}

#[test]
fn cancellation_sets_the_flag_and_invokes_an_available_callback() {
    let mut window = Window::default();
    let mut callback = CountingCallback::default();

    let _ = window.update(Message::CancelPressed, Some(&mut callback));

    assert!(window.is_cancellation_requested());
    assert_eq!(callback.calls, 1);
}

#[test]
fn missing_callback_keeps_the_recorded_cancellation_request() {
    let mut window = Window::default();

    window.request_cancellation(None);

    assert!(window.is_cancellation_requested());
}

#[test]
fn repeated_requests_invoke_the_callback_each_time() {
    let mut window = Window::default();
    let mut callback = CountingCallback::default();

    window.request_cancellation(Some(&mut callback));
    window.request_cancellation(Some(&mut callback));

    assert!(window.is_cancellation_requested());
    assert_eq!(callback.calls, 2);
}

#[test]
fn owner_adapter_sets_the_calculation_loop_stop_request() {
    let mut owner = CalculationLoopControl::default();
    let mut window = Window::default();

    {
        let mut callback = OwnerCallback::new(&mut owner);
        window.request_cancellation(Some(&mut callback));
    }

    assert!(owner.is_stop_requested());
    assert!(window.is_cancellation_requested());
}

#[test]
fn callback_failure_propagates_after_the_dialog_flag_is_set() {
    let mut window = Window::default();
    let mut callback = PanickingCallback;

    let result = catch_unwind(AssertUnwindSafe(|| {
        window.request_cancellation(Some(&mut callback));
    }));

    assert!(result.is_err());
    assert!(window.is_cancellation_requested());
}

#[test]
fn progress_is_clamped_without_changing_cancellation_state() {
    let mut window = Window::default();

    window.set_progress(110);

    assert_eq!(window.progress_percent(), 100);
    assert!(!window.is_cancellation_requested());
}
