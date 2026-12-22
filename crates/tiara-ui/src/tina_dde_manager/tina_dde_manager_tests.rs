use super::*;

#[derive(Default)]
struct Encoder {
    inputs: Vec<String>,
}

impl DefaultAnsiEncoder for Encoder {
    fn encode_default_ansi(&mut self, text: &str) -> AnsiMessage {
        self.inputs.push(text.to_owned());
        AnsiMessage::from_bytes(text.as_bytes())
    }
}

#[derive(Default)]
struct Edison {
    active: bool,
    deliveries: Vec<Vec<u8>>,
}

impl EdisonTargetAdapter for Edison {
    fn recipient_is_active(&self) -> bool {
        self.active
    }

    fn deliver_to_recipient(&mut self, message: &AnsiMessage) {
        self.deliveries.push(message.as_bytes().to_vec());
    }
}

#[derive(Default)]
struct PcbViewer {
    active: bool,
    recipient_count: usize,
    dde_result: bool,
    recipient_deliveries: Vec<Vec<u8>>,
    dde_deliveries: Vec<Vec<u8>>,
    failures: Vec<String>,
    logs: Vec<(String, Vec<u8>)>,
}

struct MacroHost {
    statuses: Vec<String>,
    logging: bool,
    logs: Vec<String>,
    connections: Vec<DdeConnectionTarget>,
    edison_outcome: DdeConnectionOutcome,
    pcb_outcome: DdeConnectionOutcome,
    failures: Vec<String>,
    edison_initializations: usize,
    reset_required: bool,
    edison_resets: usize,
    edison_shows: usize,
    dde_window_shows: usize,
    dispatched: Vec<String>,
    publications: Vec<(bool, bool)>,
}

impl PcbViewerTargetAdapter for PcbViewer {
    fn recipient_is_active(&self) -> bool {
        self.active
    }

    fn recipient_count(&self) -> usize {
        self.recipient_count
    }

    fn deliver_to_recipient(&mut self, message: &AnsiMessage) {
        self.recipient_deliveries.push(message.as_bytes().to_vec());
    }

    fn send_dde(&mut self, message: &AnsiMessage) -> bool {
        self.dde_deliveries.push(message.as_bytes().to_vec());
        self.dde_result
    }

    fn report_send_failure(&mut self, message: &str) {
        self.failures.push(message.to_owned());
    }

    fn log_send_success(&mut self, prefix: &str, message: &AnsiMessage) {
        self.logs
            .push((prefix.to_owned(), message.as_bytes().to_vec()));
    }
}

impl DdeMacroExecutionHost for MacroHost {
    fn set_server_status(&mut self, status: &str) {
        self.statuses.push(status.to_owned());
    }

    fn macro_logging_enabled(&self) -> bool {
        self.logging
    }

    fn log_macro(&mut self, macro_text: &str) {
        self.logs.push(macro_text.to_owned());
    }

    fn connect(&mut self, target: DdeConnectionTarget) -> DdeConnectionOutcome {
        self.connections.push(target);
        match target {
            DdeConnectionTarget::Edison => self.edison_outcome,
            DdeConnectionTarget::PcbViewer => self.pcb_outcome,
        }
    }

    fn report_connection_failure(&mut self, message: &str) {
        self.failures.push(message.to_owned());
    }

    fn initialize_edison_connection(&mut self) {
        self.edison_initializations = self.edison_initializations.saturating_add(1);
    }

    fn reset_edison_required(&self) -> bool {
        self.reset_required
    }

    fn reset_edison_connection(&mut self) {
        self.edison_resets = self.edison_resets.saturating_add(1);
    }

    fn show_edison(&mut self) {
        self.edison_shows = self.edison_shows.saturating_add(1);
    }

    fn show_dde_window(&mut self) {
        self.dde_window_shows = self.dde_window_shows.saturating_add(1);
    }

    fn dispatch_macro(&mut self, macro_text: &str) {
        self.dispatched.push(macro_text.to_owned());
    }

    fn publish_connection_state(&mut self, edison_changed: bool, pcb_viewer_changed: bool) {
        self.publications.push((edison_changed, pcb_viewer_changed));
    }
}

fn macro_host() -> MacroHost {
    MacroHost {
        statuses: Vec::new(),
        logging: false,
        logs: Vec::new(),
        connections: Vec::new(),
        edison_outcome: DdeConnectionOutcome::default(),
        pcb_outcome: DdeConnectionOutcome::default(),
        failures: Vec::new(),
        edison_initializations: 0,
        reset_required: false,
        edison_resets: 0,
        edison_shows: 0,
        dde_window_shows: 0,
        dispatched: Vec::new(),
        publications: Vec::new(),
    }
}

fn enabled_manager() -> DdeManager {
    DdeManager {
        edison: TargetState {
            enabled: true,
            status: String::new(),
        },
        pcb_viewer: TargetState {
            enabled: true,
            status: String::new(),
        },
        pcb_failure_latched: false,
        show_edison_on_connect: false,
    }
}

#[test]
fn fun_017fe730_form_create_clears_only_connection_and_show_flags() {
    let mut manager = DdeManager {
        edison: TargetState {
            enabled: true,
            status: "Edison Busy".to_owned(),
        },
        pcb_viewer: TargetState {
            enabled: true,
            status: "PCB Ready".to_owned(),
        },
        pcb_failure_latched: true,
        show_edison_on_connect: true,
    };

    manager.form_create();

    assert!(!manager.edison.enabled);
    assert!(!manager.pcb_viewer.enabled);
    assert!(!manager.show_edison_on_connect);
    assert_eq!(manager.edison.status, "Edison Busy");
    assert_eq!(manager.pcb_viewer.status, "PCB Ready");
    assert!(manager.pcb_failure_latched);
}

#[test]
fn fun_017fea90_form_destroy_is_an_explicit_no_op() {
    let manager = DdeManager {
        edison: TargetState {
            enabled: true,
            status: "Edison Busy".to_owned(),
        },
        pcb_viewer: TargetState {
            enabled: true,
            status: "PCB Busy".to_owned(),
        },
        pcb_failure_latched: true,
        show_edison_on_connect: true,
    };
    let expected = manager.clone();

    manager.form_destroy();

    assert_eq!(manager, expected);
}

#[test]
fn fun_017fc9e0_consumes_logged_batch_and_routes_exact_commands() {
    let mut manager = DdeManager {
        pcb_failure_latched: true,
        ..DdeManager::default()
    };
    let mut macros = vec![
        "Connect(Edison)".to_owned(),
        "Connect(PCBViewer)".to_owned(),
        "ShowDDEWindow(PCBViewer)".to_owned(),
        "ShowDDEWindow(Edison)".to_owned(),
        "SetParameters(Edison,x)".to_owned(),
    ];
    let expected_logs = macros
        .iter()
        .cloned()
        .chain([DDE_LOG_SEPARATOR.to_owned()])
        .collect::<Vec<_>>();
    let mut host = macro_host();
    host.logging = true;
    manager.show_edison_on_connect = true;
    host.edison_outcome = DdeConnectionOutcome {
        connected: true,
        state_changed: true,
    };
    host.pcb_outcome = DdeConnectionOutcome {
        connected: true,
        state_changed: false,
    };

    let report = manager.execute_macro_batch(&mut macros, &mut host);

    assert_eq!(report.processed, 5);
    assert!(report.edison_state_changed);
    assert!(!report.pcb_viewer_state_changed);
    assert!(macros.is_empty());
    assert_eq!(host.statuses, ["Busy", "Ready"]);
    assert_eq!(host.logs, expected_logs);
    assert_eq!(
        host.connections,
        [DdeConnectionTarget::Edison, DdeConnectionTarget::PcbViewer]
    );
    assert_eq!(host.edison_initializations, 1);
    assert_eq!(host.edison_shows, 1);
    assert_eq!(host.dde_window_shows, 2);
    assert_eq!(host.dispatched, ["SetParameters(Edison,x)"]);
    assert_eq!(host.publications, [(true, false)]);
    assert!(manager.edison.enabled);
    assert!(manager.pcb_viewer.enabled);
    assert!(!manager.pcb_failure_latched);
}

#[test]
fn fun_017fc9e0_required_reset_disconnects_new_edison_target() {
    let mut manager = DdeManager::default();
    let mut macros = vec!["Connect(Edison)".to_owned()];
    let mut host = macro_host();
    host.reset_required = true;
    manager.show_edison_on_connect = true;
    host.edison_outcome = DdeConnectionOutcome {
        connected: true,
        state_changed: false,
    };

    let report = manager.execute_macro_batch(&mut macros, &mut host);

    assert_eq!(report.processed, 1);
    assert_eq!(host.edison_initializations, 1);
    assert_eq!(host.edison_resets, 1);
    assert_eq!(host.edison_shows, 0);
    assert!(!manager.edison.enabled);
    assert!(host.publications.is_empty());
}

#[test]
fn fun_017fc9e0_reports_connection_failures_and_publishes_changes() {
    let mut manager = DdeManager::default();
    let mut macros = vec![
        "Connect(Edison)".to_owned(),
        "Connect(PCBViewer)".to_owned(),
    ];
    let mut host = macro_host();
    host.edison_outcome.state_changed = false;
    host.pcb_outcome.state_changed = true;

    let report = manager.execute_macro_batch(&mut macros, &mut host);

    assert_eq!(report.processed, 2);
    assert_eq!(host.failures, [EDISON_CONNECT_FAILURE, PCB_CONNECT_FAILURE]);
    assert_eq!(host.statuses, ["Busy", "Ready"]);
    assert!(host.logs.is_empty());
    assert_eq!(host.publications, [(false, true)]);
    assert!(!manager.edison.enabled);
    assert!(!manager.pcb_viewer.enabled);
}

#[test]
fn fun_017fe450_empty_or_disabled_dispatch_is_a_no_op() {
    let mut manager = DdeManager::default();
    let mut edison = Edison::default();
    let mut pcb = PcbViewer {
        dde_result: true,
        ..PcbViewer::default()
    };

    assert!(!manager.dispatch(
        &AnsiMessage::from_bytes(b"message"),
        2,
        true,
        &mut edison,
        &mut pcb,
    ));
    manager.pcb_viewer.enabled = true;
    assert!(!manager.dispatch(&AnsiMessage::from_bytes([]), 2, true, &mut edison, &mut pcb,));
    assert!(pcb.dde_deliveries.is_empty());
}

#[test]
fn fun_017fdf90_edison_uses_active_or_busy_recipient() {
    let message = AnsiMessage::from_bytes(b"Run()");
    let mut manager = enabled_manager();
    let mut edison = Edison {
        active: true,
        ..Edison::default()
    };

    assert!(!manager.deliver_edison(&message, true, &mut edison));
    edison.active = false;
    manager.edison.status = "Still Busy".to_owned();
    assert!(!manager.deliver_edison(&message, true, &mut edison));
    assert_eq!(edison.deliveries, [b"Run()".to_vec(), b"Run()".to_vec()]);
}

#[test]
fn fun_017fe120_prefers_existing_recipient_over_dde() {
    let message = AnsiMessage::from_bytes(b"Board()");
    let mut manager = enabled_manager();
    let mut pcb = PcbViewer {
        recipient_count: 1,
        dde_result: true,
        ..PcbViewer::default()
    };

    assert!(!manager.deliver_pcb_viewer(&message, true, &mut pcb));
    assert_eq!(pcb.recipient_deliveries, [b"Board()".to_vec()]);
    assert!(pcb.dde_deliveries.is_empty());
    assert!(pcb.logs.is_empty());
}

#[test]
fn fun_017fe120_dde_success_is_logged_and_returned() {
    let message = AnsiMessage::from_bytes(b"Board()");
    let mut manager = enabled_manager();
    let mut pcb = PcbViewer {
        dde_result: true,
        ..PcbViewer::default()
    };

    assert!(manager.deliver_pcb_viewer(&message, true, &mut pcb));
    assert_eq!(pcb.dde_deliveries, [b"Board()".to_vec()]);
    assert_eq!(
        pcb.logs,
        [(PCB_SEND_LOG_PREFIX.to_owned(), b"Board()".to_vec())]
    );
    assert!(!manager.pcb_failure_latched);
}

#[test]
fn fun_017fe120_failure_is_reported_and_latched() {
    let message = AnsiMessage::from_bytes(b"Board()");
    let mut manager = enabled_manager();
    let mut pcb = PcbViewer::default();

    assert!(!manager.deliver_pcb_viewer(&message, true, &mut pcb));
    assert!(manager.pcb_failure_latched);
    assert_eq!(pcb.failures, [PCB_SEND_FAILURE]);
    assert!(!manager.deliver_pcb_viewer(&message, true, &mut pcb));
    assert_eq!(pcb.dde_deliveries.len(), 1);
}

#[test]
fn fun_017fdb10_one_active_recipient_forwards_to_both_enabled_targets() {
    let message = AnsiMessage::from_bytes(b"Sync()");
    let mut manager = enabled_manager();
    let mut edison = Edison {
        active: true,
        ..Edison::default()
    };
    let mut pcb = PcbViewer::default();

    assert!(!manager.deliver_both(&message, true, &mut edison, &mut pcb));
    assert_eq!(edison.deliveries, [b"Sync()".to_vec()]);
    assert_eq!(pcb.recipient_deliveries, [b"Sync()".to_vec()]);
    assert!(pcb.dde_deliveries.is_empty());
}

#[test]
fn fun_017fe450_invalid_target_index_uses_both_path() {
    let message = AnsiMessage::from_bytes(b"Sync()");
    let mut manager = enabled_manager();
    let mut edison = Edison {
        active: true,
        ..Edison::default()
    };
    let mut pcb = PcbViewer::default();

    assert!(!manager.dispatch(&message, -1, true, &mut edison, &mut pcb));
    assert_eq!(edison.deliveries.len(), 1);
    assert_eq!(pcb.recipient_deliveries.len(), 1);
}

#[test]
fn fun_017fe650_send_encodes_and_preserves_the_form_controls() {
    let mut window = Window {
        manager: enabled_manager(),
        message_text: "Connect()".to_owned(),
        history: vec!["old".to_owned()],
        selected_target: Some(TargetSelection::Edison),
    };
    let mut encoder = Encoder::default();
    let mut edison = Edison {
        active: true,
        ..Edison::default()
    };
    let mut pcb = PcbViewer::default();

    window.send(&mut encoder, &mut edison, &mut pcb);

    assert_eq!(encoder.inputs, ["Connect()"]);
    assert_eq!(edison.deliveries, [b"Connect()".to_vec()]);
    assert_eq!(window.message_text, "Connect()");
    assert_eq!(window.history, ["old"]);
    assert_eq!(window.selected_target(), Some(TargetSelection::Edison));
}

#[test]
fn fun_017fe700_clear_removes_only_history_lines() {
    let mut window = Window {
        manager: enabled_manager(),
        message_text: "keep".to_owned(),
        history: vec!["one".to_owned(), "two".to_owned()],
        selected_target: Some(TargetSelection::Viewer),
    };

    assert_eq!(window.update(Message::ClearHistory), None);

    assert!(window.history.is_empty());
    assert_eq!(window.message_text, "keep");
    assert_eq!(window.selected_target(), Some(TargetSelection::Viewer));
    assert!(window.manager.edison.enabled);
    assert!(window.manager.pcb_viewer.enabled);
}
