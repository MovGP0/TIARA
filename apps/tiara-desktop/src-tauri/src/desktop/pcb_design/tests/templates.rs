use super::*;
use tiara_core::pcb_design::{BoardTemplate, NetClass, Rules};

fn example() -> BoardTemplate {
    BoardTemplate {
        width: 50.8,
        height: 25.4,
        rules: Rules {
            layers: 4,
            grid: 0.1,
            clearance: 0.15,
            width: 0.23,
            classes: vec![NetClass {
                name: "Supply".into(),
                width: 0.4,
            }],
            nets: Vec::new(),
        },
        auto_place: false,
        auto_route: false,
    }
}

fn edit_rules(view: &Value, rules: &Value, resize: bool) -> Value {
    request(
        view,
        json!({"kind":"edit","edit":{"kind":"rules","rules":rules,"resize":resize}}),
    )
}

#[test]
fn pcb_session_imports_checked_templates_and_keeps_project_settings() -> Test {
    let dir = tempfile::tempdir()?;
    let schematic = dir.path().join("board.tsm");
    let input = dir.path().join("routing.tiaratemplate");
    let output = dir.path().join("reusable.tiaratemplate");
    let project = schematic.with_extension(project::EXTENSION);
    let package = dir.path().join("R_0805.kicad_mod");
    let setup = dir.path().join("settings.json");
    fs::write(&package, MODULE)?;
    macro_file::write(
        &schematic,
        &macro_file::Macro {
            circuit: crate::desktop::pcb_export::tests::pcb_project_fixture().project_document(),
            ..Default::default()
        },
    )?;
    let mut ws = Workspace::default();
    let owner = serde_json::to_value(ws.open(&schematic)?)?["interactiveOwner"].clone();
    let open = json!({"kind":"open","owner":owner});
    let choices = VecDeque::from([
        Some(input.clone()),
        Some(input.clone()),
        Some(package),
        Some(project),
        None,
        Some(output.clone()),
        Some(output.clone()),
    ]);
    let app = test::mock_builder()
        .manage(Mutex::new(ws))
        .manage(Store::new(setup.clone()))
        .manage(parts::Store::new(dir.path().join("parts")))
        .manage(ExitPending::default())
        .manage(Paths(Mutex::new(choices)))
        .invoke_handler(tauri::generate_handler![
            crate::desktop::pcb_design::pcb_design
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let invoke = ipc(&window)?;
    let wizard = invoke(open.clone())?;
    assert!(invoke(request(&wizard, json!({"kind":"saveTemplate"}))).is_err());
    fs::write(&input, b"wrong format")?;
    assert!(invoke(request(&wizard, json!({"kind":"browse"}))).is_err());
    let template = example();
    fs::write(&input, template.encode()?)?;
    let selected = invoke(request(&wizard, json!({"kind":"browse"})))?;
    assert_eq!(selected["template"]["name"], "routing.tiaratemplate");
    assert_eq!(
        selected["template"]["rules"],
        serde_json::to_value(&template.rules)?
    );
    assert_eq!(selected["template"]["autoRoute"], false);
    assert_eq!(selected["template"]["autoPlace"], false);
    assert!(selected["template"].get("path").is_none());
    let ready = invoke(request(
        &selected,
        json!({"kind":"footprint","name":"R_0805"}),
    ))?;
    fs::write(&input, b"changed")?;
    assert!(invoke(request(&ready, start())).is_err_and(|e| e.contains("changed on disk")));
    assert!(!setup.exists());
    fs::write(&input, template.encode()?)?;
    let placed = invoke(request(&ready, start()))?;
    assert_eq!(placed["layout"]["tracks"][0]["width"], template.rules.width);
    assert_eq!(placed["layout"]["rules"], selected["template"]["rules"]);
    let saved = invoke(request(&placed, json!({"kind":"save"})))?;
    let edited = history_and_recovery(&invoke, &saved, &app.state::<Store>())?;
    let changed = invoke(request(&edited, json!({"kind":"save"})))?;
    invoke(request(&changed, json!({"kind":"close"})))?;
    // On another machine the project is independent of the original template and preferences.
    fs::remove_file(input)?;
    fs::remove_file(setup)?;
    let initial = invoke(open)?;
    let mut resume = start();
    resume["project"] = json!(0);
    let reopened = invoke(request(&initial, resume))?;
    assert_eq!(reopened["layout"], edited["layout"]);
    assert_eq!(reopened["setup"]["autoRoute"], true);
    save_template(&invoke, &reopened, &output)?;
    assert!(
        app.state::<Paths>()
            .0
            .lock()
            .map_err(|_| "lock")?
            .is_empty()
    );
    Ok(())
}

fn history_and_recovery(
    invoke: &impl Fn(Value) -> Result<Value, String>,
    saved: &Value,
    store: &Store,
) -> Test<Value> {
    let mut rules = saved["layout"]["rules"].clone();
    rules["grid"] = json!(0.125);
    rules["nets"] = json!([{"net":"N00001","class":"Supply","width":null}]);
    let assigned = invoke(edit_rules(saved, &rules, false))?;
    assert_eq!(assigned["dirty"], true);
    assert_eq!(assigned["layout"]["tracks"], saved["layout"]["tracks"]);
    let undone = invoke(request(&assigned, json!({"kind":"undo"})))?;
    assert_eq!(undone["layout"], saved["layout"]);
    assert_eq!(undone["dirty"], false);
    let restored = invoke(request(&undone, json!({"kind":"redo"})))?;
    assert_eq!(restored["layout"], assigned["layout"]);
    assert!(invoke(edit_rules(&undone, &rules, true)).is_err());
    let modified = invoke(edit_rules(&restored, &rules, true))?;
    assert_eq!(modified["layout"]["tracks"][0]["width"], 0.4);
    rules["nets"][0]["width"] = json!(0.31);
    let edited = invoke(edit_rules(&modified, &rules, true))?;
    assert_eq!(edited["layout"]["tracks"][0]["width"], 0.31);
    rules["nets"][0]["net"] = json!("MISSING");
    assert!(invoke(edit_rules(&edited, &rules, true)).is_err());
    let (path, data) = store.autosave_board()?.ok_or("Missing autosave")?;
    let recovered = Session::recovered(&path, &data)?;
    assert!(recovered.setup.auto_route);
    assert_eq!(
        serde_json::to_value(recovered.view(None))?["layout"],
        edited["layout"]
    );
    Ok(edited)
}

fn save_template(
    invoke: &impl Fn(Value) -> Result<Value, String>,
    reopened: &Value,
    output: &Path,
) -> Test {
    let save = |view| request(view, json!({"kind":"saveTemplate"}));
    assert_eq!(invoke(save(reopened))?, *reopened);
    assert!(!output.exists());
    let saved = invoke(save(reopened))?;
    assert_eq!(saved["dirty"], false);
    assert_eq!(saved["layout"], reopened["layout"]);
    let decoded = BoardTemplate::decode(&fs::read(output)?)?;
    assert!(decoded.auto_place && decoded.auto_route);
    assert_eq!(decoded.rules.classes, example().rules.classes);
    assert!(decoded.rules.nets.is_empty());
    assert!((decoded.rules.grid - 0.125).abs() < 1e-10);
    assert!(!fs::read_to_string(output)?.contains("N00001"));
    fs::write(output, b"changed externally")?;
    assert!(invoke(save(&saved)).is_err_and(|e| e.contains("changed on disk")));
    assert_eq!(fs::read(output)?, b"changed externally");
    Ok(())
}

#[test]
fn version_one_supplies_front_only_defaults_and_incomplete_new_projects_are_rejected() -> Test {
    let dir = tempfile::tempdir()?;
    let session = autosave::linked(dir.path())?;
    let board = session.source.board()?;
    let layout = &session.design.as_ref().ok_or("Missing design")?.layout;
    let mut body = serde_json::to_value(layout)?;
    let current = json!({"format":"TIARA-PCB-2","schematic":"board","startup":"manual"});
    let decode =
        |index: &Value, data: &Value| project::decode(format!("{index}\n{data}").as_bytes(), board);
    for track in body["tracks"].as_array_mut().ok_or("tracks")? {
        assert_eq!(
            track.as_object_mut().ok_or("track")?.remove("layer"),
            Some(json!("front"))
        );
    }
    // Neither an absent layer nor a missing rule set is valid in a current project.
    assert!(decode(&current, &body).is_err());
    body.as_object_mut().ok_or("layout")?.remove("rules");
    let legacy = json!({"format":"TIARA-PCB-1","schematic":"board"});
    let (header, restored) = decode(&legacy, &body)?;
    assert_eq!(header.startup(), Setup::default().startup());
    assert_eq!(&restored, layout);
    let mut missing_rules = serde_json::to_value(layout)?;
    missing_rules
        .as_object_mut()
        .ok_or("layout")?
        .remove("rules");
    assert!(decode(&current, &missing_rules).is_err());
    assert!(decode(&legacy, &serde_json::to_value(layout)?).is_err());
    body["tracks"][0]["layer"] = json!("back");
    assert!(decode(&legacy, &body).is_err());
    Ok(())
}
