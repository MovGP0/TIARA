use super::{divider, tests::Picker};
use crate::Workspace;
use serde_json::{Value, json};
use std::{fs, path::Path, sync::Mutex};

pub(super) fn verify(
    state: &Mutex<Workspace>,
    picker: &Picker,
    dir: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = dir.join("diode.pdsprj");
    let bytes = divider::diode()?;
    fs::write(&path, &bytes)?;
    let owner = state
        .lock()
        .map_err(|_| "lock")?
        .active_mut()
        .interactive_owner();
    let pick = |file: Option<&Path>| -> Result<(), String> {
        picker
            .0
            .lock()
            .map_err(|_| "picker")?
            .push(file.map(Path::to_owned));
        Ok(())
    };
    pick(Some(&path))?;
    let report = invoke("open_proteus", &json!({"owner":owner}))?;
    assert_eq!(report["requirements"][0]["name"], "1N4001");
    let session = &report["session"];
    let command = "preview_proteus_model";
    let args = json!({"session":session,"group":0});
    assert!(invoke(command, &json!({"session":"stale","group":0})).is_err());
    assert!(invoke(command, &json!({"session":session,"group":1})).is_err());
    pick(None)?;
    assert!(invoke(command, &args)?.is_null());
    let file = dir.join("Other.LIB");
    let choose = |data: &str| -> Result<Value, String> {
        fs::write(&file, data).map_err(|e| e.to_string())?;
        pick(Some(&file))?;
        invoke(command, &args)
    };
    for bad in [
        ".model 1N4001 PNP",
        ".model 1N4001 D\n.model 1n4001 D",
        "<Encrypted Library>",
        ".subckt outer 1 2\n.model 1N4001 D\n.ends",
    ] {
        assert!(choose(bad).is_err());
    }
    let source = "* internal example\n.model 1n4001 D(IS=12345p)";
    let first = choose(source)?;
    assert_eq!(first["family"], "D");
    assert_eq!(first["terminals"], json!([["A", "A"], ["K", "K"]]));
    assert_eq!(first["file"], "Other.LIB");
    assert_eq!(first["line"], 2);
    assert_eq!(first["differentLibrary"], true);
    assert!(!first.to_string().contains("12345"));
    assert!(!first.to_string().contains("internal example"));
    let apply = |p: &Value, action: &str| {
        invoke(
            "set_proteus_model",
            &json!({"session":session,"token":p["token"],"group":0,"action":action}),
        )
    };
    fs::write(&file, ".model 1N4001 D")?;
    assert!(apply(&first, "confirm").is_err_and(|e| e.contains("changed")));
    let second = choose(source)?;
    assert!(apply(&first, "confirm").is_err());
    apply(&second, "discard")?;
    assert!(apply(&second, "confirm").is_err());
    let third = choose(source)?;
    apply(&third, "confirm")?;
    assert!(apply(&third, "confirm").is_err());
    assert!(invoke("convert_proteus", &json!({"session":session})).is_err());
    pick(None)?;
    assert!(invoke(command, &args)?.is_null());
    let fourth = choose(source)?;
    apply(&fourth, "discard")?;
    apply(&third, "remove")?;
    assert!(apply(&third, "remove").is_err());
    let last = choose(source)?;
    invoke("close_proteus", &json!({"session":session}))?;
    assert!(apply(&last, "confirm").is_err());
    assert_eq!(fs::read(path)?, bytes);
    assert_eq!(
        state
            .lock()
            .map_err(|_| "lock")?
            .active_mut()
            .interactive_owner(),
        owner
    );
    Ok(())
}
