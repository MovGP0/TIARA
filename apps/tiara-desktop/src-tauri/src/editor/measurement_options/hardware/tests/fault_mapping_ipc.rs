use super::*;
use crate::editor::exam_manager::{Command, Navigation};
use tiara_circuit::schematic_document::exam::Action as EditExam;

const READ: &str = "read_fault_mapping";
const APPLY: &str = "map_exam_fault";
const HW: &str = "measurement_hardware";

impl FaultSwitches for Driver {
    fn set_switches(&self, mask: u8) -> Result<(), String> {
        if self.1 == "slot-switch-error" {
            return Err("Switch controller rejected the pattern.".into());
        }
        self.0
            .send(format!("panel {mask}"))
            .map_err(|why| why.to_string())
    }
}

impl FaultSwitches for mpsc::Sender<String> {
    fn set_switches(&self, mask: u8) -> Result<(), String> {
        self.send(format!("board {mask}"))
            .map_err(|why| why.to_string())
    }
}

fn open_exam(state: &Mutex<Workspace>) -> TestResultWithValue {
    let mut workspace = state.lock().map_err(|_| "workspace")?;
    let owner = workspace.active().interactive_owner();
    let snapshot = workspace.exam_manager(&owner, None, Command::Panel(Navigation::Toggle))?;
    drop(workspace);
    let token = snapshot.exam_manager.ok_or("panel")?.token;
    Ok(json!({"owner":owner,"token":token}))
}

type TestResultWithValue = Result<Value, Box<dyn std::error::Error>>;

fn apply(exam: &Value, mask: i32, reservation: &Value) -> Value {
    json!({"owner":exam["owner"], "token":exam["token"],"mask":mask,"reservation":reservation})
}

#[test]
fn offline_patterns_follow_the_selected_version_and_never_drive_the_device() -> TestResult {
    run(|state, invoke, _, events| {
        let original = open_exam(state)?;
        let owner = original["owner"].as_str().ok_or("owner")?;
        let initial = invoke(READ, original.clone())?;
        assert_eq!(initial["mask"], 0);
        assert!(initial["reservation"].is_null());
        let next = state.lock().map_err(|_| "workspace")?.exam_manager(
            owner,
            original["token"].as_str(),
            Command::Edit(EditExam::NewVersion),
        )?;
        let exam = json!({"owner":owner,"token":next.exam_manager.ok_or("version")?.token});
        assert!(invoke(APPLY, apply(&original, 1, &Value::Null)).is_err());
        assert!(invoke(READ, original).is_err());
        for invalid in [-1, 256] {
            assert!(invoke(APPLY, apply(&exam, invalid, &Value::Null)).is_err());
        }
        let saved = invoke(APPLY, apply(&exam, 129, &Value::Null))?;
        assert_eq!(saved["examManager"]["offMask"], 129);
        assert_eq!(saved["examManager"]["version"], 1);
        assert!(invoke(APPLY, apply(&exam, 1, &Value::Null)).is_err());
        let updated = json!({"owner":exam["owner"],"token":saved["examManager"]["token"]});
        assert_eq!(invoke(READ, updated)?["mask"], 129);
        let mut ws = state.lock().map_err(|_| "workspace")?;
        let undo = ws.active_mut().edit(crate::Edit::Undo {})?;
        let redo = ws.active_mut().edit(crate::Edit::Redo {})?;
        drop(ws);
        assert_eq!(undo.exam_manager.ok_or("undo")?.content.off_mask, 0);
        assert_eq!(redo.exam_manager.ok_or("redo")?.content.off_mask, 129);
        assert!(events.try_recv().is_err());
        Ok(())
    })
}

#[test]
fn switches_require_explicit_current_approval_and_never_replay_on_undo() -> TestResult {
    run(|state, invoke, inventory, events| {
        let mut exam = open_exam(state)?;
        let owner = exam["owner"].clone();
        *inventory.lock().map_err(|_| "inventory")? = Ok(vec![device("slot-switch")]);
        let connect = || {
            invoke(
                HW,
                json!({"type":"connect","owner":owner,"id":"slot-switch"}),
            )
        };
        let first = connect()?;
        assert_eq!(events.try_recv()?, "open slot-switch");
        let initial = invoke(READ, exam.clone())?;
        assert_eq!(initial["device"], "slot-switch");
        assert!(initial["reservation"].is_string());
        let saved = invoke(APPLY, apply(&exam, 42, &Value::Null))?;
        exam["token"] = saved["examManager"]["token"].clone();
        assert!(events.try_recv().is_err());
        invoke(
            HW,
            json!({"type":"disconnect","owner":owner,"token":first["session"]["token"]}),
        )?;
        assert_eq!(events.try_recv()?, "release");
        connect()?;
        assert_eq!(events.try_recv()?, "open slot-switch");
        assert!(invoke(APPLY, apply(&exam, 7, &initial["reservation"])).is_err());
        let current = invoke(READ, exam.clone())?;
        assert_eq!(current["mask"], 42);
        let request = apply(&exam, 255, &current["reservation"]);
        for key in ["token", "owner", "reservation", "device"] {
            let mut bad = request.clone();
            bad[key] = json!("invalid");
            assert!(invoke(APPLY, bad).is_err());
        }
        assert!(events.try_recv().is_err());
        let submitted = invoke(APPLY, request.clone())?;
        assert_eq!(events.try_recv()?, "panel 255");
        assert_eq!(submitted["examManager"]["offMask"], 255);
        assert!(invoke(APPLY, request).is_err());
        let undo = state
            .lock()
            .map_err(|_| "workspace")?
            .active_mut()
            .edit(crate::Edit::Undo {})?;
        assert_eq!(undo.exam_manager.ok_or("undo")?.content.off_mask, 42);
        assert!(events.try_recv().is_err());
        Ok(())
    })
}

#[test]
fn unsupported_and_disabled_hardware_leave_offline_authoring_available() -> TestResult {
    run(|state, invoke, _, events| {
        let exam = open_exam(state)?;
        let owner = &exam["owner"];
        let handle = invoke(HW, json!({"type":"connect","owner":owner,"id":"A"}))?;
        assert_eq!(events.try_recv()?, "open A");
        let forged = apply(&exam, 128, &handle["session"]["token"]);
        let before = invoke(READ, exam.clone())?;
        assert!(before["reservation"].is_null());
        assert!(invoke(APPLY, forged.clone()).is_err_and(|e| e.contains("no fault switch")));
        invoke(
            "measurement_options",
            json!({
                "type":"apply","owner":owner,"generatorMatching":false,"disableHardware":true,
                "expected":{"generatorMatching":false,"disableHardware":false}
            }),
        )?;
        assert_eq!(events.try_recv()?, "release");
        assert_eq!(events.try_recv()?, "enabled false");
        assert!(invoke(APPLY, forged).is_err_and(|e| e.contains("disabled")));
        assert_eq!(invoke(READ, exam.clone())?["mask"], 0);
        let saved = invoke(APPLY, apply(&exam, 128, &Value::Null))?;
        assert_eq!(saved["examManager"]["offMask"], 128);
        assert!(events.try_recv().is_err());
        Ok(())
    })
}

#[test]
fn rejected_or_disconnected_controller_preserves_the_document_and_history() -> TestResult {
    run(|state, invoke, inventory, events| {
        let exam = open_exam(state)?;
        let snapshot = || {
            state
                .lock()
                .map(|ws| ws.snapshot())
                .map_err(|_| "workspace")
        };
        let before = snapshot()?;
        *inventory.lock().map_err(|_| "inventory")? = Ok(vec![device("slot-switch-error")]);
        invoke(
            HW,
            json!({"type":"connect","id":"slot-switch-error","owner":exam["owner"]}),
        )?;
        assert_eq!(events.try_recv()?, "open slot-switch-error");
        let reservation = invoke(READ, exam.clone())?["reservation"].clone();
        let request = apply(&exam, 96, &reservation);
        assert!(invoke(APPLY, request.clone()).is_err_and(|e| e.contains("rejected")));
        assert_eq!(invoke(READ, exam.clone())?["mask"], 0);
        *inventory.lock().map_err(|_| "inventory")? = Ok(vec![]);
        assert!(invoke(APPLY, request).is_err_and(|e| e.contains("released")));
        assert_eq!(events.try_recv()?, "release");
        let after = snapshot()?;
        assert_eq!(after.modified, before.modified);
        assert_eq!(after.can_undo, before.can_undo);
        assert_eq!(invoke(READ, exam)?["mask"], 0);
        assert!(events.try_recv().is_err());
        Ok(())
    })
}

#[test]
fn an_open_card_owns_its_switches_and_never_falls_back_to_the_panel() -> TestResult {
    for id in ["slot-switch", "slot-switch-board"] {
        run(|state, invoke, inventory, events| {
            let exam = open_exam(state)?;
            let owner = &exam["owner"];
            *inventory.lock().map_err(|_| "inventory")? = Ok(vec![device(id)]);
            let connection = invoke(HW, json!({"type":"connect","id":id,"owner":owner}))?;
            assert_eq!(events.try_recv()?, format!("open {id}"));
            let panel = invoke(READ, exam.clone())?;
            let token = &connection["session"]["token"];
            invoke(
                HW,
                json!({"type":"openTestcard","owner":owner,"token":token}),
            )?;
            assert_eq!(events.try_recv()?, "identify");
            let card = invoke(READ, exam.clone())?;
            assert!(invoke(APPLY, apply(&exam, 129, &panel["reservation"])).is_err());
            if id == "slot-switch-board" {
                assert_ne!(card["reservation"], panel["reservation"]);
                assert!(
                    card["device"]
                        .as_str()
                        .is_some_and(|s| s.contains("Fault board"))
                );
                invoke(APPLY, apply(&exam, 129, &card["reservation"]))?;
                assert_eq!(events.try_recv()?, "board 129");
            } else {
                assert!(card["reservation"].is_null());
                assert!(
                    card["unavailable"]
                        .as_str()
                        .is_some_and(|s| s.contains("testcard"))
                );
            }
            assert!(events.try_recv().is_err());
            Ok(())
        })?;
    }
    Ok(())
}
