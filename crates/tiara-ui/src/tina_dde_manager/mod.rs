//! TINA DDE Manager state and typed target adapters.

use iced::widget::{button, column, container, radio, row, scrollable, text, text_input};
use iced::{Element, Length};

pub const TITLE: &str = "TINA DDE Manager";
pub const PCB_SEND_FAILURE: &str = "Tina SendDDEMessage failed to PCBViewer!";
pub const PCB_SEND_LOG_PREFIX: &str = "Tina DDE Log - DDE Message sent: ";
pub const EDISON_CONNECT_FAILURE: &str = "Tina could not connect to Edison!";
pub const PCB_CONNECT_FAILURE: &str = "Tina could not connect to PCBViewer!";
pub const DDE_LOG_SEPARATOR: &str = "--------------------";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnsiMessage(Vec<u8>);

impl AnsiMessage {
    #[must_use]
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Self {
        Self(bytes.into())
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    #[must_use]
    // `Vec::is_empty` is not const until after the workspace MSRV of 1.85.
    #[allow(clippy::missing_const_for_fn)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Converts user text with the host process default ANSI code page.
pub trait DefaultAnsiEncoder {
    fn encode_default_ansi(&mut self, text: &str) -> AnsiMessage;
}

/// Provides the recoverable Edison recipient operations.
pub trait EdisonTargetAdapter {
    fn recipient_is_active(&self) -> bool;
    fn deliver_to_recipient(&mut self, message: &AnsiMessage);
}

/// Provides the recoverable PCB Viewer recipient and DDE operations.
pub trait PcbViewerTargetAdapter {
    fn recipient_is_active(&self) -> bool;
    fn recipient_count(&self) -> usize;
    fn deliver_to_recipient(&mut self, message: &AnsiMessage);
    fn send_dde(&mut self, message: &AnsiMessage) -> bool;
    fn report_send_failure(&mut self, message: &str);
    fn log_send_success(&mut self, prefix: &str, message: &AnsiMessage);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DdeConnectionTarget {
    Edison,
    PcbViewer,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DdeConnectionOutcome {
    pub connected: bool,
    pub state_changed: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DdeMacroBatchReport {
    pub processed: usize,
    pub edison_state_changed: bool,
    pub pcb_viewer_state_changed: bool,
}

pub trait DdeMacroExecutionHost {
    fn set_server_status(&mut self, status: &str);
    fn macro_logging_enabled(&self) -> bool;
    fn log_macro(&mut self, macro_text: &str);
    fn connect(&mut self, target: DdeConnectionTarget) -> DdeConnectionOutcome;
    fn report_connection_failure(&mut self, message: &str);
    fn initialize_edison_connection(&mut self);
    fn reset_edison_required(&self) -> bool;
    fn reset_edison_connection(&mut self);
    fn show_edison(&mut self);
    fn show_dde_window(&mut self);
    fn dispatch_macro(&mut self, macro_text: &str);
    fn publish_connection_state(&mut self, edison_changed: bool, pcb_viewer_changed: bool);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetSelection {
    Both,
    Edison,
    Viewer,
}

impl TargetSelection {
    /// Preserves the recovered dispatcher rule: only indexes 1 and 2 select a
    /// single target. Every other value selects both targets.
    #[must_use]
    pub const fn from_item_index(index: i32) -> Self {
        match index {
            1 => Self::Edison,
            2 => Self::Viewer,
            _ => Self::Both,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TargetState {
    pub enabled: bool,
    pub status: String,
}

impl TargetState {
    fn is_busy(&self) -> bool {
        self.enabled && self.status.contains("Busy")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DdeManager {
    pub edison: TargetState,
    pub pcb_viewer: TargetState,
    pub pcb_failure_latched: bool,
    pub show_edison_on_connect: bool,
}

impl DdeManager {
    /// Initializes the TINA DDE manager form connection state.
    ///
    /// Ports Ghidra function `0x017FE730`, symbol `FUN_017fe730`, recovered as
    /// `TinaDDEMgr.OnCreate`. Both target-enabled flags and the automatic Edison
    /// show flag start clear. Status text and the independent PCB send-failure
    /// latch are not changed by this handler.
    pub const fn form_create(&mut self) {
        self.edison.enabled = false;
        self.pcb_viewer.enabled = false;
        self.show_edison_on_connect = false;
    }

    /// Handles TINA DDE manager form destruction without additional work.
    ///
    /// Ports Ghidra function `0x017FEA90`, symbol `FUN_017fea90`, recovered as
    /// `TinaDDEMgr.OnDestroy`. The recovered handler returns immediately, so
    /// Rust ownership performs normal cleanup and all manager state is unchanged.
    pub const fn form_destroy(&self) {}

    /// Executes a received batch of TINA DDE macros.
    ///
    /// Ports Ghidra function `0x017FC9E0`, symbol `FUN_017fc9e0`, recovered as
    /// `TinaDDEMgr.TinaServer.OnExecuteMacro`. The coordinator marks the server
    /// Busy, consumes every command in order, handles the two exact Connect and
    /// `ShowDDEWindow` commands, delegates other macros, publishes accumulated
    /// connection changes, and restores Ready. Optional logging records each
    /// command and one final separator.
    pub fn execute_macro_batch(
        &mut self,
        macros: &mut Vec<String>,
        host: &mut impl DdeMacroExecutionHost,
    ) -> DdeMacroBatchReport {
        host.set_server_status("Busy");
        let mut report = DdeMacroBatchReport::default();

        for macro_text in std::mem::take(macros) {
            if host.macro_logging_enabled() {
                host.log_macro(&macro_text);
            }

            match macro_text.as_str() {
                "Connect(Edison)" => {
                    let outcome = host.connect(DdeConnectionTarget::Edison);
                    report.edison_state_changed |= outcome.state_changed;
                    if outcome.connected {
                        self.edison.enabled = true;
                        host.initialize_edison_connection();
                        if host.reset_edison_required() {
                            host.reset_edison_connection();
                            self.edison.enabled = false;
                        } else if self.show_edison_on_connect {
                            host.show_edison();
                        }
                    } else {
                        host.report_connection_failure(EDISON_CONNECT_FAILURE);
                    }
                }
                "Connect(PCBViewer)" => {
                    let outcome = host.connect(DdeConnectionTarget::PcbViewer);
                    report.pcb_viewer_state_changed |= outcome.state_changed;
                    if outcome.connected {
                        self.pcb_viewer.enabled = true;
                        self.pcb_failure_latched = false;
                    } else {
                        host.report_connection_failure(PCB_CONNECT_FAILURE);
                    }
                }
                "ShowDDEWindow(PCBViewer)" | "ShowDDEWindow(Edison)" => {
                    host.show_dde_window();
                }
                _ => host.dispatch_macro(&macro_text),
            }
            report.processed = report.processed.saturating_add(1);
        }

        if host.macro_logging_enabled() {
            host.log_macro(DDE_LOG_SEPARATOR);
        }
        if report.edison_state_changed || report.pcb_viewer_state_changed {
            host.publish_connection_state(
                report.edison_state_changed,
                report.pcb_viewer_state_changed,
            );
        }
        host.set_server_status("Ready");
        report
    }

    fn recipient_route_is_active(
        &self,
        edison: &impl EdisonTargetAdapter,
        pcb_viewer: &impl PcbViewerTargetAdapter,
    ) -> bool {
        (self.edison.enabled && edison.recipient_is_active())
            || (self.pcb_viewer.enabled && pcb_viewer.recipient_is_active())
            || self.edison.is_busy()
            || self.pcb_viewer.is_busy()
    }

    /// Ports Ghidra function `FUN_017fdb10` at `0x017FDB10`.
    ///
    /// An active recipient or a status containing `Busy` selects the callback
    /// route for every enabled target. Otherwise, PCB Viewer can use its DDE
    /// fallback while its failure latch is clear. The legacy Boolean result is
    /// true only when that fallback reports success.
    pub fn deliver_both(
        &mut self,
        message: &AnsiMessage,
        forward_to_recipient: bool,
        edison: &mut impl EdisonTargetAdapter,
        pcb_viewer: &mut impl PcbViewerTargetAdapter,
    ) -> bool {
        if self.recipient_route_is_active(edison, pcb_viewer) {
            if forward_to_recipient {
                if self.edison.enabled {
                    edison.deliver_to_recipient(message);
                }
                if self.pcb_viewer.enabled {
                    pcb_viewer.deliver_to_recipient(message);
                }
            }
            return false;
        }

        self.deliver_pcb_fallback(message, forward_to_recipient, pcb_viewer)
    }

    /// Ports Ghidra function `FUN_017fdf90` at `0x017FDF90`.
    ///
    /// Edison receives a callback only when it is enabled and either its
    /// recipient is active or its nonempty status contains `Busy`.
    pub fn deliver_edison(
        &self,
        message: &AnsiMessage,
        forward_to_recipient: bool,
        edison: &mut impl EdisonTargetAdapter,
    ) -> bool {
        let callback_is_eligible =
            self.edison.enabled && (edison.recipient_is_active() || self.edison.is_busy());
        if callback_is_eligible && forward_to_recipient {
            edison.deliver_to_recipient(message);
        }
        false
    }

    /// Ports Ghidra function `FUN_017fe120` at `0x017FE120`.
    ///
    /// An active or busy PCB Viewer uses its recipient callback. Otherwise,
    /// the target uses an existing recipient when forwarding is enabled, then
    /// falls back to DDE while its failure latch is clear.
    pub fn deliver_pcb_viewer(
        &mut self,
        message: &AnsiMessage,
        forward_to_recipient: bool,
        pcb_viewer: &mut impl PcbViewerTargetAdapter,
    ) -> bool {
        let callback_is_eligible = self.pcb_viewer.enabled
            && (pcb_viewer.recipient_is_active() || self.pcb_viewer.is_busy());
        if callback_is_eligible {
            if forward_to_recipient {
                pcb_viewer.deliver_to_recipient(message);
            }
            return false;
        }

        self.deliver_pcb_fallback(message, forward_to_recipient, pcb_viewer)
    }

    fn deliver_pcb_fallback(
        &mut self,
        message: &AnsiMessage,
        forward_to_recipient: bool,
        pcb_viewer: &mut impl PcbViewerTargetAdapter,
    ) -> bool {
        if !self.pcb_viewer.enabled || self.pcb_failure_latched {
            return false;
        }
        if forward_to_recipient && pcb_viewer.recipient_count() > 0 {
            pcb_viewer.deliver_to_recipient(message);
            return false;
        }

        let sent = pcb_viewer.send_dde(message);
        if sent {
            pcb_viewer.log_send_success(PCB_SEND_LOG_PREFIX, message);
        } else {
            pcb_viewer.report_send_failure(PCB_SEND_FAILURE);
            self.pcb_failure_latched = true;
        }
        sent
    }

    /// Ports Ghidra function `FUN_017fe450` at `0x017FE450`.
    ///
    /// Empty messages and a manager with no enabled targets are no-ops. Target
    /// index 1 selects Edison, index 2 selects PCB Viewer, and all other values
    /// select both targets.
    pub fn dispatch(
        &mut self,
        message: &AnsiMessage,
        item_index: i32,
        forward_to_recipient: bool,
        edison: &mut impl EdisonTargetAdapter,
        pcb_viewer: &mut impl PcbViewerTargetAdapter,
    ) -> bool {
        if message.is_empty() || (!self.edison.enabled && !self.pcb_viewer.enabled) {
            return false;
        }

        match TargetSelection::from_item_index(item_index) {
            TargetSelection::Both => {
                self.deliver_both(message, forward_to_recipient, edison, pcb_viewer)
            }
            TargetSelection::Edison => self.deliver_edison(message, forward_to_recipient, edison),
            TargetSelection::Viewer => {
                self.deliver_pcb_viewer(message, forward_to_recipient, pcb_viewer)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    SendRequested,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    MessageChanged(String),
    TargetSelected(TargetSelection),
    Send,
    ClearHistory,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Window {
    pub manager: DdeManager,
    pub message_text: String,
    pub history: Vec<String>,
    selected_target: Option<TargetSelection>,
}

impl Window {
    pub fn update(&mut self, message: Message) -> Option<Action> {
        match message {
            Message::MessageChanged(value) => {
                self.message_text = value;
                None
            }
            Message::TargetSelected(target) => {
                self.selected_target = Some(target);
                None
            }
            Message::Send => Some(Action::SendRequested),
            Message::ClearHistory => {
                self.clear_history();
                None
            }
        }
    }

    #[must_use]
    pub const fn selected_target(&self) -> Option<TargetSelection> {
        self.selected_target
    }

    /// Ports Ghidra function `FUN_017fe650` at `0x017FE650`.
    ///
    /// Reads the input, converts it through the default-ANSI adapter, and
    /// dispatches with recipient forwarding enabled. The input and selection
    /// remain unchanged, and the legacy dispatch result is ignored.
    pub fn send(
        &mut self,
        encoder: &mut impl DefaultAnsiEncoder,
        edison: &mut impl EdisonTargetAdapter,
        pcb_viewer: &mut impl PcbViewerTargetAdapter,
    ) {
        let message = encoder.encode_default_ansi(&self.message_text);
        let item_index = self.selected_target.map_or(-1, |target| match target {
            TargetSelection::Both => 0,
            TargetSelection::Edison => 1,
            TargetSelection::Viewer => 2,
        });
        let _ = self
            .manager
            .dispatch(&message, item_index, true, edison, pcb_viewer);
    }

    /// Ports Ghidra function `FUN_017fe700` at `0x017FE700`.
    ///
    /// Clears every current history line without changing the input, target,
    /// or connection state.
    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let targets = column![
            radio(
                "Both",
                TargetSelection::Both,
                self.selected_target,
                Message::TargetSelected,
            ),
            radio(
                "Edison",
                TargetSelection::Edison,
                self.selected_target,
                Message::TargetSelected,
            ),
            radio(
                "Viewer",
                TargetSelection::Viewer,
                self.selected_target,
                Message::TargetSelected,
            ),
        ]
        .spacing(4);
        let controls = column![targets, button("Clear").on_press(Message::ClearHistory)].spacing(8);
        let history = self.history.join("\n");

        container(column![
            row![
                text_input("Message", &self.message_text)
                    .on_input(Message::MessageChanged)
                    .width(Length::Fill),
                button("Send").on_press(Message::Send),
            ]
            .spacing(8),
            row![
                scrollable(text(history)).width(Length::Fill),
                controls.width(Length::Fixed(80.0)),
            ]
            .spacing(8)
            .height(Length::Fill),
        ])
        .padding(8)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

#[cfg(test)]
mod tina_dde_manager_tests;
