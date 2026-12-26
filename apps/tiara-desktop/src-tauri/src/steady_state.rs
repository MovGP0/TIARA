#![expect(
    clippy::empty_enums,
    reason = "Serde generates empty field enums for fieldless command objects"
)]

//! Retained controls for main's `steady_state_analysis` windows.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
use tiara_circuit::spice_netlist::TransientInitialState;
use tiara_simulation::dc_solver::steady::Settings;

mod options;
pub use options::OptionsDraft;

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
const TIME_RANGE_ERROR: &str = "Final checking time must be greater than max searching time, and max searching time must not be negative.";

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Field {
    pub caption: &'static str,
    pub unit: &'static str,
}

const MAIN_FIELDS: [Field; 4] = [
    Field {
        caption: "Start display",
        unit: "s",
    },
    Field {
        caption: "Max searching time",
        unit: "s",
    },
    Field {
        caption: "Final checking time",
        unit: "s",
    },
    Field {
        caption: "Final accuracy",
        unit: "%",
    },
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransientControl {
    #[default]
    CalculateOperatingPoint,
    UseInitialConditions,
    ZeroInitialValues,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IntegrationMethod {
    #[default]
    Trapezoidal,
    Gear,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    #[default]
    Transient,
    FiniteDifferenceJacobian,
    BroydenUpdateJacobian,
}

impl Method {
    // FUN_01339740 stores the selected index. FUN_01333d00 skips
    // Jacobian construction for 0, recomputes it for 1, and updates it
    // for 2. All three then use the state-vector check in FUN_01333680.
    const fn unavailable(self) -> &'static str {
        match self {
            Self::Transient => unreachable!(),
            Self::FiniteDifferenceJacobian => {
                "Finite-difference Jacobian requires an unavailable steady-state solver that recomputes the Jacobian."
            }
            Self::BroydenUpdateJacobian => {
                "Broyden update Jacobian requires an unavailable steady-state solver that updates the Jacobian between iterations."
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SteadyStateDraft {
    pub values: [String; 4],
    pub transient_control: TransientControl,
    pub draw_excitation: bool,
    pub integration_method: IntegrationMethod,
    pub integration_order: u8,
    pub method: Method,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Box<OptionsDraft>>,
}

impl Default for SteadyStateDraft {
    fn default() -> Self {
        Self {
            // FormCreate loads the zero-valued SharedSettings, replacing the
            // AnalysisEdits constructor's provisional 0/0/1/1 strings.
            values: std::array::from_fn(|_| "0".into()),
            transient_control: TransientControl::default(),
            draw_excitation: false,
            integration_method: IntegrationMethod::default(),
            integration_order: 2,
            method: Method::default(),
            options: None,
        }
    }
}

impl SteadyStateDraft {
    #[must_use]
    pub fn orders(&self) -> Vec<u8> {
        (1..=if self.integration_method == IntegrationMethod::Trapezoidal {
            2
        } else {
            6
        })
            .collect()
    }

    fn validate_order(&self) -> Result<(), String> {
        if self.orders().contains(&self.integration_order) {
            Ok(())
        } else {
            Err("Unknown steady-state integration order.".into())
        }
    }

    /// Checks the reference mapping before a solver or repeat state can change.
    /// # Errors
    /// Names unavailable methods, invalid controls and nonfinite solver inputs.
    pub fn request(&self) -> Result<Settings, String> {
        self.validate_order()?;
        let mut values = [0.0; 4];
        for (index, field) in MAIN_FIELDS.iter().enumerate() {
            values[index] = parse_number(&self.values[index], field.caption)?;
            if !values[index].is_finite() {
                return Err(format!(
                    "{} must be finite before running a solver.",
                    field.caption
                ));
            }
        }
        if values[2] <= values[1] || values[1] < 0.0 {
            return Err(TIME_RANGE_ERROR.into());
        }
        if self.method != Method::Transient {
            return Err(self.method.unavailable().into());
        }
        let iteration_limit = if let Some(options) = &self.options {
            for (field, raw) in options::FIELDS.iter().zip(&options.values).take(6) {
                if parse_number(raw, field.caption)? != 0. {
                    return Err(format!(
                        "{} is unavailable for transient iteration.",
                        field.caption
                    ));
                }
            }
            options.values[6]
                .trim()
                .parse::<u32>()
                .map_err(|_| "Iteration limit must be a nonnegative integer.")?
        } else {
            0
        };
        // FUN_01333680 compares storage against the accuracy fraction.
        // Neither horizon is an integration step.
        Ok(Settings {
            display_start: values[0],
            search_until: values[1],
            check_until: values[2],
            accuracy: values[3] / 100.,
            iteration_limit,
            initial: match self.transient_control {
                TransientControl::CalculateOperatingPoint => TransientInitialState::OperatingPoint,
                TransientControl::UseInitialConditions => TransientInitialState::Saved,
                TransientControl::ZeroInitialValues => TransientInitialState::Zero,
            },
            integration: TransientIntegration {
                method: match self.integration_method {
                    IntegrationMethod::Trapezoidal => TransientIntegrationMethod::Trapezoidal,
                    IntegrationMethod::Gear => TransientIntegrationMethod::Gear,
                },
                order: self.integration_order,
            },
            max_step: None,
            draw_excitation: self.draw_excitation,
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteadyStateInfo {
    pub session: String,
    pub main: SteadyStateDraft,
    pub options: Option<OptionsDraft>,
    pub main_fields: [Field; 4],
    pub option_fields: [Field; 7],
    pub orders: Vec<u8>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SteadyStateReply {
    pub info: Option<SteadyStateInfo>,
    pub request: Option<SteadyStateDraft>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum SteadyStateAction {
    Open {},
    OpenOptions {
        session: String,
        main: SteadyStateDraft,
    },
    AcceptOptions {
        session: String,
        options: OptionsDraft,
    },
    CancelOptions {
        session: String,
    },
    Accept {
        session: String,
        main: SteadyStateDraft,
    },
    Cancel {
        session: String,
        main: SteadyStateDraft,
    },
}

#[derive(Debug, Default)]
struct ErrorGuard {
    first: Option<String>,
    last: Option<String>,
}

impl ErrorGuard {
    fn report(&mut self, error: String) {
        if self.first.is_none() {
            self.last = Some(error.clone());
            self.first = Some(error);
        }
    }

    fn close(&mut self) -> bool {
        self.first.take().is_none()
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Record {
    start: f64,
    control: TransientControl,
    excitation: bool,
    integration: IntegrationMethod,
}

#[derive(Debug, Default)]
struct Shared {
    searching: f64,
    checking: f64,
    method: Method,
    accuracy: f64,
    options: options::Values,
}

#[derive(Debug)]
pub struct SteadyStateState {
    session: Option<String>,
    main: SteadyStateDraft,
    record: Record,
    shared: Shared,
    guard: ErrorGuard,
    child: Option<options::Model>,
}

impl Default for SteadyStateState {
    fn default() -> Self {
        Self::from_backing(Record::default(), Shared::default())
    }
}

impl SteadyStateState {
    fn from_backing(mut record: Record, shared: Shared) -> Self {
        if record.start > 1e30 {
            record.start = 0.0;
        }
        Self {
            session: None,
            main: SteadyStateDraft {
                values: [
                    record.start.to_string(),
                    shared.searching.to_string(),
                    shared.checking.to_string(),
                    (shared.accuracy * 100.0).to_string(),
                ],
                transient_control: record.control,
                draw_excitation: record.excitation,
                integration_method: record.integration,
                integration_order: 2,
                method: shared.method,
                options: None,
            },
            record,
            shared,
            guard: ErrorGuard::default(),
            child: None,
        }
    }

    /// Applies one dialog action without touching any circuit or result page.
    /// # Errors
    /// Refuses stale sessions, invalid controls and actions on the wrong panel.
    pub fn handle(&mut self, action: SteadyStateAction) -> Result<SteadyStateReply, String> {
        if matches!(action, SteadyStateAction::Open {}) {
            self.session = Some(format!(
                "steady-{}",
                NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
            ));
            self.child = None;
            return Ok(self.reply(None));
        }
        let session = match &action {
            SteadyStateAction::Open {} => unreachable!(),
            SteadyStateAction::OpenOptions { session, .. }
            | SteadyStateAction::AcceptOptions { session, .. }
            | SteadyStateAction::CancelOptions { session }
            | SteadyStateAction::Accept { session, .. }
            | SteadyStateAction::Cancel { session, .. } => session,
        };
        if self.session.as_deref() != Some(session) {
            return Err("This Steady State Analysis window is no longer open.".into());
        }
        self.apply_action(action)
    }

    fn apply_action(&mut self, action: SteadyStateAction) -> Result<SteadyStateReply, String> {
        match action {
            SteadyStateAction::Open {} => unreachable!(),
            SteadyStateAction::AcceptOptions { options, .. } => {
                let child = self.child.as_mut().ok_or("Solver options are not open.")?;
                child.draft = options;
                if child.accept(&mut self.shared.options) {
                    self.child = None;
                }
            }
            SteadyStateAction::CancelOptions { .. } => {
                if self.child.take().is_none() {
                    return Err("Solver options are not open.".into());
                }
            }
            SteadyStateAction::OpenOptions { main, .. } => {
                self.set_main(main)?;
                self.child = Some(options::Model::new(self.shared.options));
            }
            SteadyStateAction::Accept { main, .. } => {
                self.set_main(main)?;
                if self.apply_main() {
                    let mut request = self.main.clone();
                    let options = self.shared.options;
                    request.options = (options.iterations != 0
                        || options.floats.iter().any(|&v| v != 0.))
                    .then(|| Box::new(options::Model::new(options).draft));
                    return Ok(self.reply(Some(request)));
                }
                let _ = self.guard.close();
            }
            SteadyStateAction::Cancel { main, .. } => {
                self.set_main(main)?;
                if self.guard.close() {
                    self.session = None;
                }
            }
        }
        Ok(self.reply(None))
    }

    fn set_main(&mut self, main: SteadyStateDraft) -> Result<(), String> {
        if self.child.is_some() {
            return Err("Close solver options first.".into());
        }
        main.validate_order()?;
        self.main = main;
        Ok(())
    }

    fn number(&mut self, row: usize) -> Option<f64> {
        match parse_number(&self.main.values[row], MAIN_FIELDS[row].caption) {
            Ok(value) => Some(value),
            Err(error) => {
                self.guard.report(error);
                None
            }
        }
    }

    fn apply_main(&mut self) -> bool {
        let mut record = self.record;
        let Some(start) = self.number(0) else {
            return false;
        };
        record.start = start;
        let Some(searching) = self.number(1) else {
            return false;
        };
        self.shared.searching = searching;
        let Some(checking) = self.number(2) else {
            return false;
        };
        self.shared.checking = checking;
        record.control = self.main.transient_control;
        record.excitation = self.main.draw_excitation;
        record.integration = self.main.integration_method;
        if checking <= searching || searching < 0.0 {
            self.guard.report(TIME_RANGE_ERROR.into());
        }
        self.shared.method = self.main.method;
        let Some(accuracy) = self.number(3) else {
            return false;
        };
        self.shared.accuracy = accuracy / 100.0;
        if self.guard.first.is_some() {
            return false;
        }
        self.record = record;
        self.guard.last = None;
        true
    }

    fn reply(&self, request: Option<SteadyStateDraft>) -> SteadyStateReply {
        SteadyStateReply {
            info: self.session.as_ref().map(|session| SteadyStateInfo {
                session: session.clone(),
                main: self.main.clone(),
                options: self.child.as_ref().map(|child| child.draft.clone()),
                main_fields: MAIN_FIELDS,
                option_fields: options::FIELDS,
                orders: self.main.orders(),
                error: self
                    .child
                    .as_ref()
                    .map_or_else(|| self.guard.last.clone(), |child| child.guard.last.clone()),
            }),
            request,
        }
    }
}

fn parse_number(value: &str, field: &str) -> Result<f64, String> {
    // FUN_00b90090 calls the engineering-prefix parser (FUN_00b8f030)
    // before applying the numeric edit's inclusive magnitude limit.
    let parsed = tiara_formats::numeric_format::parse_engineering_number(value)
        .map_err(|_| format!("{field} must be a number."))?;
    if parsed.abs() > 1e50 {
        return Err(format!("{field} must be between -1e50 and 1e50."));
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests;
