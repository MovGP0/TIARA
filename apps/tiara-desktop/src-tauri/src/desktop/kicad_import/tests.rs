use super::*;
use serde_json::{Value, json};
use std::fs;
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_circuit::{netlist, pcb};
type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(super) struct Picker(Mutex<Option<PathBuf>>);
impl Picker {
    pub(super) fn choose(&self) -> Option<PathBuf> {
        self.0.lock().ok()?.take()
    }
}

const ROOT: &str = r##"(kicad_sch (version 20251024)(uuid 00000000-0000-4000-8000-000000000001)
(lib_symbols
 (symbol "power:VCC" (power) (property "Value" "VCC")
  (symbol "VCC_1_1" (pin power_in line(at 0 0 0)(length 0)(name "VCC")(number "1")))))
(symbol (lib_id "power:VCC")(at 0 0 0)(property "Reference" "#PWR01")(property "Value" "VCC"))
(wire (pts(xy 0 0)(xy 2.54 0)))
(wire (pts(xy 0 5.08)(xy 2.54 5.08)))
(wire (pts(xy 0 10.16)(xy 2.54 10.16)))
(sheet (at 2.54 3.81)(size 5.08 2.54)(uuid 00000000-0000-4000-8000-00000000000a)(property "Sheetname" "Left")(property "Sheetfile" "leaf.kicad_sch")(pin "IN" input(at 2.54 5.08 180)))
(sheet (at 2.54 8.89)(size 5.08 2.54)(uuid 00000000-0000-4000-8000-00000000000b)(property "Sheetname" "Right")(property "Sheetfile" "leaf.kicad_sch")(pin "IN" input(at 2.54 10.16 180))))"##;

const CHILD: &str = r##"(kicad_sch (version 20251024)(uuid 00000000-0000-4000-8000-000000000002)
(lib_symbols
 (symbol "test:Gate" (property "Reference" "U")(property "Value" "Gate")(property "Footprint" "Example:Gate")
 (symbol "Gate_1_1"
  (pin input line(at 0 0 0)(length 2.54)(name "IN")(number "1"))
  (pin output line(at 5.08 0 180)(length 2.54)(name "OUT")(number "2"))
  (pin power_in line(at 2.54 2.54 0)(length 0)(hide yes)(name "VCC")(number "3"))))
 (symbol "power:TEST" (power local)(property "Value" "TEST")
  (symbol "TEST_1_1"(pin power_in line(at 0 0 0)(length 0)(name "")(number "1")))))
(symbol (lib_id "test:Gate")(at 0 0 0)(property "Reference" "U1")
 (instances(project "Main" (path "/00000000-0000-4000-8000-000000000001/00000000-0000-4000-8000-00000000000a"(reference "U1")(unit 1))(path "/00000000-0000-4000-8000-000000000001/00000000-0000-4000-8000-00000000000b"(reference "U2")(unit 1)))))
(symbol (lib_id "power:TEST")(at 5.08 0 0)(property "Reference" "#PWR02")(property "Value" "TEST")(instances (project "Main" (path "/00000000-0000-4000-8000-000000000001/00000000-0000-4000-8000-00000000000a" (reference "#PWR02")(unit 1))(path "/00000000-0000-4000-8000-000000000001/00000000-0000-4000-8000-00000000000b" (reference "#PWR03")(unit 1)))))
(hierarchical_label "IN"(at 0 0 0))
(label "W42"(at 0 0 0))
(wire(pts(xy 5.08 0)(xy 7.62 0)))
(wire(pts(xy 0 5.08)(xy 2.54 5.08)))
(global_label "VCC"(at 2.54 5.08 0)))"##;

fn fixture(directory: &Path) -> Test<PathBuf> {
    let file = directory.join("Main.kicad_sch");
    fs::write(&file, ROOT)?;
    fs::write(directory.join("leaf.kicad_sch"), CHILD)?;
    Ok(file)
}

fn assert_connections(doc: &Document) -> Test {
    assert!(doc.is_kicad_project());
    let nets = netlist::nets(doc);
    assert_eq!(nets.len(), 5);
    assert!(netlist::missing_supplies(doc, &nets).is_empty());
    let net = |reference: &str, pad: &str| -> Test<usize> {
        let id = doc
            .parts()
            .iter()
            .find(|p| p.label == reference)
            .ok_or("missing part")?
            .id;
        Ok(nets
            .iter()
            .position(|n| n.pins.contains(&(id, pad.into())))
            .ok_or("missing contact")?)
    };
    assert_eq!(net("U1", "3")?, net("#PWR01", "1")?);
    assert_eq!(net("U2", "3")?, net("U1", "3")?);
    assert_ne!(net("U1", "2")?, net("U2", "2")?);
    assert_ne!(net("U1", "1")?, net("U2", "1")?);
    for reference in ["U1", "U2"] {
        assert_ne!(net(reference, "1")?, net(reference, "3")?);
        assert!(nets[net(reference, "1")?].places.len() >= 3);
    }
    let board = pcb::project(doc, |_, _| Err("no native pads".into()))?;
    let rail = board
        .nets
        .iter()
        .find(|n| n.name == "VCC")
        .ok_or("VCC not projected")?;
    assert_eq!(rail.pads.len(), 2);
    assert!(rail.pads.iter().all(|p| p.number == "3"));
    Ok(())
}

#[test]
fn repeated_sheets_keep_local_rails_and_share_hidden_global_inputs_after_save() -> Test {
    let dir = tempfile::tempdir()?;
    let root = fixture(dir.path())?;
    let (doc, notes) = draft(&root)?;
    assert!(notes[0].contains("3 sheet instances"));
    assert_connections(&doc)?;
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: doc,
            ..Default::default()
        },
        &mut bytes,
    )?;
    let mut json: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(json["version"], 45);
    assert_connections(&tiara_core::macro_file::decode(&bytes)?.circuit)?;
    json["version"] = json!(44);
    assert!(tiara_core::macro_file::decode(&serde_json::to_vec(&json)?).is_err());
    fs::write(&root, ROOT.replace("VCC", "VDD"))?;
    fs::write(
        dir.path().join("leaf.kicad_sch"),
        CHILD.replace("global_label", "label"),
    )?;
    let (second, _) = draft(&root)?;
    assert_eq!(
        netlist::missing_supplies(&second, &netlist::nets(&second)).len(),
        2
    );
    Ok(())
}

#[test]
fn repeated_sheet_pad_groups_match_installed_kicad() -> Test {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let dir = tempfile::tempdir()?;
    let root = fixture(dir.path())?;
    let path = dir.path().join("reference.net");
    let output = std::process::Command::new(cli)
        .args([
            "sch",
            "export",
            "netlist",
            "--format",
            "kicadsexpr",
            "--output",
        ])
        .arg(&path)
        .arg(&root)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let export = tiara_kicad_sexpr::parse(&fs::read(path)?, "export")?;
    let mut expected = Vec::new();
    for net in export
        .child("nets")
        .ok_or("no exported nets")?
        .children("net")
    {
        let mut pads = Vec::new();
        for node in net.children("node") {
            pads.push((
                node.value("ref").ok_or("missing reference")?,
                node.value("pin").ok_or("missing pin")?,
            ));
        }
        pads.sort_unstable();
        expected.push(pads);
    }
    assert_eq!(expected.len(), 5);
    expected.sort_unstable();
    let (doc, _) = draft(&root)?;
    let board = pcb::project(&doc, |_, _| Err("no native pads".into()))?;
    let mut actual = Vec::new();
    for net in &board.nets {
        let mut pads: Vec<_> = net
            .pads
            .iter()
            .map(|pad| (pad.reference.as_str(), pad.number.as_str()))
            .collect();
        pads.sort_unstable();
        actual.push(pads);
    }
    actual.sort_unstable();
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn label_paths_do_not_alias_and_ambiguous_sheet_names_are_rejected() -> Test {
    let dir = tempfile::tempdir()?;
    let root = fixture(dir.path())?;
    let (doc, _) = draft(&root)?;
    let labels = doc.virtual_connections().0;
    for name in ["@/Left/W42", "@/Right/W42"] {
        assert!(labels.iter().any(|label| label.label == name));
    }
    fs::write(&root, ROOT.replace("Right", "Left"))?;
    assert!(draft(&root).is_err_and(|e| e.contains("distinct names")));
    fs::write(&root, ROOT.replace("Right", "Left/2"))?;
    let (doc, _) = draft(&root)?;
    assert!(
        doc.virtual_connections()
            .0
            .iter()
            .any(|label| label.label == "@/Left%2F2/W42")
    );
    assert_connections(&doc)
}

#[test]
fn kicad_import_command_checks_ownership_and_adopts_only_complete_projects() -> Test {
    let dir = tempfile::tempdir()?;
    let file = fixture(dir.path())?;
    let mut ws = crate::Workspace::default();
    let before = serde_json::to_value(ws.new_document(false))?;
    let owner = &before["interactiveOwner"];
    let app = test::mock_builder()
        .manage(Mutex::new(ws))
        .manage(Picker(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![super::import_kicad_schematic])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let run = |id: &Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "import_kicad_schematic".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({"owner":id})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    assert!(run(owner)?.is_null());
    let pick = window.state::<Picker>();
    *pick.0.lock().map_err(|_| "picker")? = Some(file.clone());
    assert!(run(&json!("stale")).is_err());
    fs::write(&file, ROOT.replace("leaf.kicad_sch", "missing.kicad_sch"))?;
    assert!(run(owner).is_err_and(|e| e.contains("missing.kicad_sch")));
    let state = window.state::<Mutex<crate::Workspace>>();
    assert_eq!(
        serde_json::to_value(state.lock().map_err(|_| "state")?.snapshot())?,
        before
    );
    fs::write(&file, ROOT)?;
    *pick.0.lock().map_err(|_| "picker")? = Some(file);
    let loaded = run(owner)?;
    assert_ne!(loaded["documentId"], before["documentId"]);
    assert_eq!(loaded["parts"].as_array().ok_or("parts")?.len(), 5);
    assert_eq!(loaded["symbols"].as_array().ok_or("symbols")?.len(), 5);
    assert!(
        loaded["notices"][0]
            .as_str()
            .is_some_and(|s| s.contains("3 sheet instances"))
    );
    assert!(run(owner).is_err());
    Ok(())
}
