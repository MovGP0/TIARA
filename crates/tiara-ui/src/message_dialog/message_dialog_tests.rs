use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    AcquireProcess,
    AcquireWindow(ResourceHandle),
    ReleaseWindow(Option<ResourceHandle>),
    ReleaseProcess(ResourceHandle),
}

#[derive(Debug, Default)]
struct Host {
    calls: Vec<Call>,
    process: Option<ResourceHandle>,
    window: Option<ResourceHandle>,
}

impl MessageDialogResourceHost for Host {
    fn acquire_process_resource(&mut self) -> Option<ResourceHandle> {
        self.calls.push(Call::AcquireProcess);
        self.process
    }

    fn acquire_window_resource(&mut self, window: ResourceHandle) -> Option<ResourceHandle> {
        self.calls.push(Call::AcquireWindow(window));
        self.window
    }

    fn release_window_resource(&mut self, resource: Option<ResourceHandle>) {
        self.calls.push(Call::ReleaseWindow(resource));
    }

    fn release_process_resource(&mut self, resource: ResourceHandle) {
        self.calls.push(Call::ReleaseProcess(resource));
    }
}

#[test]
fn show_acquires_both_handles_and_closes_the_gate() {
    let mut host = Host {
        process: Some(11),
        window: Some(22),
        ..Host::default()
    };

    let state = show_message_dialog(7, &mut host);

    assert_eq!(
        state,
        MessageDialogState {
            process_resource: Some(11),
            window_resource: Some(22),
            close_allowed: false,
        }
    );
    assert_eq!(host.calls, [Call::AcquireProcess, Call::AcquireWindow(7)]);
    assert!(!can_close_message_dialog(&state));
}

#[test]
fn a_failed_acquisition_is_stored_without_a_check() {
    let mut host = Host::default();

    let state = show_message_dialog(7, &mut host);

    assert_eq!(state.process_resource, None);
    assert_eq!(state.window_resource, None);
}

#[test]
fn hide_releases_the_window_handle_even_when_absent_but_guards_the_process_handle() {
    let mut host = Host::default();

    hide_message_dialog(
        &MessageDialogState {
            process_resource: None,
            window_resource: None,
            close_allowed: false,
        },
        &mut host,
    );
    assert_eq!(host.calls, [Call::ReleaseWindow(None)]);

    host.calls.clear();
    hide_message_dialog(
        &MessageDialogState {
            process_resource: Some(11),
            window_resource: Some(22),
            close_allowed: true,
        },
        &mut host,
    );
    assert_eq!(
        host.calls,
        [Call::ReleaseWindow(Some(22)), Call::ReleaseProcess(11)]
    );
}

#[test]
fn hide_repeats_its_releases_because_the_recovered_handler_clears_nothing() {
    let mut host = Host::default();
    let state = MessageDialogState {
        process_resource: Some(11),
        window_resource: Some(22),
        close_allowed: false,
    };

    hide_message_dialog(&state, &mut host);
    hide_message_dialog(&state, &mut host);

    assert_eq!(
        host.calls,
        [
            Call::ReleaseWindow(Some(22)),
            Call::ReleaseProcess(11),
            Call::ReleaseWindow(Some(22)),
            Call::ReleaseProcess(11),
        ]
    );
}

#[test]
fn the_close_query_only_reports_the_stored_gate() {
    let mut host = Host::default();
    let mut window = Window::new("Msg1".to_owned(), "Msg2".to_owned());

    window.show(3, &mut host);
    assert!(!can_close_message_dialog(window.state()));

    window.allow_close();
    assert!(can_close_message_dialog(window.state()));

    window.show(3, &mut host);
    assert!(!can_close_message_dialog(window.state()));
}

#[test]
fn iced_messages_replace_the_two_recovered_label_lines() {
    let mut window = Window::new("Msg1".to_owned(), "Msg2".to_owned());

    window.update(Message::FirstLineChanged("Working".to_owned()));
    window.update(Message::SecondLineChanged("Please wait".to_owned()));

    assert_eq!(window.first_line, "Working");
    assert_eq!(window.second_line, "Please wait");
}
