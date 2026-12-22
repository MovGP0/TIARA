use std::time::Duration;

use super::*;

struct Host {
    now: Instant,
    calls: Vec<&'static str>,
    close_result: Result<PopupCloseOutcome, &'static str>,
}

impl PopupDeactivationHost for Host {
    type Error = &'static str;

    fn monotonic_now(&mut self) -> Instant {
        self.calls.push("now");
        self.now
    }

    fn request_close(&mut self) -> Result<PopupCloseOutcome, Self::Error> {
        self.calls.push("close");
        self.close_result
    }
}

#[test]
fn fun_0186bf90_records_time_before_successful_close() {
    let now = Instant::now();
    let mut state = PopupLifecycleState::default();
    let mut host = Host {
        now,
        calls: Vec::new(),
        close_result: Ok(PopupCloseOutcome::Closed),
    };

    let result = state.deactivate(&mut host);

    assert_eq!(result, Ok(PopupCloseOutcome::Closed));
    assert_eq!(host.calls, ["now", "close"]);
    assert_eq!(state.last_deactivated_at(), Some(now));
}

#[test]
fn fun_0186bf90_close_failure_keeps_latest_monotonic_time() {
    let old = Instant::now();
    let now = old + Duration::from_millis(25);
    let mut state = PopupLifecycleState {
        last_deactivated_at: Some(old),
        modal_result: 0,
    };
    let mut host = Host {
        now,
        calls: Vec::new(),
        close_result: Err("close failed"),
    };

    let result = state.deactivate(&mut host);

    assert_eq!(result, Err("close failed"));
    assert_eq!(host.calls, ["now", "close"]);
    assert_eq!(state.last_deactivated_at(), Some(now));
}

#[test]
fn fun_0186c0b0_modeless_close_changes_action_to_free() {
    let state = PopupLifecycleState::default();
    let mut action = PopupCloseAction::Hide;

    state.form_close(&mut action);

    assert_eq!(action, PopupCloseAction::Free);
}

#[test]
fn fun_0186c0b0_modal_close_preserves_supplied_action() {
    let state = PopupLifecycleState {
        last_deactivated_at: Some(Instant::now()),
        modal_result: 2,
    };

    for expected in [
        PopupCloseAction::None,
        PopupCloseAction::Hide,
        PopupCloseAction::Free,
        PopupCloseAction::Minimize,
    ] {
        let mut action = expected;
        state.form_close(&mut action);
        assert_eq!(action, expected);
    }
}
