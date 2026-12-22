use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::shared::window_shell;

pub const TITLE: &str = "Schematic Reconciliation";
pub const SCREENSHOT: &str = "screenshots/Schematic_Reconciliation_Window.png";
pub const FORM_RESOURCE: &str = "frmSchematicReconciliation";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01b9f0f0");
const STATUS: &str = "Compare schematic blocks";
pub const HELP_CONTEXT: u32 = 0x412;

pub trait ReconciliationBlock {
    fn name_text(&self) -> &str;

    fn key_suffix(&self) -> &str;

    fn secondary_metadata(&self) -> &str;

    fn timestamp(&self) -> f64;

    fn reconcile_into(&self, current: &mut Self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconciliationKey<'a> {
    pub name_text: &'a str,
    pub key_suffix: &'a str,
}

/// Builds the equality key recovered at Ghidra `0x01B9F160`, symbol
/// `FUN_01b9f160`.
///
/// The Delphi implementation joins the two values with private literals. Its
/// only recovered consumer tests equality, so a typed pair preserves the
/// observable matching behavior without inventing a display format.
#[must_use]
pub fn reconciliation_key(block: &impl ReconciliationBlock) -> ReconciliationKey<'_> {
    ReconciliationKey {
        name_text: block.name_text(),
        key_suffix: block.key_suffix(),
    }
}

/// Finds the first current row with the same recovered key as a selected row.
/// This is the Rust mapping for Ghidra `0x01B9F220`, symbol `FUN_01b9f220`.
#[must_use]
pub fn find_current_row<B: ReconciliationBlock>(
    current_rows: &[B],
    selected_row: &B,
) -> Option<usize> {
    let selected_key = reconciliation_key(selected_row);
    current_rows
        .iter()
        .position(|current| reconciliation_key(current) == selected_key)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Circuit<B> {
    pub blocks: Vec<B>,
    pub modified: bool,
}

impl<B> Default for Circuit<B> {
    fn default() -> Self {
        Self {
            blocks: Vec::new(),
            modified: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectableBlock<B> {
    pub block: B,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CircuitSelection<B> {
    Cancelled,
    Accepted(Option<Circuit<B>>),
}

pub trait CircuitSelectionSource<B> {
    type Error;

    /// Opens the circuit picker and loads an accepted selection.
    ///
    /// # Errors
    ///
    /// Returns the picker or circuit-loader error without local recovery.
    fn select_and_load(&mut self) -> Result<CircuitSelection<B>, Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickEffect {
    pub accepted: bool,
    pub loaded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyEffect {
    pub reconciled_rows: usize,
    pub refresh_current_list: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitEffect {
    pub committed: bool,
    pub reconciled_rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconciliationSession<B> {
    current: Circuit<B>,
    selected: Vec<SelectableBlock<B>>,
    selected_circuit_loaded: bool,
    hidden: bool,
    modal_result: Option<u8>,
}

impl<B: ReconciliationBlock> ReconciliationSession<B> {
    #[must_use]
    pub const fn new(current: Circuit<B>) -> Self {
        Self {
            current,
            selected: Vec::new(),
            selected_circuit_loaded: false,
            hidden: false,
            modal_result: None,
        }
    }

    #[must_use]
    pub const fn current(&self) -> &Circuit<B> {
        &self.current
    }

    /// Takes the current circuit out of the session so the destroy handler can
    /// release it.
    #[must_use]
    pub fn into_current(self) -> Circuit<B> {
        self.current
    }

    #[must_use]
    pub fn selected(&self) -> &[SelectableBlock<B>] {
        &self.selected
    }

    #[must_use]
    pub const fn selected_circuit_loaded(&self) -> bool {
        self.selected_circuit_loaded
    }

    #[must_use]
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    #[must_use]
    pub const fn modal_result(&self) -> Option<u8> {
        self.modal_result
    }

    /// Loads an accepted comparison circuit and selects its newer matching
    /// rows. This is the Rust mapping for Ghidra `0x01B9F380`, symbol
    /// `FUN_01b9f380`.
    ///
    /// # Errors
    ///
    /// Errors from the shared picker or loader propagate to the caller because
    /// the recovered handler has no local catch or rollback.
    pub fn pick_circuit<S>(&mut self, source: &mut S) -> Result<PickEffect, S::Error>
    where
        S: CircuitSelectionSource<B>,
    {
        let selection = source.select_and_load()?;
        Ok(self.apply_circuit_selection(selection))
    }

    fn apply_circuit_selection(&mut self, selection: CircuitSelection<B>) -> PickEffect {
        let circuit = match selection {
            CircuitSelection::Cancelled => {
                return PickEffect {
                    accepted: false,
                    loaded: self.selected_circuit_loaded,
                };
            }
            CircuitSelection::Accepted(circuit) => circuit,
        };

        self.selected_circuit_loaded = circuit.is_some();
        if let Some(circuit) = circuit {
            self.selected = circuit
                .blocks
                .into_iter()
                .map(|block| SelectableBlock {
                    block,
                    selected: false,
                })
                .collect();
        }

        for row in &mut self.selected {
            row.selected =
                find_current_row(&self.current.blocks, &row.block).is_some_and(|current_index| {
                    let current = &self.current.blocks[current_index];
                    row.block.secondary_metadata() == current.secondary_metadata()
                        && row.block.timestamp() > current.timestamp()
                });
        }

        PickEffect {
            accepted: true,
            loaded: self.selected_circuit_loaded,
        }
    }

    /// Reconciles selected rows into the working current-circuit copy. This is
    /// the Rust mapping for Ghidra `0x01B9F630`, symbol `FUN_01b9f630`.
    pub fn copy_selected(&mut self, refresh_current_list: bool) -> CopyEffect {
        let mut reconciled_rows = 0;

        for selected in &self.selected {
            if !selected.selected {
                continue;
            }

            let Some(current_index) = find_current_row(&self.current.blocks, &selected.block)
            else {
                continue;
            };

            let current = &mut self.current.blocks[current_index];
            if selected.block.secondary_metadata() != current.secondary_metadata() {
                continue;
            }

            selected.block.reconcile_into(current);
            self.current.modified = true;
            reconciled_rows += 1;
        }

        CopyEffect {
            reconciled_rows,
            refresh_current_list,
        }
    }

    /// Commits a modified working copy to the live circuit and accepts the
    /// dialog. This is the Rust mapping for Ghidra `0x01B9F800`, symbol
    /// `FUN_01b9f800`.
    pub fn accept(&mut self, live_current: &mut Circuit<B>) -> CommitEffect {
        if !self.current.modified {
            self.modal_result = Some(1);
            return CommitEffect {
                committed: false,
                reconciled_rows: 0,
            };
        }

        self.hidden = true;

        let working_copy = std::mem::take(&mut self.current);
        self.selected = working_copy
            .blocks
            .into_iter()
            .map(|block| SelectableBlock {
                block,
                selected: true,
            })
            .collect();
        self.selected_circuit_loaded = true;
        self.current = std::mem::take(live_current);

        let effect = self.copy_selected(false);
        *live_current = std::mem::take(&mut self.current);
        self.modal_result = Some(1);

        CommitEffect {
            committed: true,
            reconciled_rows: effect.reconciled_rows,
        }
    }
}

pub trait ReconciliationLifecycleHost<B> {
    /// Builds the current-circuit model from the active document.
    fn load_current_circuit(&mut self) -> Circuit<B>;

    /// Fills the current-circuit list box from the loaded model.
    fn fill_current_list(&mut self, circuit: &Circuit<B>);

    fn set_help_context(&mut self, context: u32);

    /// Releases one circuit model the dialog owns.
    fn release_circuit(&mut self, circuit: Circuit<B>);
}

/// Implements Ghidra function `FUN_01b9f0f0` at `0x01B9F0F0`.
///
/// Starts one reconciliation session: the selected circuit begins empty because
/// only the picker loads it, the current circuit is built from the active
/// document, the current list box is filled from that model, and the form help
/// context is assigned.
///
/// The handler compares nothing, copies nothing, and writes nothing back to the
/// document; the copy and OK handlers own those steps.
pub fn create_reconciliation_session<B: ReconciliationBlock>(
    host: &mut impl ReconciliationLifecycleHost<B>,
) -> ReconciliationSession<B> {
    let current = host.load_current_circuit();
    host.fill_current_list(&current);
    host.set_help_context(HELP_CONTEXT);
    ReconciliationSession::new(current)
}

/// Implements Ghidra function `FUN_01b9f7a0` at `0x01B9F7A0`.
///
/// Releases the selected circuit first and the current circuit second, each
/// only when it exists. The recovered handler commits nothing, so closing with
/// Cancel discards every staged reconciliation, and an accepted OK has already
/// written its changes before this runs.
pub fn destroy_reconciliation_session<B: ReconciliationBlock>(
    session: ReconciliationSession<B>,
    selected_circuit: Option<Circuit<B>>,
    host: &mut impl ReconciliationLifecycleHost<B>,
) {
    if let Some(selected_circuit) = selected_circuit {
        host.release_circuit(selected_circuit);
    }
    host.release_circuit(session.into_current());
}

pub trait LocalizedHelpResolver {
    fn resolve(&self, base_path: &Path) -> PathBuf;
}

pub trait HelpDispatcher {
    fn show_context(&mut self, context: u32, help_file: &Path);
}

/// Resolves and opens the Schematic Reconciliation help topic. This is the
/// Rust mapping for Ghidra `0x01B9F920`, symbol `FUN_01b9f920`.
pub fn open_help(
    help_directory: &Path,
    resolver: &impl LocalizedHelpResolver,
    dispatcher: &mut impl HelpDispatcher,
) {
    let base_path = help_directory.join("TINA.CHM");
    let resolved_path = resolver.resolve(&base_path);
    dispatcher.show_context(HELP_CONTEXT, &resolved_path);
}

#[derive(Debug)]
pub struct Window {
    values: Vec<String>,
    pending_action: Option<Action>,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            values: vec![String::new(); 2],
            pending_action: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    PickCircuit,
    CopySelected,
    Accept,
    Cancel,
    OpenHelp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    TextChanged(usize, String),
    ActionRequested(Action),
}

impl Window {
    pub fn update(&mut self, message: Message) {
        match message {
            Message::TextChanged(index, value) => {
                if let Some(field) = self.values.get_mut(index) {
                    *field = value;
                }
            }
            Message::ActionRequested(action) => self.pending_action = Some(action),
        }
    }

    #[must_use]
    pub const fn pending_action(&self) -> Option<Action> {
        self.pending_action
    }

    pub const fn take_pending_action(&mut self) -> Option<Action> {
        self.pending_action.take()
    }

    /// Builds the controls associated with `SCREENSHOT` and `FORM_RESOURCE`.
    /// `ORIGINAL_FUNCTION` preserves the recovered function connection when available.
    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let menu = window_shell::empty_menu();
        let toolbar = container(
            row![
                button("Pick...").on_press(Message::ActionRequested(Action::PickCircuit)),
                button("Copy <--").on_press(Message::ActionRequested(Action::CopySelected)),
                button("OK").on_press(Message::ActionRequested(Action::Accept)),
                button("Cancel").on_press(Message::ActionRequested(Action::Cancel)),
                button("Help").on_press(Message::ActionRequested(Action::OpenHelp)),
            ]
            .spacing(4),
        )
        .padding([3, 6])
        .width(Length::Fill)
        .into();
        let body: Element<'_, Message> = container(scrollable(
            column![
                row![
                    text("Blocks in current circuit").width(Length::FillPortion(2)),
                    text_input("", &self.values[0])
                        .on_input(move |value| Message::TextChanged(0, value))
                        .width(Length::FillPortion(3)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    text("Blocks in selected circuit").width(Length::FillPortion(2)),
                    text_input("", &self.values[1])
                        .on_input(move |value| Message::TextChanged(1, value))
                        .width(Length::FillPortion(3)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(8),
        ))
        .padding(18)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        window_shell::frame(TITLE, menu, toolbar, body, STATUS)
    }
}

#[cfg(test)]
mod schematic_reconciliation_tests;
