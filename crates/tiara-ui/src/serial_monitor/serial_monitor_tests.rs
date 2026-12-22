use super::*;

#[derive(Debug, Default)]
struct TestBackend {
    encoded: Vec<String>,
    sends: Vec<(u64, Vec<u8>)>,
    encoding_error: bool,
    send_error: bool,
}

impl Backend for TestBackend {
    fn encode_default_ansi(&mut self, text: &str) -> Result<Vec<u8>, Error> {
        self.encoded.push(text.to_owned());
        if self.encoding_error {
            Err(Error::Encoding(String::from("encoding failed")))
        } else {
            Ok(text.as_bytes().to_vec())
        }
    }

    fn send_text(&mut self, handle: u64, payload: &[u8]) -> Result<(), Error> {
        if self.send_error {
            Err(Error::Backend(String::from("send failed")))
        } else {
            self.sends.push((handle, payload.to_vec()));
            Ok(())
        }
    }
}

#[derive(Debug, Default)]
struct TestLifecycleAdapter {
    loaded: Option<u32>,
    load_error: bool,
    save_error: bool,
    saved: Vec<u32>,
    events: Vec<&'static str>,
}

impl LifecycleAdapter for TestLifecycleAdapter {
    fn load_serial_monitor_options(&mut self) -> Result<Option<u32>, Error> {
        if self.load_error {
            Err(Error::Backend(String::from("load failed")))
        } else {
            Ok(self.loaded)
        }
    }

    fn save_serial_monitor_options(&mut self, options: u32) -> Result<(), Error> {
        if self.save_error {
            Err(Error::Backend(String::from("save failed")))
        } else {
            self.saved.push(options);
            self.events.push("save");
            Ok(())
        }
    }

    fn request_release_on_close(&mut self) {
        self.events.push("release");
    }

    fn clear_window_registration(&mut self) {
        self.events.push("clear registration");
    }
}

#[derive(Debug, Default)]
struct TestPollAdapter {
    results: Vec<Option<String>>,
    handles: Vec<u64>,
    refreshes: usize,
}

impl PollAdapter for TestPollAdapter {
    fn poll_text(&mut self, handle: u64) -> Result<Option<String>, Error> {
        self.handles.push(handle);
        Ok(self.results.pop().flatten())
    }

    fn refresh_application(&mut self) {
        self.refreshes += 1;
    }
}

#[test]
fn create_applies_recovered_native_and_checkbox_defaults() {
    let window = Window::new();

    assert_eq!(window.terminal_state, TerminalState::Inactive);
    assert_eq!(
        window.native_startup_configuration(),
        NativeStartupConfiguration {
            field_0730: 0,
            field_0734: 8,
            field_0738: 1,
            field_073c: 115_200,
            field_0744: 0,
        }
    );
    assert_eq!(
        window.line_endings(),
        LineEndings {
            carriage_return: true,
            line_feed: false,
        }
    );
}

#[test]
fn show_loads_option_bits_and_uses_one_when_value_is_absent() {
    let mut window = Window::new();
    let mut adapter = TestLifecycleAdapter::default();

    window.show(&mut adapter).unwrap();
    assert_eq!(window.line_endings(), line_endings_from_options(1));

    adapter.loaded = Some(2);
    window.show(&mut adapter).unwrap();
    assert_eq!(window.line_endings(), line_endings_from_options(2));
}

#[test]
fn close_saves_option_bits_then_releases_and_unregisters_window() {
    let mut window = Window::new();
    window.activate(27);
    window.update(Message::AddLineFeedChanged(true));
    let mut adapter = TestLifecycleAdapter::default();

    window.close(&mut adapter).unwrap();

    assert_eq!(adapter.saved, [3]);
    assert_eq!(adapter.events, ["save", "release", "clear registration"]);
    assert_eq!(window.terminal_state, TerminalState::Inactive);
}

#[test]
fn close_stops_before_lifecycle_changes_when_settings_write_fails() {
    let mut window = Window::new();
    window.activate(27);
    let mut adapter = TestLifecycleAdapter {
        save_error: true,
        ..TestLifecycleAdapter::default()
    };

    assert!(window.close(&mut adapter).is_err());
    assert!(adapter.events.is_empty());
    assert_eq!(window.terminal_state, TerminalState::Active { handle: 27 });
}

#[test]
fn timer_skips_inactive_window_and_refreshes_each_normal_active_poll() {
    let mut window = Window::new();
    let mut adapter = TestPollAdapter::default();

    assert_eq!(window.poll_timer(&mut adapter), Ok(PollOutcome::Inactive));
    assert!(adapter.handles.is_empty());
    assert_eq!(adapter.refreshes, 0);

    window.activate(41);
    adapter.results.push(None);
    assert_eq!(window.poll_timer(&mut adapter), Ok(PollOutcome::NoData));
    assert_eq!(adapter.handles, [41]);
    assert_eq!(adapter.refreshes, 1);

    adapter.results.push(Some(String::from("answer")));
    assert_eq!(window.poll_timer(&mut adapter), Ok(PollOutcome::Appended));
    assert_eq!(window.received_text(), "answer");
    assert_eq!(adapter.handles, [41, 41]);
    assert_eq!(adapter.refreshes, 2);
}

#[test]
fn key_down_sends_only_enter_while_terminal_is_active() {
    let mut window = Window::new();
    window.set_send_text("AT");
    let mut backend = TestBackend::default();

    assert_eq!(
        window.send_key_down(u16::from(b'A'), &mut backend),
        Ok(KeyDownOutcome::Ignored)
    );
    assert_eq!(
        window.send_key_down(ENTER_KEY_CODE, &mut backend),
        Ok(KeyDownOutcome::Ignored)
    );
    assert_eq!(window.send_text(), "AT");

    window.activate(55);
    assert_eq!(
        window.send_key_down(ENTER_KEY_CODE, &mut backend),
        Ok(KeyDownOutcome::Sent)
    );
    assert_eq!(backend.sends, [(55, b"AT\r\0".to_vec())]);
    assert!(window.send_text().is_empty());
}

#[test]
fn clear_received_changes_only_the_visible_history() {
    let mut window = Window::default();
    window.append_received("reply");
    window.set_send_text("command");
    window.activate(7);

    window.clear_received();

    assert!(window.received_text().is_empty());
    assert_eq!(window.send_text(), "command");
    assert_eq!(window.terminal_state, TerminalState::Active { handle: 7 });
}

#[test]
fn inactive_send_is_a_complete_noop() {
    let mut window = Window::default();
    window.set_send_text("AT");
    let mut backend = TestBackend::default();

    assert_eq!(window.send_now(&mut backend), Ok(SendOutcome::Inactive));
    assert_eq!(window.send_text(), "AT");
    assert!(backend.encoded.is_empty());
    assert!(backend.sends.is_empty());
}

#[test]
fn active_send_encodes_adds_line_endings_dispatches_and_clears() {
    let mut window = Window::default();
    window.activate(42);
    window.set_send_text("AT");
    window.update(Message::AddLineFeedChanged(true));
    let mut backend = TestBackend::default();

    assert_eq!(window.send_now(&mut backend), Ok(SendOutcome::Sent));
    assert_eq!(backend.encoded, [String::from("AT")]);
    assert_eq!(backend.sends, [(42, b"AT\r\n\0".to_vec())]);
    assert!(window.send_text().is_empty());
    assert!(window.received_text().is_empty());
}

#[test]
fn active_empty_send_still_calls_backend() {
    let mut window = Window::default();
    window.activate(9);
    let mut backend = TestBackend::default();

    assert_eq!(window.send_now(&mut backend), Ok(SendOutcome::Sent));
    assert_eq!(backend.sends, [(9, b"\r\0".to_vec())]);
}

#[test]
fn adapter_failure_preserves_send_input() {
    let mut window = Window::default();
    window.activate(9);
    window.set_send_text("retry me");
    let mut backend = TestBackend {
        send_error: true,
        ..TestBackend::default()
    };

    assert!(window.send_now(&mut backend).is_err());
    assert_eq!(window.send_text(), "retry me");
}

#[test]
fn timed_sequence_editor_stages_a_fresh_copy() {
    let mut window = Window::default();
    let config = TimedSequenceConfig {
        enabled: true,
        lines: vec![String::from("10, 1")],
    };
    window.set_timed_sequence(&config);

    let mut editor = window.open_timed_sequence_editor();
    editor.clear_staged_lines();

    assert_eq!(window.timed_sequence(), config);
    assert!(editor.staged_lines().is_empty());
}

#[test]
fn iced_commands_expose_distinct_host_actions() {
    let mut window = Window::default();

    window.update(Message::SendRequested);
    assert_eq!(window.take_pending_action(), Some(PendingAction::SendNow));
    window.update(Message::OpenTimedSequence);
    assert_eq!(
        window.take_pending_action(),
        Some(PendingAction::OpenTimedSequence)
    );
}
