use super::super::tests::with_commands;
use super::*;
use serde_json::{Value, json};
use std::sync::{Arc, mpsc};

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Inventory = Arc<Mutex<Result<Vec<Device>, String>>>;

mod fault_mapping_ipc;
mod testcard_ipc;

fn device(id: &str) -> Device {
    Device {
        id: id.into(),
        name: "USB instrument".into(),
        unavailable: None,
    }
}

struct Provider {
    inventory: Inventory,
    events: mpsc::Sender<String>,
    switch_to_new_tab: Option<Arc<Mutex<Workspace>>>,
}

impl Hardware for Provider {
    fn discover(&mut self) -> Result<Vec<Device>, String> {
        if let Some(state) = self.switch_to_new_tab.take() {
            state
                .try_lock()
                .map_err(|_| "workspace held during discovery")?
                .new_document(false);
        }
        self.inventory.lock().map_err(|_| "inventory")?.clone()
    }

    fn connect(&mut self, device: &Device) -> Result<Box<dyn Connection>, String> {
        if device.id == "busy" {
            return Err("Instrument in use.".into());
        }
        self.events
            .send(format!("open {}", device.id))
            .map_err(|why| why.to_string())?;
        Ok(Box::new(Driver(self.events.clone(), device.id.clone())))
    }

    fn set_enabled(&mut self, enabled: bool) {
        assert!(self.events.send(format!("enabled {enabled}")).is_ok());
    }
}

#[derive(Debug)]
struct Driver(mpsc::Sender<String>, String);

impl Drop for Driver {
    fn drop(&mut self) {
        let _ = self.0.send("release".to_owned());
    }
}

impl Connection for Driver {
    fn fault_switches(&self) -> Option<&dyn FaultSwitches> {
        self.1.starts_with("slot-switch").then_some(self)
    }

    fn testcard_slot(&self) -> Option<&dyn Slot> {
        if self.1 == "slot-plain" {
            Some(&self.0)
        } else {
            self.1.starts_with("slot").then_some(self)
        }
    }

    fn information(&mut self, device: &Device) -> Result<String, String> {
        self.0
            .send(format!("info {}", device.id))
            .map_err(|why| why.to_string())?;
        if device.id == "fault" {
            return Err("No response.".into());
        }
        Ok(format!("Serial {}", device.id))
    }

    fn unavailable(&self, command: &str) -> Option<&'static str> {
        (command != "mnSCPReal").then_some("Unsupported instrument.")
    }
}

fn run(
    check: impl FnOnce(
        &Mutex<Workspace>,
        &dyn Fn(&str, Value) -> Result<Value, String>,
        &Inventory,
        &mpsc::Receiver<String>,
    ) -> TestResult,
) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (events, rx) = mpsc::channel();
    let inventory = Arc::new(Mutex::new(Ok(vec![device("B"), device("A")])));
    let provider = Provider {
        inventory: Arc::clone(&inventory),
        events,
        switch_to_new_tab: None,
    };
    with_commands(
        EditorPreferences::read(&dir.path().join("settings.json")),
        Some(Box::new(provider)),
        |state, invoke| check(state, invoke, &inventory, &rx),
    )
}

#[test]
fn owner_is_checked_again_after_usb_discovery() -> TestResult {
    let workspace = Arc::new(Mutex::new(Workspace::default()));
    let owner = workspace
        .lock()
        .map_err(|_| "workspace")?
        .active()
        .interactive_owner();
    let (events, rx) = mpsc::channel();
    let mut provider = Provider {
        inventory: Arc::new(Mutex::new(Ok(vec![device("A")]))),
        events,
        switch_to_new_tab: Some(Arc::clone(&workspace)),
    };
    let result = request(
        &workspace,
        &mut provider,
        &owner,
        Operation::Connect { id: "A".into() },
    );
    assert!(result.is_err_and(|e| e.contains("active circuit")));
    assert!(rx.try_recv().is_err());
    Ok(())
}

#[test]
fn selects_by_instance_id_and_dispatches_only_owned_commands() -> TestResult {
    run(|state, invoke, _, events| {
        let owner = state
            .lock()
            .map_err(|_| "workspace")?
            .active()
            .interactive_owner();
        let initial = invoke("measurement_options", json!({"type":"setup","owner":owner}))?;
        let info = &initial["hardware"];
        assert_eq!(info["devices"][0]["id"], "A");
        assert_eq!(info["devices"][1]["id"], "B");
        assert!(info["session"].is_null());
        let send = |action| invoke("measurement_hardware", action);
        let connect = |id| send(json!({"type":"connect","owner":owner,"id":id}));
        assert!(connect("unknown").is_err());
        let reply = connect("B")?;
        assert_eq!(events.try_recv()?, "open B");
        assert_eq!(reply["owner"], owner);
        assert_eq!(reply["session"]["id"], "B");
        let supported = reply["services"]
            .as_array()
            .ok_or("services")?
            .iter()
            .filter(|s| s["unavailable"].is_null())
            .map(|s| s["command"].as_str())
            .collect::<Vec<_>>();
        assert_eq!(supported, [Some("mnSCPReal")]);
        assert!(connect("A").is_err());
        let token = &reply["session"]["token"];
        let information = json!({"type":"information","owner":owner,"token":token});
        let release = json!({"type":"disconnect","owner":owner,"token":token});
        assert!(send(json!({"type":"information","owner":"other","token":token})).is_err());
        assert!(send(json!({"type":"disconnect","owner":owner,"token":"stale"})).is_err());
        assert!(events.try_recv().is_err());
        assert_eq!(send(information.clone())?["notice"], "Serial B");
        assert_eq!(events.try_recv()?, "info B");
        assert!(send(release.clone())?["session"].is_null());
        assert_eq!(events.try_recv()?, "release");
        assert_ne!(connect("B")?["session"]["token"], *token);
        assert_eq!(events.try_recv()?, "open B");
        assert!(send(release).is_err_and(|e| e.contains(STALE)));
        assert!(send(information).is_err_and(|e| e.contains(STALE)));
        assert!(events.try_recv().is_err());
        assert!(!state.lock().map_err(|_| "workspace")?.snapshot().modified);
        Ok(())
    })
}

#[test]
fn unplug_driver_fault_and_failed_enumeration_release_without_rebinding() -> TestResult {
    run(|state, invoke, inventory, events| {
        let owner = state
            .lock()
            .map_err(|_| "workspace")?
            .active()
            .interactive_owner();
        let set = |entries| -> Result<(), String> {
            *inventory.lock().map_err(|_| "inventory")? = entries;
            Ok(())
        };
        let send = |action| invoke("measurement_hardware", action);
        let refresh = || send(json!({"type":"refresh","owner":owner}));
        let connect = |id| send(json!({"type":"connect","owner":owner,"id":id}));
        let information =
            |token: &Value| send(json!({"type":"information","owner":owner,"token":token}));
        set(Ok(vec![]))?;
        let empty = refresh()?;
        assert_eq!(empty["notice"], NO_DEVICE);
        let services = empty["services"].as_array().ok_or("services")?;
        assert_eq!(services.len(), 9);
        assert!(services.iter().all(|s| s["unavailable"].is_string()));
        let mut bad = device("bad");
        bad.unavailable = Some("Driver offline.".into());
        set(Ok(vec![bad, device("busy"), device("fault"), device("A")]))?;
        assert!(connect("bad").is_err_and(|e| e.contains("Driver offline")));
        assert!(connect("busy").is_err_and(|e| e.contains("in use")));
        assert!(events.try_recv().is_err());
        let broken = connect("fault")?;
        assert_eq!(events.try_recv()?, "open fault");
        let failed = information(&broken["session"]["token"])?;
        assert!(failed["session"].is_null());
        assert!(
            failed["notice"]
                .as_str()
                .is_some_and(|s| s.contains("No response"))
        );
        assert_eq!(events.try_recv()?, "info fault");
        assert_eq!(events.try_recv()?, "release");
        let active = connect("A")?;
        assert_eq!(events.try_recv()?, "open A");
        set(Ok(vec![device("B")]))?;
        let removed = information(&active["session"]["token"])?;
        assert_eq!(removed["notice"], LOST);
        assert!(removed["session"].is_null());
        assert_eq!(events.try_recv()?, "release");
        assert!(refresh()?["session"].is_null());
        connect("B")?;
        assert_eq!(events.try_recv()?, "open B");
        set(Err("SetupAPI failure".to_owned()))?;
        let error = refresh()?;
        assert_eq!(events.try_recv()?, "release");
        assert!(error["session"].is_null());
        assert!(
            error["notice"]
                .as_str()
                .is_some_and(|s| s.contains("SetupAPI failure"))
        );
        set(Ok(vec![device("A"), device("A")]))?;
        assert!(refresh()?["devices"].as_array().is_some_and(Vec::is_empty));
        Ok(())
    })
}

#[test]
fn switching_documents_or_disabling_hardware_relinquishes_the_session() -> TestResult {
    run(|state, invoke, _, events| {
        let workspace = || state.lock().map_err(|_| "workspace");
        let first = workspace()?.snapshot();
        let owner = first.interactive_owner;
        let reserve = || {
            invoke(
                "measurement_hardware",
                json!({"type":"connect","owner":owner,"id":"B"}),
            )
        };
        reserve()?;
        assert_eq!(events.try_recv()?, "open B");
        workspace()?.new_document(false);
        workspace()?.reconcile_interactive();
        assert_eq!(events.try_recv()?, "release");
        assert!(reserve().is_err());
        workspace()?.activate(&first.document_id)?;
        reserve()?;
        assert_eq!(events.try_recv()?, "open B");
        let toggle = |disable: bool| {
            invoke(
                "measurement_options",
                json!({
                    "type":"apply","owner":owner,"generatorMatching":false,"disableHardware":disable,
                    "expected":{"generatorMatching":false,"disableHardware":!disable}
                }),
            )
        };
        let disabled = toggle(true)?;
        assert!(disabled["setupUnavailable"].is_string());
        assert_eq!(events.try_recv()?, "release");
        assert_eq!(events.try_recv()?, "enabled false");
        assert!(reserve().is_err_and(|e| e.contains("Hardware is disabled")));
        toggle(false)?;
        assert_eq!(events.try_recv()?, "enabled true");
        assert!(events.try_recv().is_err());
        reserve()?;
        assert_eq!(events.try_recv()?, "open B");
        let close = workspace()?.prepare_close();
        workspace()?.finish_close(&close, true)?;
        workspace()?.reconcile_interactive();
        assert_eq!(events.try_recv()?, "release");
        Ok(())
    })
}

#[cfg(windows)]
#[test]
fn windows_setup_scans_without_automatically_reserving_or_advertising_services() -> TestResult {
    let dir = tempfile::tempdir()?;
    with_commands(
        EditorPreferences::read(&dir.path().join("editor.json")),
        platform(),
        |state, invoke| {
            let owner = state
                .lock()
                .map_err(|_| "workspace")?
                .active()
                .interactive_owner();
            let setup = invoke("measurement_options", json!({"type":"setup","owner":owner}))?;
            let info = &setup["hardware"];
            let devices = info["devices"].as_array().ok_or("missing device list")?;
            if devices.is_empty() {
                assert_eq!(info["notice"], NO_DEVICE);
            }
            assert!(info["session"].is_null());
            assert!(
                info["services"]
                    .as_array()
                    .is_some_and(|s| s.iter().all(|row| row["unavailable"].is_string()))
            );
            println!("Detected {} supported USB instruments.", devices.len());
            Ok(())
        },
    )
}
