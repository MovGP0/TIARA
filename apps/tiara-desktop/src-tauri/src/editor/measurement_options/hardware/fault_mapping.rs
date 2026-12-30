//! An exam version owns eight active-low switches. A saved pattern is inert.
//! Only a confirmed request naming the same reservation may drive a provider.
use super::{EditorPreferences, HardwareState, NO_SETUP, Operation, STALE, Workspace, request};
use crate::editor::Snapshot;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::State;

const DISABLED: &str = "Hardware is disabled in T&M Options.";
const NO_RESERVATION: &str = "Reserve a device in T&M Options to send switch settings.";

pub(in crate::editor::measurement_options) trait FaultSwitches {
    /// Set all eight switches together. Bit 0 is switch 1 and a set bit means Off.
    /// The provider must reject a missing or replaced board before writing.
    fn set_switches(&self, off_mask: u8) -> Result<(), String>;
}

struct Target<'a> {
    device: String,
    reservation: &'a str,
    switches: &'a dyn FaultSwitches,
}

fn target<'a>(workspace: &'a Workspace, owner: &str) -> Result<Target<'a>, &'static str> {
    let session = workspace
        .measurement
        .as_ref()
        .filter(|s| s.owner == owner)
        .ok_or(NO_RESERVATION)?;
    // An open testcard replaces the front panel. Never send its pattern
    // through the parent device if the board lacks a switch service.
    if let Some(board) = &session.card {
        return Ok(Target {
            device: format!("{} · {}", board.card.name().trim(), session.handle.id),
            reservation: &board.token,
            switches: board
                .card
                .fault_switches()
                .ok_or("The open testcard has no fault switches.")?,
        });
    }
    Ok(Target {
        device: session.handle.id.clone(),
        reservation: &session.handle.token,
        switches: session
            .connection
            .fault_switches()
            .ok_or("The reserved device has no fault switch service.")?,
    })
}

fn checked_target<'a>(
    workspace: &'a Workspace,
    owner: &str,
    reservation: &str,
) -> Result<Target<'a>, String> {
    let current = target(workspace, owner)?;
    if current.reservation != reservation {
        return Err("The device or testcard changed. Reopen the switch settings.".into());
    }
    Ok(current)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    owner: String,
    token: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Apply {
    owner: String,
    token: String,
    mask: u8,
    reservation: Option<String>,
}

#[derive(Serialize)]
pub struct Mapping {
    mask: u8,
    device: Option<String>,
    reservation: Option<String>,
    unavailable: Option<&'static str>,
}

fn disabled(preferences: &Mutex<EditorPreferences>) -> Result<bool, String> {
    Ok(preferences
        .lock()
        .map_err(|_| "The editor preferences lock failed.")?
        .disable_hardware())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri injects managed state and decodes the request"
)]
#[tauri::command(async)]
pub fn read_fault_mapping(
    workspace: State<'_, Mutex<Workspace>>,
    preferences: State<'_, Mutex<EditorPreferences>>,
    hardware: State<'_, HardwareState>,
    action: Read,
) -> Result<Mapping, String> {
    let provider = hardware.0.lock().map_err(|_| "The hardware lock failed.")?;
    let documents = workspace.lock().map_err(|_| "The document lock failed.")?;
    let mask = documents
        .active()
        .exam_switch_mask(&action.owner, &action.token)?;
    let available = if disabled(&preferences)? {
        Err(DISABLED)
    } else if provider.is_none() {
        Err(NO_SETUP)
    } else {
        target(&documents, &action.owner)
    };
    let mapping = match available {
        Ok(current) => Mapping {
            mask,
            device: Some(current.device),
            reservation: Some(current.reservation.to_owned()),
            unavailable: None,
        },
        Err(reason) => Mapping {
            mask,
            device: None,
            reservation: None,
            unavailable: Some(reason),
        },
    };
    drop(documents);
    drop(provider);
    Ok(mapping)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri injects managed state and decodes the request"
)]
#[tauri::command(async)]
pub fn map_exam_fault(
    workspace: State<'_, Mutex<Workspace>>,
    preferences: State<'_, Mutex<EditorPreferences>>,
    hardware: State<'_, HardwareState>,
    action: Apply,
) -> Result<Snapshot, String> {
    let Apply {
        owner,
        token,
        mask,
        reservation,
    } = action;
    let lock = || workspace.lock().map_err(|_| "The document lock failed.");
    let Some(reservation) = reservation else {
        return lock()?.map_exam_switches(&owner, &token, mask, |_| Ok(()));
    };
    let mut provider = hardware.0.lock().map_err(|_| "The hardware lock failed.")?;
    if disabled(&preferences)? {
        return Err(DISABLED.into());
    }
    let documents = lock()?;
    documents.active().exam_switch_mask(&owner, &token)?;
    checked_target(&documents, &owner, &reservation)?;
    drop(documents);
    // Refresh releases the document lock during USB discovery. Revalidate
    // both the exam revision and target under the final commit lock.
    let refreshed = request(
        &workspace,
        provider.as_deref_mut().ok_or(NO_SETUP)?,
        &owner,
        Operation::Refresh,
    )?;
    if refreshed.session.is_none() {
        return Err(refreshed.notice.unwrap_or_else(|| STALE.into()));
    }
    let result = lock()?.map_exam_switches(&owner, &token, mask, |documents| {
        checked_target(documents, &owner, &reservation)?
            .switches
            .set_switches(mask)
    });
    drop(provider);
    result
}
