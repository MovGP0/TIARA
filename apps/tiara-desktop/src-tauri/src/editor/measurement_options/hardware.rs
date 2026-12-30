//! Discovery, reservation and command ownership for the T&M hardware dialog.
//! USB presence is enough to inspect a driver, never to infer a measurement
//! capability. An instrument provider must explicitly advertise each service.
use super::{EditorPreferences, HardwareState, NO_SETUP, Workspace};
use serde::{Deserialize, Serialize};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};
use tauri::State;

pub mod fault_mapping;
use fault_mapping::FaultSwitches;
mod testcard;
use testcard::{Board, CardInfo, Slot};

#[cfg(windows)]
mod windows;

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;

const NO_DEVICE: &str = "No TINALab II or LabXplorer USB device was found.";
const LOST: &str = "The reserved device is no longer available. Its reservation was released.";
const STALE: &str = "The hardware reservation changed. Refresh the device list.";
const COMMANDS: [&str; 9] = [
    "mnFGReal",
    "mnDMMReal",
    "mnXYRecReal",
    "mnSCPReal",
    "mnSAReal",
    "mnSPAReal",
    "Real1",
    "mnLAReal",
    "mnDSGReal",
];

#[derive(Clone, Debug, Serialize)]
pub(super) struct Device {
    id: String,
    name: String,
    unavailable: Option<String>,
}

pub(super) trait Hardware: Send {
    fn discover(&mut self) -> Result<Vec<Device>, String>;
    fn connect(&mut self, device: &Device) -> Result<Box<dyn Connection>, String>;
    fn set_enabled(&mut self, enabled: bool);
}

// Dropping a connection relinquishes all resources belonging to its owner.
pub(super) trait Connection: Send + std::fmt::Debug {
    fn information(&mut self, device: &Device) -> Result<String, String>;
    fn fault_switches(&self) -> Option<&dyn FaultSwitches> {
        None
    }
    fn testcard_slot(&self) -> Option<&dyn Slot> {
        None
    }
    fn unavailable(&self, _command: &str) -> Option<&'static str> {
        Some("No compatible measurement service is installed.")
    }
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "Only Windows provides a USB discovery backend"
)]
pub(super) fn platform() -> Option<Box<dyn Hardware>> {
    #[cfg(windows)]
    {
        Some(Box::new(Usb))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
struct Usb;

#[cfg(windows)]
impl Hardware for Usb {
    fn discover(&mut self) -> Result<Vec<Device>, String> {
        windows::discover()
    }

    fn connect(&mut self, _: &Device) -> Result<Box<dyn Connection>, String> {
        // This is a TIARA reservation. There is no verified protocol for
        // opening an instrument stream on the vendor driver yet.
        Ok(Box::new(UsbReservation))
    }

    fn set_enabled(&mut self, _: bool) {
        // Enumeration is on demand. Disabling drops the workspace reservation.
    }
}

#[cfg(windows)]
#[derive(Debug)]
struct UsbReservation;

#[cfg(windows)]
impl Connection for UsbReservation {
    fn information(&mut self, device: &Device) -> Result<String, String> {
        Ok(format!(
            "{} · {} · Windows reports the USB driver is running.",
            device.name, device.id
        ))
    }
}

#[derive(Debug)]
pub(in crate::editor) struct Session {
    owner: String,
    handle: Handle,
    // Drop the board before its parent connection, including on unplug.
    card: Option<Board>,
    connection: Box<dyn Connection>,
}

#[derive(Clone, Debug, Serialize)]
struct Handle {
    id: String,
    token: String,
}

#[derive(Serialize)]
struct Service {
    command: &'static str,
    unavailable: Option<&'static str>,
}

#[derive(Serialize)]
pub struct Info {
    owner: String,
    devices: Vec<Device>,
    session: Option<Handle>,
    testcard: Option<CardInfo>,
    notice: Option<String>,
    services: [Service; COMMANDS.len()],
}

impl Info {
    fn new(
        owner: &str,
        devices: Vec<Device>,
        session: Option<&Session>,
        notice: Option<String>,
    ) -> Self {
        let services = COMMANDS.map(|command| Service {
            command,
            unavailable: session.map_or(Some("No device is reserved."), |s| {
                s.connection.unavailable(command)
            }),
        });
        Self {
            owner: owner.to_owned(),
            notice: notice.or_else(|| devices.is_empty().then(|| NO_DEVICE.to_owned())),
            devices,
            session: session.map(|s| s.handle.clone()),
            testcard: session.and_then(Session::card_info),
            services,
        }
    }
}

#[derive(Deserialize)]
pub struct Action {
    owner: String,
    #[serde(flatten)]
    operation: Operation,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Operation {
    Refresh,
    Connect {
        id: String,
    },
    Disconnect {
        token: String,
    },
    Information {
        token: String,
    },
    OpenTestcard {
        token: String,
    },
    CloseTestcard {
        token: String,
        #[serde(rename = "cardToken")]
        card_token: String,
    },
}

impl Workspace {
    pub(in crate::editor) fn reconcile_measurement(&mut self) {
        if self
            .measurement
            .as_ref()
            .is_some_and(|session| session.owner != self.active().interactive_owner())
        {
            self.measurement = None;
        }
    }

    fn validate_request(&mut self, owner: &str, operation: &Operation) -> Result<(), String> {
        self.reconcile_measurement();
        if self.active().interactive_owner() != owner {
            return Err("The active circuit or scope changed. Reopen T&M Options.".into());
        }
        match operation {
            Operation::Disconnect { token }
            | Operation::Information { token }
            | Operation::OpenTestcard { token }
            | Operation::CloseTestcard { token, .. }
                if self
                    .measurement
                    .as_ref()
                    .is_none_or(|s| s.handle.token != *token) =>
            {
                Err(STALE.into())
            }
            Operation::OpenTestcard { .. } => self.measurement.as_ref().ok_or(STALE)?.check_open(),
            Operation::CloseTestcard { card_token, .. } => self
                .measurement
                .as_ref()
                .ok_or(STALE)?
                .check_close(card_token),
            Operation::Connect { .. } if self.measurement.is_some() => {
                Err("Release the reserved device before selecting another one.".into())
            }
            _ => Ok(()),
        }
    }
}

fn scan(provider: &mut dyn Hardware) -> Result<Vec<Device>, String> {
    let mut devices = provider.discover()?;
    devices.sort_by(|a, b| a.id.cmp(&b.id));
    if devices.iter().any(|d| d.id.trim().is_empty())
        || devices.windows(2).any(|pair| pair[0].id == pair[1].id)
    {
        return Err("Hardware discovery returned ambiguous device IDs.".into());
    }
    Ok(devices)
}

pub(super) fn request(
    workspace: &Mutex<Workspace>,
    provider: &mut dyn Hardware,
    owner: &str,
    operation: Operation,
) -> Result<Info, String> {
    let lock = || workspace.lock().map_err(|_| "The document lock failed.");
    lock()?.validate_request(owner, &operation)?;
    // The device lock serializes setup, disable and discovery. Release the
    // workspace while Windows enumerates USB devices, then check ownership again.
    let found = scan(provider);
    let mut documents = lock()?;
    documents.validate_request(owner, &operation)?;
    let session = &mut documents.measurement;
    let devices = match found {
        Ok(devices) => devices,
        Err(why) => {
            *session = None;
            return Ok(Info::new(
                owner,
                vec![],
                None,
                Some(format!("Hardware discovery failed. {why}")),
            ));
        }
    };
    let current = session.as_ref().and_then(|s| {
        devices
            .iter()
            .find(|d| d.id == s.handle.id && d.unavailable.is_none())
    });
    let notice = if session.is_some() && current.is_none() {
        *session = None;
        Some(LOST.to_owned())
    } else {
        match operation {
            Operation::Refresh => None,
            Operation::Disconnect { .. } => {
                *session = None;
                Some("Reservation released.".to_owned())
            }
            Operation::Connect { id } => {
                static NEXT: AtomicU64 = AtomicU64::new(1);
                let device = devices
                    .iter()
                    .find(|d| d.id == id)
                    .ok_or("Device not found. Refresh the device list.")?;
                if let Some(reason) = &device.unavailable {
                    return Err(reason.clone());
                }
                let connection = provider.connect(device)?;
                let token = NEXT.fetch_add(1, Ordering::Relaxed).to_string();
                *session = Some(Session {
                    owner: owner.to_owned(),
                    handle: Handle { id, token },
                    card: None,
                    connection,
                });
                None
            }
            Operation::Information { .. } => {
                let active = session.as_mut().ok_or(STALE)?;
                match active.connection.information(current.ok_or(STALE)?) {
                    Ok(detail) => Some(detail),
                    Err(why) => {
                        *session = None;
                        Some(format!(
                            "Hardware information failed. Reservation released. {why}"
                        ))
                    }
                }
            }
            Operation::OpenTestcard { .. } => {
                session.as_mut().ok_or(STALE)?.open_testcard()?;
                None
            }
            Operation::CloseTestcard { .. } => {
                session.as_mut().ok_or(STALE)?.close_testcard()?;
                None
            }
        }
    };
    let reply = Info::new(owner, devices, session.as_ref(), notice);
    drop(documents);
    Ok(reply)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri injects managed state and decodes the request"
)]
#[tauri::command(async)]
pub fn measurement_hardware(
    workspace: State<'_, Mutex<Workspace>>,
    preferences: State<'_, Mutex<EditorPreferences>>,
    hardware: State<'_, HardwareState>,
    action: Action,
) -> Result<Info, String> {
    let mut provider = hardware.0.lock().map_err(|_| "The hardware lock failed.")?;
    if preferences
        .lock()
        .map_err(|_| "The editor preferences lock failed.")?
        .disable_hardware()
    {
        return Err("Hardware is disabled. Enable it and press OK before opening setup.".into());
    }
    let result = request(
        &workspace,
        provider.as_deref_mut().ok_or(NO_SETUP)?,
        &action.owner,
        action.operation,
    );
    drop(provider);
    result
}
