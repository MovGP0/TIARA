use super::super::testcard::Card;
use super::*;

#[derive(Debug)]
struct FixtureBoard {
    name: &'static str,
    events: mpsc::Sender<String>,
    busy: bool,
}

impl Card for FixtureBoard {
    fn fault_switches(&self) -> Option<&dyn FaultSwitches> {
        (self.name == "Fault board").then_some(&self.events)
    }

    fn name(&self) -> &'static str {
        self.name
    }

    fn stop_pending(&mut self) -> Result<(), String> {
        self.events
            .send("stop".into())
            .map_err(|why| why.to_string())?;
        if std::mem::take(&mut self.busy) {
            return Err("Acquisition is still active.".into());
        }
        Ok(())
    }
}

impl Drop for FixtureBoard {
    fn drop(&mut self) {
        let _ = self.events.send("drop board".into());
    }
}

impl Slot for Driver {
    fn open(&self) -> Result<Box<dyn Card>, String> {
        self.0
            .send("identify".into())
            .map_err(|why| why.to_string())?;
        let name = match self.1.as_str() {
            "slot-empty" => return Err("No testcard is inserted.".into()),
            "slot-unnamed" => "  ",
            "slot-switch-board" => "Fault board",
            _ => "Example RLC board",
        };
        Ok(Box::new(FixtureBoard {
            name,
            events: self.0.clone(),
            busy: self.1 == "slot-busy",
        }))
    }

    fn switch_to_front_panel(&self) {
        assert!(self.0.send("front panel".into()).is_ok());
    }
}

// Provider with a slot but no front-panel callback.
impl Slot for mpsc::Sender<String> {
    fn open(&self) -> Result<Box<dyn Card>, String> {
        Ok(Box::new(FixtureBoard {
            name: "Basic board",
            events: self.clone(),
            busy: false,
        }))
    }
}

#[test]
fn unsupported_open_has_no_side_effects_even_when_the_device_list_changes() -> TestResult {
    run(|state, invoke, inventory, events| {
        let owner = state
            .lock()
            .map_err(|_| "workspace")?
            .active()
            .interactive_owner();
        let send = |action| invoke("measurement_hardware", action);
        let reservation = send(json!({"type":"connect","owner":owner,"id":"A"}))?;
        assert!(reservation["testcard"].is_null());
        assert_eq!(events.try_recv()?, "open A");
        let token = &reservation["session"]["token"];
        *inventory.lock().map_err(|_| "inventory")? = Ok(Vec::new());
        assert!(
            send(json!({"type":"openTestcard","owner":owner,"token":token}))
                .is_err_and(|e| e.contains("no testcard service"))
        );
        assert!(events.try_recv().is_err());
        *inventory.lock().map_err(|_| "inventory")? = Ok(vec![device("B"), device("A")]);
        assert_eq!(send(json!({"type":"refresh","owner":owner}))?, reservation);
        Ok(())
    })
}

#[test]
fn open_is_owned_and_reads_board_identity_only_from_the_provider() -> TestResult {
    run(|state, invoke, inventory, events| {
        let before = state.lock().map_err(|_| "workspace")?.snapshot();
        let owner = before.interactive_owner;
        let send = |action| invoke("measurement_hardware", action);
        *inventory.lock().map_err(|_| "inventory")? = Ok(vec![device("slot")]);
        let reservation = send(json!({"type":"connect","owner":owner,"id":"slot"}))?;
        assert_eq!(events.try_recv()?, "open slot");
        assert_eq!(reservation["testcard"], json!({"active":null}));
        let token = &reservation["session"]["token"];
        let open = json!({"type":"openTestcard","owner":owner,"token":token});
        for (field, bad) in [("owner", "other"), ("token", "stale"), ("name", "forged")] {
            let mut action = open.clone();
            action[field] = json!(bad);
            assert!(send(action).is_err());
        }
        assert!(events.try_recv().is_err());
        let reply = send(open.clone())?;
        assert_eq!(events.try_recv()?, "identify");
        assert_eq!(reply["session"], reservation["session"]);
        let active = &reply["testcard"]["active"];
        assert_eq!(active["name"], "Example RLC board");
        assert!(active["token"].as_str().is_some_and(|s| !s.is_empty()));
        assert_ne!(active["token"], *token);
        assert!(send(open).is_err_and(|e| e.contains("already open")));
        assert_eq!(send(json!({"type":"refresh","owner":owner}))?, reply);
        assert!(events.try_recv().is_err());
        let after = state.lock().map_err(|_| "workspace")?.snapshot();
        assert_eq!(after.document_id, before.document_id);
        assert_eq!(after.modified, before.modified);
        assert_eq!(after.can_undo, before.can_undo);
        *inventory.lock().map_err(|_| "inventory")? = Ok(Vec::new());
        let lost = send(json!({"type":"refresh","owner":owner}))?;
        assert_eq!(lost["notice"], LOST);
        assert!(lost["testcard"].is_null());
        assert_eq!(events.try_recv()?, "drop board");
        assert_eq!(events.try_recv()?, "release");
        Ok(())
    })
}

#[test]
fn missing_and_unidentified_boards_do_not_publish_a_selection() -> TestResult {
    run(|state, invoke, inventory, events| {
        let owner = state
            .lock()
            .map_err(|_| "workspace")?
            .active()
            .interactive_owner();
        let send = |action| invoke("measurement_hardware", action);
        for (id, message) in [
            ("slot-empty", "No testcard"),
            ("slot-unnamed", "did not identify"),
        ] {
            *inventory.lock().map_err(|_| "inventory")? = Ok(vec![device(id)]);
            let reserved = send(json!({"type":"connect","owner":owner,"id":id}))?;
            assert_eq!(events.try_recv()?, format!("open {id}"));
            let token = &reserved["session"]["token"];
            assert!(
                send(json!({"type":"openTestcard","owner":owner,"token":token}))
                    .is_err_and(|e| e.contains(message))
            );
            assert_eq!(events.try_recv()?, "identify");
            if id == "slot-unnamed" {
                assert_eq!(events.try_recv()?, "drop board");
            }
            assert_eq!(send(json!({"type":"refresh","owner":owner}))?, reserved);
            send(json!({"type":"disconnect","owner":owner,"token":token}))?;
            assert_eq!(events.try_recv()?, "release");
        }
        Ok(())
    })
}

#[test]
fn close_stops_work_before_releasing_only_the_current_card_then_restores_the_panel() -> TestResult {
    run(|state, invoke, inventory, events| {
        let before = state.lock().map_err(|_| "workspace")?.snapshot();
        let owner = before.interactive_owner;
        let send = |action| invoke("measurement_hardware", action);
        *inventory.lock().map_err(|_| "inventory")? = Ok(vec![device("slot-busy")]);
        let reserved = send(json!({"type":"connect","owner":owner,"id":"slot-busy"}))?;
        let token = &reserved["session"]["token"];
        let open = || send(json!({"type":"openTestcard","owner":owner,"token":token}));
        let close = |card: &Value| json!({"type":"closeTestcard","owner":owner,"token":token,"cardToken":card});
        assert!(send(close(&json!("none"))).is_err_and(|e| e.contains("No testcard")));
        let opened = open()?;
        let card = &opened["testcard"]["active"]["token"];
        assert_eq!(events.try_recv()?, "open slot-busy");
        assert_eq!(events.try_recv()?, "identify");
        for key in ["token", "owner", "cardToken"] {
            let mut action = close(card);
            action[key] = json!("foreign");
            assert!(send(action).is_err());
        }
        assert!(send(json!({"type":"closeTestcard","owner":owner,"token":token})).is_err());
        assert!(events.try_recv().is_err());
        assert!(send(close(card)).is_err_and(|e| e.contains("still active")));
        assert_eq!(events.try_recv()?, "stop");
        assert_eq!(send(json!({"type":"refresh","owner":owner}))?, opened);
        assert!(events.try_recv().is_err());
        assert_eq!(send(close(card))?, reserved);
        for expected in ["stop", "drop board", "front panel"] {
            assert_eq!(events.try_recv()?, expected);
        }
        let after = state.lock().map_err(|_| "workspace")?.snapshot();
        assert_eq!(after.document_id, before.document_id);
        assert_eq!(after.modified, before.modified);
        assert_eq!(after.can_undo, before.can_undo);
        let reopened = open()?;
        assert_ne!(reopened["testcard"]["active"]["token"], *card);
        assert_eq!(events.try_recv()?, "identify");
        assert!(send(close(card)).is_err_and(|e| e.contains("testcard changed")));
        assert_eq!(send(json!({"type":"refresh","owner":owner}))?, reopened);
        assert!(events.try_recv().is_err());
        Ok(())
    })
}

#[test]
fn close_without_front_panel_preserves_the_reservation_and_unplug_drops_it() -> TestResult {
    run(|state, invoke, inventory, events| {
        let owner = state
            .lock()
            .map_err(|_| "workspace")?
            .active()
            .interactive_owner();
        let send = |action| invoke("measurement_hardware", action);
        *inventory.lock().map_err(|_| "inventory")? = Ok(vec![device("slot-plain")]);
        let reserved = send(json!({"type":"connect","owner":owner,"id":"slot-plain"}))?;
        assert_eq!(events.try_recv()?, "open slot-plain");
        let token = &reserved["session"]["token"];
        for unplug in [false, true] {
            let opened = send(json!({"type":"openTestcard","owner":owner,"token":token}))?;
            if unplug {
                *inventory.lock().map_err(|_| "inventory")? = Ok(Vec::new());
            }
            let closed = send(json!({"type":"closeTestcard","owner":owner,"token":token,
                "cardToken":opened["testcard"]["active"]["token"]}))?;
            if unplug {
                assert_eq!(closed["notice"], LOST);
                assert!(closed["session"].is_null());
                assert_eq!(events.try_recv()?, "drop board");
                assert_eq!(events.try_recv()?, "release");
            } else {
                assert_eq!(closed, reserved);
                assert_eq!(events.try_recv()?, "stop");
                assert_eq!(events.try_recv()?, "drop board");
            }
            assert!(events.try_recv().is_err());
        }
        Ok(())
    })
}
