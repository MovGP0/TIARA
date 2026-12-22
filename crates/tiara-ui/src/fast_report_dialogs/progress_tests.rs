use super::*;

struct Host {
    calls: Vec<String>,
    owner: Option<OwnerIdentity>,
    allow_follow_up: bool,
}

struct CloseHost {
    calls: usize,
    result: Result<(), &'static str>,
}

impl ProgressCloseHost for CloseHost {
    type Error = &'static str;

    fn request_close(&mut self) -> Result<(), Self::Error> {
        self.calls = self.calls.saturating_add(1);
        self.result
    }
}

impl ProgressLifecycleHost for Host {
    fn active_owner(&mut self) -> Option<OwnerIdentity> {
        self.calls.push("active owner".to_owned());
        self.owner
    }

    fn set_owner_enabled(&mut self, owner: OwnerIdentity, enabled: bool) {
        self.calls
            .push(format!("owner {} enabled {enabled}", owner.0));
    }

    fn refresh_progress(&mut self, position: u16) {
        self.calls.push(format!("refresh {position}"));
    }

    fn creation_policy_allows_follow_up(&mut self) -> bool {
        self.calls.push("query follow-up".to_owned());
        self.allow_follow_up
    }

    fn apply_creation_follow_up(&mut self, enabled: bool) {
        self.calls.push(format!("apply follow-up {enabled}"));
    }
}

#[test]
fn fun_0181c860_disables_owner_initializes_progress_and_applies_follow_up() {
    let mut window = Window {
        owner: Some(OwnerIdentity(1)),
        message: "Preparing".to_owned(),
        minimum: 20,
        maximum: 40,
        position: 30,
        termination_requested: true,
    };
    let mut host = Host {
        calls: Vec::new(),
        owner: Some(OwnerIdentity(7)),
        allow_follow_up: true,
    };

    window.form_create(&mut host);

    assert_eq!(window.owner(), Some(OwnerIdentity(7)));
    assert_eq!(
        (window.minimum, window.maximum, window.position),
        (0, 100, 0)
    );
    assert_eq!(window.message, "Preparing");
    assert_eq!(
        host.calls,
        [
            "active owner",
            "owner 7 enabled false",
            "refresh 0",
            "query follow-up",
            "apply follow-up true",
        ]
    );
}

#[test]
fn fun_0181c860_missing_owner_and_false_policy_skip_optional_calls() {
    let mut window = Window::default();
    let mut host = Host {
        calls: Vec::new(),
        owner: None,
        allow_follow_up: false,
    };

    window.form_create(&mut host);

    assert_eq!(window.owner(), None);
    assert_eq!(host.calls, ["active owner", "refresh 0", "query follow-up"]);
    assert_eq!(window.update(Message::Cancel), Action::CancelRequested);
}

#[test]
fn fun_0181c8f0_destroy_reenables_only_a_captured_owner() {
    let mut window = Window::default();
    let mut host = Host {
        calls: Vec::new(),
        owner: Some(OwnerIdentity(9)),
        allow_follow_up: false,
    };
    window.form_create(&mut host);
    host.calls.clear();
    let expected = window.clone();

    window.form_destroy(&mut host);

    assert_eq!(host.calls, ["owner 9 enabled true"]);
    assert_eq!(window, expected);

    host.calls.clear();
    Window::default().form_destroy(&mut host);
    assert!(host.calls.is_empty());
}

#[test]
fn fun_0181c920_hide_reuses_owner_reenable_behavior() {
    let window = Window {
        owner: Some(OwnerIdentity(11)),
        message: "keep".to_owned(),
        minimum: 2,
        maximum: 80,
        position: 30,
        termination_requested: true,
    };
    let expected = window.clone();
    let mut host = Host {
        calls: Vec::new(),
        owner: None,
        allow_follow_up: false,
    };

    window.form_hide(&mut host);

    assert_eq!(host.calls, ["owner 11 enabled true"]);
    assert_eq!(window, expected);
}

#[test]
fn fun_0181ccc0_cancel_sets_termination_before_close() {
    let mut window = Window::default();
    let mut host = CloseHost {
        calls: 0,
        result: Ok(()),
    };

    let result = window.cancel(&mut host);

    assert_eq!(result, Ok(()));
    assert!(window.termination_requested);
    assert_eq!(host.calls, 1);
}

#[test]
fn fun_0181ccc0_close_error_keeps_termination_requested() {
    let mut window = Window::default();
    let mut host = CloseHost {
        calls: 0,
        result: Err("close failed"),
    };

    let result = window.cancel(&mut host);

    assert_eq!(result, Err("close failed"));
    assert!(window.termination_requested);
    assert_eq!(host.calls, 1);
}
