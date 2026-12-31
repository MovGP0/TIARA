use super::{App, Test};
use crate::{Edit, Snapshot, Workspace};
use serde_json::{Value, json};
use std::{fs, path::Path, sync::Mutex};
use tauri::Manager;
use tiara_format_ports::Export;
use tiara_format_tfc::{McuBody, Tfc, new_chart};

#[path = "../../../../../../../crates/tiara-circuit/tests/fixtures/flowchart.rs"]
mod host;
#[path = "../../../../../../../crates/formats/tfc/tests/fixtures/mcu.rs"]
mod program;

fn timer() -> Test<Vec<u8>> {
    let mut bytes = Vec::new();
    Tfc.export(&new_chart(), &mut bytes)?;
    Ok(program::payload(&bytes))
}

impl App {
    fn circuit<T>(&self, action: impl FnOnce(&mut Workspace) -> Result<T, String>) -> Test<T> {
        let state = self.0.state::<Mutex<Workspace>>();
        let mut ws = state.lock().map_err(|_| "workspace lock")?;
        let result = action(&mut ws);
        drop(ws);
        Ok(result?)
    }

    fn selected(&self, id: u32) -> Test<Snapshot> {
        self.circuit(|ws| {
            let snapshot = ws.active_mut().edit(Edit::Select { id: Some(id) })?;
            Ok(ws.decorate(snapshot))
        })
    }

    fn attach(&self, id: u32) -> Test<Value> {
        let s = self.selected(id)?;
        assert_eq!(s.mcu_flowchart, Some(id));
        Ok(self.send(
            &Value::Null,
            json!({"type":"openMcu","owner":s.interactive_owner,"id":id,"discard":false}),
        )?)
    }

    fn payload(&self, id: u32) -> Test<Vec<u8>> {
        let owner = self.selected(id)?.interactive_owner;
        self.circuit(|ws| {
            Ok(ws
                .active()
                .mcu_source(&owner, id)?
                .record
                .payload()
                .to_vec())
        })
    }

    fn load(&self, path: &Path) -> Test<Snapshot> {
        self.circuit(|ws| ws.open(path))
    }
}

fn duration(micros: u32) -> Value {
    json!({"type":"update","id":1,"block":{"kind":"delay","micros":true,"duration":micros}})
}

#[test]
fn applying_the_second_mcu_is_one_circuit_edit_and_persists_only_on_save() -> Test {
    let app = App::new()?;
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("Timers.tsc");
    let payload = timer()?;
    let original = host::pair(&payload, &payload);
    fs::write(&path, &original)?;
    app.load(&path)?;
    let view = app.attach(2)?;
    assert_eq!(view["link"]["component"], "U2");
    assert_eq!(view["link"]["frequencyHz"], 4_000_000);
    assert_eq!(view["name"], "timing.tfc");
    assert_eq!(view["target"], "PIC16F73");
    assert!(
        app.send(&view, json!({"type":"target","target":"PIC16F84A"}))
            .is_err()
    );
    let edit = app.send(&view, duration(12))?;
    assert_eq!(edit["dirty"], true);
    let saved = app.send(&edit, json!({"type":"save"}))?;
    assert_eq!(saved["dirty"], false);
    assert_eq!(saved["updatedCircuit"]["modified"], true);
    assert_eq!(saved["updatedCircuit"]["documents"][0]["modified"], true);
    assert_eq!(saved["updatedCircuit"]["selected"], json!([2]));
    assert_eq!(fs::read(&path)?, original);
    let changed = app.payload(2)?;
    assert_ne!(changed, payload);
    let body = McuBody::parse(&changed, "PIC16F73")?;
    assert_eq!(body.frequency_hz(), 4_000_000);
    assert_eq!(app.payload(1)?, payload);
    let undone = app.circuit(|ws| ws.active_mut().edit(Edit::Undo {}))?;
    assert!(!undone.modified);
    assert_eq!(app.payload(2)?, payload);
    assert!(app.send(&saved, json!({"type":"save"})).is_err());
    app.circuit(|ws| ws.active_mut().edit(Edit::Redo {}))?;
    assert_eq!(app.payload(2)?, changed);
    app.circuit(Workspace::save_existing)?;
    let again = App::new()?;
    again.load(&path)?;
    assert_eq!(again.payload(1)?, payload);
    let reopened = again.attach(2)?;
    assert_eq!(reopened["generated"], saved["generated"]);
    assert_eq!(reopened["blocks"][1]["spec"]["duration"], 12);
    Ok(())
}

#[test]
fn stale_mcu_selection_can_save_a_copy_without_retargeting_or_discarding() -> Test {
    let app = App::new()?;
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("Timers.tsc");
    let payload = timer()?;
    fs::write(&path, host::pair(&payload, &payload))?;
    app.load(&path)?;
    let view = app.attach(1)?;
    let edit = app.send(&view, duration(25))?;
    let other = app.selected(2)?;
    let open = json!({"type":"openMcu","id":2,"owner":other.interactive_owner,"discard":false});
    assert!(app.send(&edit, open).is_err());
    assert!(app.send(&edit, json!({"type":"save"})).is_err());
    let copy = folder.path().join("timer.tfc");
    app.pick(Some(copy.clone()))?;
    let copied = app.send(&edit, json!({"type":"saveAs"}))?;
    assert_eq!(copied["link"], view["link"]);
    assert_eq!(copied["dirty"], true);
    assert!(copied["updatedCircuit"].is_null());
    assert!(
        app.send(&copied, json!({"type":"close","discard":true}))?
            .is_null()
    );
    assert_eq!(app.payload(1)?, payload);
    assert_eq!(app.payload(2)?, payload);
    app.pick(Some(copy))?;
    let reopened = app.send(&Value::Null, json!({"type":"open","discard":false}))?;
    assert!(reopened["link"].is_null());
    assert_eq!(reopened["generated"], edit["generated"]);
    Ok(())
}

#[test]
fn invalid_chart_failed_open_and_wrong_circuit_preserve_the_live_session() -> Test {
    let app = App::new()?;
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("Timer.tsc");
    let payload = timer()?;
    fs::write(&path, host::circuit(&payload))?;
    app.load(&path)?;
    let view = app.attach(1)?;
    let bad = app.send(&view, json!({"type":"disconnect","source":0,"branch":0}))?;
    assert!(app.send(&bad, json!({"type":"save"})).is_err());
    assert_eq!(app.payload(1)?, payload);
    let restored = app.send(&bad, json!({"type":"undo"}))?;
    let edit = app.send(&restored, duration(40))?;
    let other = folder.path().join("Other.tsc");
    fs::write(&other, host::circuit(&payload))?;
    app.load(&other)?;
    app.selected(1)?;
    assert!(app.send(&edit, json!({"type":"save"})).is_err());
    let invalid = folder.path().join("Malformed.tsc");
    fs::write(&invalid, host::circuit(&program::payload(&[0; 12])))?;
    app.load(&invalid)?;
    let owner = app.selected(1)?.interactive_owner;
    assert!(
        app.send(
            &edit,
            json!({"type":"openMcu","id":1,"owner":owner,"discard":true})
        )
        .is_err()
    );
    assert_eq!(
        app.send(&edit, json!({"type":"undo"}))?["generated"],
        view["generated"]
    );
    Ok(())
}

#[test]
fn local_pic_adder_changes_the_mask_and_reopens_a_separate_native_copy() -> Test {
    let Some(path) = std::env::var_os("TIARA_MCU_ADDER") else {
        return Ok(());
    };
    let folder = tempfile::tempdir()?;
    let app = App::new()?;
    let doc = app.load(Path::new(&path))?;
    let id = doc
        .parts
        .iter()
        .find(|p| p.label == "PIC")
        .ok_or("Missing PIC")?
        .id
        .number();
    let view = app.attach(id)?;
    assert_eq!(view["link"]["frequencyHz"], 1_000_000);
    let read = view["blocks"]
        .as_array()
        .ok_or("Missing blocks")?
        .iter()
        .find(|b| b["spec"]["kind"] == "read" && b["spec"]["port"] == "PORTA")
        .ok_or("Missing input")?;
    let mut spec = read["spec"].clone();
    spec["mask"] = json!(31);
    let edited = app.send(&view, json!({"type":"update","id":read["id"],"block":spec}))?;
    assert_ne!(edited["generated"]["hex"], view["generated"]["hex"]);
    assert_eq!(edited["problem"], "");
    let applied = app.send(&edited, json!({"type":"save"}))?;
    assert_eq!(applied["updatedCircuit"]["modified"], true);
    let copy = folder.path().join("Adder copy.tsc");
    app.circuit(|ws| ws.active_mut().save(&copy))?;
    let again = App::new()?;
    again.load(&copy)?;
    let reopened = again.attach(id)?;
    assert_eq!(reopened["generated"], edited["generated"]);
    assert_eq!(reopened["blocks"], edited["blocks"]);
    Ok(())
}

#[path = "../../../../../../../crates/formats/tfc/tests/fixtures/timing.rs"]
mod timing;

fn change_timer(path: &Path, expected_clock: u32) -> Test {
    let dir = tempfile::tempdir()?;
    let app = App::new()?;
    let sheet = app.load(path)?;
    let id = sheet
        .parts
        .iter()
        .find(|p| p.label == "U1")
        .ok_or("Missing U1")?
        .id
        .number();
    let chart = app.attach(id)?;
    assert_eq!(chart["link"]["frequencyHz"], expected_clock);
    let delay = chart["blocks"]
        .as_array()
        .ok_or("No blocks")?
        .iter()
        .find(|b| b["spec"]["kind"] == "delay")
        .ok_or("No delay")?;
    let next = app.send(&chart,json!({"type":"update","id":delay["id"],"block":{"kind":"delay","duration":250,"micros":false}}))?;
    assert_eq!(next["problem"], "");
    assert_ne!(next["generated"]["hex"], chart["generated"]["hex"]);
    let applied = app.send(&next, json!({"type":"save"}))?;
    assert_eq!(applied["updatedCircuit"]["modified"], true);
    let copy = dir.path().join("Shorter.tsc");
    app.circuit(|ws| ws.active_mut().save(&copy))?;
    let again = App::new()?;
    again.load(&copy)?;
    let reopened = again.attach(id)?;
    assert_eq!(reopened["generated"], next["generated"]);
    assert_eq!(reopened["blocks"], next["blocks"]);
    Ok(())
}

#[test]
fn revision_111_timing_chart_is_saved_through_its_own_mcu_wrapper() -> Test {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Timer.tsc");
    let mut bytes = Vec::new();
    Tfc.export(&timing::chart(), &mut bytes)?;
    fs::write(
        &path,
        host::modern_circuit(&program::modern_payload(&bytes)),
    )?;
    change_timer(&path, 4_000_000)?;
    if let Some(paths) = std::env::var_os("TIARA_MCU_TIMERS") {
        for path in std::env::split_paths(&paths) {
            change_timer(&path, 1_000_000)?;
        }
    }
    Ok(())
}
