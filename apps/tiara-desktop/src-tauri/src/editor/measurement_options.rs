//! T&M Options. Matching travels with the circuit. Only the hardware switch
//! belongs to the application, including when no provider is installed.
use super::{Snapshot, Workspace};
use crate::EditorPreferences;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::State;

trait Hardware: Send {
    fn setup(&mut self) -> Result<(), String>;
    fn set_enabled(&mut self, enabled: bool);
}

#[derive(Default)]
pub struct HardwareState(Mutex<Option<Box<dyn Hardware>>>);

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Values {
    generator_matching: bool,
    disable_hardware: bool,
}

#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Action {
    Read {
        owner: String,
    },
    Setup {
        owner: String,
    },
    Apply {
        owner: String,
        expected: Values,
        generator_matching: bool,
        disable_hardware: bool,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    owner: String,
    #[serde(flatten)]
    values: Values,
    matching_unavailable: Option<&'static str>,
    setup_unavailable: Option<&'static str>,
    document: Option<Snapshot>,
}

const NO_SETUP: &str = "No hardware setup provider is available.";

impl Reply {
    fn read(workspace: &Workspace, preferences: &EditorPreferences, installed: bool) -> Self {
        let editor = workspace.active();
        let disable_hardware = preferences.disable_hardware();
        Self {
            owner: editor.interactive_owner(),
            values: Values {
                generator_matching: editor.sheet.generator_matching(),
                disable_hardware,
            },
            matching_unavailable: editor.sheet.generator_matching_unavailable(),
            setup_unavailable: if !installed {
                Some(NO_SETUP)
            } else if disable_hardware {
                Some("Hardware is disabled. Enable it and press OK before opening setup.")
            } else {
                None
            },
            document: None,
        }
    }
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri injects managed state and decodes the owned request"
)]
#[tauri::command]
pub fn measurement_options(
    workspace: State<'_, Mutex<Workspace>>,
    preferences: State<'_, Mutex<EditorPreferences>>,
    hardware: State<'_, HardwareState>,
    action: Action,
) -> Result<Reply, String> {
    // Serialize transitions and setup, without holding the editor or preferences
    // locks while a provider is active.
    let mut provider = hardware.0.lock().map_err(|_| "The hardware lock failed.")?;
    let mut workspace = workspace.lock().map_err(|_| "The document lock failed.")?;
    let mut preferences = preferences
        .lock()
        .map_err(|_| "The editor preferences lock failed.")?;
    let current = Reply::read(&workspace, &preferences, provider.is_some());
    let (Action::Read { owner } | Action::Setup { owner } | Action::Apply { owner, .. }) = &action;
    if owner != &current.owner {
        return Err("The active circuit or scope changed. Reopen T&M Options.".into());
    }
    let response = match action {
        Action::Read { .. } => Ok(current),
        Action::Setup { .. } => {
            if let Some(reason) = current.setup_unavailable {
                return Err(reason.into());
            }
            drop(preferences);
            drop(workspace);
            provider.as_mut().ok_or(NO_SETUP)?.setup()?;
            Ok(current)
        }
        Action::Apply {
            expected,
            generator_matching,
            disable_hardware,
            ..
        } => {
            if expected != current.values {
                return Err("Measurement options changed. Reopen T&M Options.".into());
            }
            let matching_changed = generator_matching != expected.generator_matching;
            let hardware_changed = disable_hardware != expected.disable_hardware;
            // Preflight under the same workspace lock as the setter. The only
            // fallible I/O must succeed before history or hardware is touched.
            if matching_changed && let Some(reason) = current.matching_unavailable {
                return Err(reason.into());
            }
            if hardware_changed {
                preferences.set_disable_hardware(disable_hardware)?;
            }
            if matching_changed {
                workspace
                    .active_mut()
                    .sheet
                    .set_generator_matching(generator_matching)?;
            }
            let mut reply = Reply::read(&workspace, &preferences, provider.is_some());
            reply.document = matching_changed.then(|| workspace.snapshot());
            drop(preferences);
            drop(workspace);
            if hardware_changed && let Some(provider) = provider.as_mut() {
                provider.set_enabled(!disable_hardware);
            }
            Ok(reply)
        }
    };
    drop(provider);
    response
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
