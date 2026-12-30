//! Analysis Options: shared transactions, retained preferences and explicit effects.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_core::advanced_analysis_options::{
    AdvancedOptions, AtmelStudioPathAdapter, Message as AdvancedMessage, Window as AdvancedWindow,
};
use tiara_core::analysis_options::{AnalysisOptions, ErcMatrix, ErcOptions, PerformanceOptions};
use tiara_core::analysis_options_dialog::{
    AcceptOutcome, CommitEvent, DelayMode, ERC_COLUMN_HEADERS, ERC_ROW_HEADERS, IntegrationMethod,
    Message, NonlinearSolver, OptionsPage, Window,
};
use tiara_core::user_settings::UserSettings;

#[cfg(any(feature = "desktop", test))]
mod atmel_folder;
#[cfg(any(feature = "desktop", test))]
pub use atmel_folder::Folder;
mod libraries;
mod tools;
pub use libraries::{LibraryAction, LibraryInfo};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
const SETTINGS_KEY: &str = "Analysis.Options.v2";
const LEGACY_SETTINGS_KEY: &str = "Analysis.Options.v1";
pub const DEFAULT_NUMERIC_PRECISION: u8 = 5;
const RUNTIME_NOTICE: &str = "ERC settings apply to circuit checks. Transient analyses inherit the integration method and order unless overridden. Thread settings apply to independent points in supported built-in sweeps. Matrix compilation applies to supported built-in TIARA Spice matrix solves. Delay mode, glitch control and other solver, diagram and advanced runtime options are stored only.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    options: AnalysisOptions,
    advanced: AdvancedOptions,
}

impl Default for Stored {
    fn default() -> Self {
        Self {
            options: AnalysisOptions {
                numeric_precision: DEFAULT_NUMERIC_PRECISION,
                erc: tiara_core::electrical_rules::ElectricalRulesSettings::built_in_defaults()
                    .rules,
                ..AnalysisOptions::default()
            },
            advanced: AdvancedOptions::default(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Choice<T> {
    value: T,
    label: String,
}

fn choices<T: Copy + ToString>(values: &[T]) -> Vec<Choice<T>> {
    values
        .iter()
        .map(|value| Choice {
            value: *value,
            label: value.to_string(),
        })
        .collect()
}

pub fn available_threads() -> u16 {
    let available = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    u16::try_from(available)
        .unwrap_or(u16::MAX)
        .min(PerformanceOptions::DYNAMIC_THREADS - 1)
}

fn thread_choices(selected: u16, available: u16) -> Vec<Choice<u16>> {
    let mut values = vec![
        Choice {
            value: PerformanceOptions::MAX_THREADS,
            label: format!("Max ({available})"),
        },
        Choice {
            value: PerformanceOptions::DYNAMIC_THREADS,
            label: "Dynamic".into(),
        },
    ];
    values.extend((1..=available).map(|value| Choice {
        value,
        label: value.to_string(),
    }));
    // Keep an existing preference visible when moving to a smaller computer.
    if selected > available && selected != PerformanceOptions::DYNAMIC_THREADS {
        values.push(Choice {
            value: selected,
            label: format!("{selected} (limited to {available})"),
        });
    }
    values
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Transport flags expose independent recovered control states"
)]
pub struct AnalysisOptionsInfo {
    pub session: String,
    pub options: AnalysisOptions,
    pub page: OptionsPage,
    pub pages: Vec<Choice<OptionsPage>>,
    pub integration_method: IntegrationMethod,
    pub integration_methods: Vec<Choice<IntegrationMethod>>,
    pub integration_orders: Vec<u8>,
    pub integration_order: Option<u8>,
    pub delay_modes: Vec<Choice<DelayMode>>,
    pub delay_mode: Option<DelayMode>,
    pub nonlinear_solvers: Vec<Choice<NonlinearSolver>>,
    pub nonlinear_solver: Option<NonlinearSolver>,
    pub glitch_control_text: String,
    pub glitch_editor_enabled: bool,
    pub glitch_toggle_enabled: bool,
    pub nonlinear_pwl_enabled: bool,
    pub acceleration_controls_enabled: bool,
    pub thread_choices: Vec<Choice<u16>>,
    pub erc_grid: [[char; 9]; 9],
    pub erc_columns: [&'static str; 9],
    pub erc_rows: [&'static str; 9],
    pub help_available: bool,
    pub error: Option<String>,
    pub advanced: Option<AdvancedOptionsInfo>,
    pub runtime_notice: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedOptionsInfo {
    pub session: String,
    pub options: AdvancedOptions,
    pub subdivision: String,
    pub subdivision_enabled: bool,
    pub error: Option<String>,
    pub tools: [String; 2],
    pub manager: Option<LibraryInfo>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum AnalysisOptionsAction {
    Open,
    Change {
        session: String,
        message: Message,
    },
    Accept {
        session: String,
        glitch: String,
        precision: Option<u8>,
    },
    Cancel {
        session: String,
    },
    AdvancedOpen {
        session: String,
    },
    AdvancedChange {
        session: String,
        message: AdvancedMessage,
    },
    AdvancedAccept {
        session: String,
        libraries: String,
        subdivision: String,
    },
    AdvancedCancel {
        session: String,
    },
    ManageLibraries {
        session: String,
        libraries: String,
    },
    Library {
        session: String,
        action: LibraryAction,
    },
}

#[derive(Debug, Serialize)]
pub struct AnalysisOptionsReply {
    pub info: Option<AnalysisOptionsInfo>,
    pub committed: bool,
    pub document: Option<crate::Snapshot>,
}

#[derive(Debug)]
struct AdvancedSession {
    id: String,
    dialog: AdvancedWindow,
    error: Option<String>,
    atmel_folder: Option<String>,
    manager: Option<libraries::Manager>,
}

#[derive(Debug)]
struct Session {
    id: String,
    dialog: Window,
    error: Option<String>,
    advanced: Option<AdvancedSession>,
}

#[derive(Debug)]
pub struct AnalysisOptionsState {
    preferences: UserSettings,
    stored: Stored,
    live_numeric_precision: u8,
    session: Option<Session>,
    effects: Vec<CommitEvent>,
}

impl Default for AnalysisOptionsState {
    fn default() -> Self {
        Self::new(UserSettings::in_memory())
    }
}

impl AnalysisOptionsState {
    #[must_use]
    pub fn new(preferences: UserSettings) -> Self {
        let mut stored: Stored = preferences
            .get(SETTINGS_KEY)
            .and_then(|value| serde_json::from_str(value).ok())
            .or_else(|| {
                let mut legacy: Stored =
                    serde_json::from_str(preferences.get(LEGACY_SETTINGS_KEY)?).ok()?;
                // Earlier Tauri builds serialized the unused field as zero.
                if legacy.options.numeric_precision == 0 {
                    legacy.options.numeric_precision = DEFAULT_NUMERIC_PRECISION;
                }
                Some(legacy)
            })
            .unwrap_or_default();
        // Only one triangle owns the symmetric rules, including after a load.
        let mut matrix = ErcMatrix::default();
        matrix.apply_display_grid(&stored.options.erc.matrix.display_grid());
        stored.options.erc.matrix = matrix;
        Self {
            live_numeric_precision: stored.options.numeric_precision,
            preferences,
            stored,
            session: None,
            effects: Vec::new(),
        }
    }

    #[cfg(feature = "desktop")]
    pub(crate) const fn synthesis_enabled(&self) -> bool {
        self.stored.options.digital.generate_synthesizable_code
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) const fn old_digital_engine(&self) -> bool {
        self.stored.options.digital.old_digital_engine
    }

    #[must_use]
    pub const fn erc_options(&self) -> &ErcOptions {
        &self.stored.options.erc
    }

    /// Only accepted preferences affect new analyses, never the active dialog draft.
    ///
    /// # Errors
    /// Reports invalid saved integration method and order combinations.
    pub fn transient_integration(
        &self,
    ) -> Result<tiara_circuit::schematic_file::TransientIntegration, String> {
        use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
        let saved = &self.stored.options.transient;
        let integration = TransientIntegration {
            method: match saved.integration_method {
                1 => TransientIntegrationMethod::Trapezoidal,
                2 => TransientIntegrationMethod::Gear,
                code => {
                    return Err(format!(
                        "Unsupported Analysis Options integration method {code}."
                    ));
                }
            },
            order: saved.integration_order,
        };
        integration.validate()?;
        Ok(integration)
    }

    #[must_use]
    pub const fn numeric_precision(&self) -> u8 {
        self.live_numeric_precision
    }

    /// Only accepted performance settings affect new analyses.
    #[must_use]
    pub fn parallelism(&self) -> u16 {
        self.stored
            .options
            .performance
            .parallelism(available_threads())
    }

    /// Disabling acceleration suspends compilation without clearing the saved choice.
    #[must_use]
    pub const fn matrix_compilation(&self) -> bool {
        let performance = &self.stored.options.performance;
        performance.acceleration && performance.matrix_compilation
    }

    /// # Errors
    /// Rejects stale tokens, parent edits during a child modal, and unsupported actions.
    pub fn handle(
        &mut self,
        action: AnalysisOptionsAction,
        help_available: bool,
    ) -> Result<AnalysisOptionsReply, String> {
        match action {
            AnalysisOptionsAction::Open => {
                let options = AnalysisOptions {
                    numeric_precision: self.live_numeric_precision,
                    ..self.stored.options.clone()
                };
                self.session = Some(Session {
                    id: token("analysis-options"),
                    dialog: Window::new(options, self.stored.advanced.clone()),
                    error: None,
                    advanced: None,
                });
            }
            AnalysisOptionsAction::Change { session, message } => {
                if matches!(
                    message,
                    Message::Accept | Message::Cancel | Message::RequestAdvancedOptions
                ) {
                    return Err("Use the matching dialog command.".into());
                }
                let current = self.parent_mut(&session)?;
                if !current.dialog.acceleration_controls_enabled()
                    && matches!(
                        message,
                        Message::MaximumThreadsChanged(_) | Message::MatrixCompilationToggled(_)
                    )
                {
                    return Err("Enable acceleration before changing performance settings.".into());
                }
                if let Message::MaximumThreadsChanged(value) = message {
                    let available = available_threads();
                    if value > available && value != PerformanceOptions::DYNAMIC_THREADS {
                        return Err(format!(
                            "Choose Max, Dynamic or a thread count from 1 to {available}."
                        ));
                    }
                }
                current.dialog.update(grid_message(message)?);
                current.error = None;
            }
            AnalysisOptionsAction::Accept {
                session,
                glitch,
                precision,
            } => {
                return self.accept(&session, glitch, precision, help_available);
            }
            AnalysisOptionsAction::Cancel { session } => {
                self.parent_mut(&session)?.dialog.cancel();
                self.session = None;
            }
            AnalysisOptionsAction::AdvancedOpen { session } => self.open_advanced(&session)?,
            AnalysisOptionsAction::ManageLibraries { session, libraries } => {
                let child = self.child_mut(&session)?;
                child.dialog.open_library_manager();
                child.manager = Some(libraries::Manager::new(&libraries)?);
            }
            AnalysisOptionsAction::Library { session, action } => {
                self.library_action(&session, action)?;
            }
            AnalysisOptionsAction::AdvancedChange { session, message } => {
                if matches!(
                    message,
                    AdvancedMessage::Accept
                        | AdvancedMessage::Cancel
                        | AdvancedMessage::ManageLibraries
                ) {
                    return Err("Use the matching Advanced Options command.".into());
                }
                let current = self.child_mut(&session)?;
                current.dialog.update(message);
                current.error = None;
            }
            AnalysisOptionsAction::AdvancedAccept {
                session,
                libraries,
                subdivision,
            } => {
                self.accept_advanced(&session, libraries, subdivision)?;
            }
            AnalysisOptionsAction::AdvancedCancel { session } => {
                self.child_mut(&session)?.dialog.cancel();
                self.finish_advanced();
            }
        }
        Ok(self.reply(help_available, false))
    }

    /// # Errors
    /// Help is available only for the current parent or child dialog token.
    pub fn help_context(&self, token: &str) -> Result<u32, String> {
        let current = self.session.as_ref().ok_or("Analysis Options is closed.")?;
        if current.id == token {
            let page = current.dialog.active_page_help_context();
            return Ok(if page == 0 {
                current.dialog.form_help_context()
            } else {
                page
            });
        }
        current
            .advanced
            .as_ref()
            .filter(|child| child.id == token)
            .map(|child| child.dialog.help_context())
            .ok_or_else(|| "This options dialog is no longer current.".into())
    }

    fn parent_mut(&mut self, id: &str) -> Result<&mut Session, String> {
        let session = self
            .session
            .as_mut()
            .filter(|session| session.id == id)
            .ok_or("This Analysis Options dialog is no longer current.")?;
        if session.advanced.is_some() {
            return Err("Close Advanced Options first.".into());
        }
        Ok(session)
    }

    fn child_mut(&mut self, id: &str) -> Result<&mut AdvancedSession, String> {
        let child = self.child_session_mut(id)?;
        if child.atmel_folder.is_some() {
            return Err("Close the folder picker first.".into());
        }
        if child.manager.is_some() {
            return Err("Close the HDL Library Manager first.".into());
        }
        Ok(child)
    }

    fn child_session_mut(&mut self, id: &str) -> Result<&mut AdvancedSession, String> {
        self.session
            .as_mut()
            .and_then(|session| session.advanced.as_mut())
            .filter(|child| child.id == id)
            .ok_or_else(|| "This Advanced Options dialog is no longer current.".into())
    }

    fn open_advanced(&mut self, id: &str) -> Result<(), String> {
        let session = self.parent_mut(id)?;
        session.dialog.update(Message::RequestAdvancedOptions);
        let mut dialog = session.dialog.advanced_options_window();
        dialog.form_create();
        tools::detect(&mut dialog);
        session.advanced = Some(AdvancedSession {
            id: token("advanced-options"),
            dialog,
            error: None,
            atmel_folder: None,
            manager: None,
        });
        Ok(())
    }

    fn accept_advanced(
        &mut self,
        id: &str,
        libraries: String,
        subdivision: String,
    ) -> Result<(), String> {
        let child = self.child_mut(id)?;
        child
            .dialog
            .update(AdvancedMessage::LibrarySearchChanged(libraries));
        child
            .dialog
            .update(AdvancedMessage::SubdivisionChanged(subdivision));
        child.dialog.capture_controls();
        if child.dialog.modal_result() == Some(1) {
            self.finish_advanced();
        } else {
            child.error = child.dialog.first_error().map(ToString::to_string);
            let _ = child.dialog.query_close();
        }
        Ok(())
    }

    fn finish_advanced(&mut self) {
        if let Some(session) = &mut self.session
            && let Some(child) = session.advanced.take()
        {
            session.dialog.apply_advanced_options_dialog(&child.dialog);
        }
    }

    fn accept(
        &mut self,
        id: &str,
        glitch: String,
        precision: Option<u8>,
        help_available: bool,
    ) -> Result<AnalysisOptionsReply, String> {
        let session = self.parent_mut(id)?;
        if let Some(precision) = precision {
            session
                .dialog
                .update(Message::NumericPrecisionChanged(precision));
        }
        let precision = session.dialog.working().numeric_precision;
        session.dialog.update(Message::GlitchControlChanged(glitch));
        let mut effects = Vec::new();
        if session.dialog.accept(&mut effects) == AcceptOutcome::ValidationVeto {
            session.error = session.dialog.validation_error().map(ToString::to_string);
            let _ = session.dialog.query_close();
            // FUN_014F28F0 updates the shared precision before validating glitch control.
            self.live_numeric_precision = precision;
            return Ok(self.reply(help_available, false));
        }
        let accepted = session
            .dialog
            .accepted_settings()
            .ok_or("Options were not accepted.")?;
        let stored = Stored {
            options: accepted.options.clone(),
            advanced: accepted.advanced_options.clone(),
        };
        let text = serde_json::to_string(&stored).map_err(|error| error.to_string())?;
        self.preferences.set(SETTINGS_KEY, &text);
        self.live_numeric_precision = precision;
        self.stored = stored;
        self.effects = effects;
        self.session = None;
        Ok(self.reply(help_available, true))
    }

    fn reply(&self, help_available: bool, committed: bool) -> AnalysisOptionsReply {
        AnalysisOptionsReply {
            info: self
                .session
                .as_ref()
                .map(|session| session.info(help_available)),
            committed,
            document: None,
        }
    }
}

fn token(prefix: &str) -> String {
    format!("{prefix}-{}", NEXT_SESSION.fetch_add(1, Ordering::Relaxed))
}

fn grid_message(message: Message) -> Result<Message, String> {
    let (row, column) = match &message {
        Message::ErcCellDoubleClicked { row, column }
        | Message::ErcKeyPressed { row, column, .. }
        | Message::ErcCellChanged { row, column, .. } => (*row, *column),
        _ => return Ok(message),
    };
    if row >= 9 || column >= 9 {
        return Err("Unknown ERC matrix cell.".into());
    }
    // The web table uses data indexes. The recovered VCL events include headers.
    Ok(match message {
        Message::ErcCellDoubleClicked { .. } => Message::ErcCellDoubleClicked {
            row: row + 1,
            column: column + 1,
        },
        Message::ErcKeyPressed { key, .. } => Message::ErcKeyPressed {
            row: row + 1,
            column: column + 1,
            key,
        },
        other => other,
    })
}

impl Session {
    fn info(&self, help_available: bool) -> AnalysisOptionsInfo {
        AnalysisOptionsInfo {
            session: self.id.clone(),
            options: self.dialog.working().clone(),
            page: self.dialog.active_page(),
            pages: choices(&OptionsPage::ALL),
            integration_method: self.dialog.integration_method(),
            integration_methods: choices(&IntegrationMethod::ALL),
            integration_orders: self.dialog.integration_orders().to_vec(),
            integration_order: self.dialog.selected_integration_order(),
            delay_modes: choices(&DelayMode::ALL),
            delay_mode: DelayMode::from_recovered_index(self.dialog.working().digital.delay_mode),
            nonlinear_solvers: choices(&NonlinearSolver::ALL),
            nonlinear_solver: NonlinearSolver::from_recovered_index(
                self.dialog.working().performance.nonlinear_solver,
            ),
            glitch_control_text: self.dialog.glitch_control_text().to_owned(),
            glitch_editor_enabled: self.dialog.glitch_editor_enabled(),
            glitch_toggle_enabled: self.dialog.glitch_toggle_enabled(),
            nonlinear_pwl_enabled: self.dialog.nonlinear_pwl_controls_enabled(),
            acceleration_controls_enabled: self.dialog.acceleration_controls_enabled(),
            thread_choices: thread_choices(
                self.dialog.working().performance.maximum_threads,
                available_threads(),
            ),
            erc_grid: *self.dialog.erc_grid(),
            erc_columns: ERC_COLUMN_HEADERS,
            erc_rows: ERC_ROW_HEADERS,
            help_available,
            error: self.error.clone(),
            advanced: self.advanced.as_ref().map(|child| AdvancedOptionsInfo {
                session: child.id.clone(),
                options: child.dialog.working().clone(),
                subdivision: child.dialog.rollback_subdivision_text().to_owned(),
                subdivision_enabled: child.dialog.subdivision_enabled(),
                error: child.error.clone(),
                tools: tools::status(child.dialog.working()),
                manager: child.manager.as_ref().map(libraries::Manager::info),
            }),
            runtime_notice: RUNTIME_NOTICE,
        }
    }
}

#[cfg(test)]
mod tests;
