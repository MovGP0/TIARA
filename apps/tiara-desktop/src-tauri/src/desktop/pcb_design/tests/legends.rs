use super::*;
use settings::Startup;

fn text(view: &Value, index: Option<usize>, value: &str, layer: &str) -> Value {
    request(
        view,
        json!({
            "kind":"edit", "edit":{"kind":"legend","index":index,"legend":{
                "text":value,"at":[8.125,3.75],"height":1.5,"rotation":33,
                "layer":layer,"mirrored":layer.starts_with("back")
            }}
        }),
    )
}

#[test]
fn legend_edits_follow_history_save_recovery_and_export() -> Test {
    let dir = tempfile::tempdir()?;
    let original = dir.path().join("board.tiara-pcb");
    let saved = dir.path().join("rev-a.tiara-pcb");
    let kicad = dir.path().join("rev-a.kicad_pcb");
    let board = routing::board();
    let input = project::encode_detached("divider", &board, Startup::Manual)?;
    assert!(input.starts_with(br#"{"format":"TIARA-PCB-2""#));
    let session = Session::recovered(&original, &input)?;
    let initial = serde_json::to_value(session.view(None))?;
    let store = Store::new(dir.path().join("settings.json"));
    *store.lock()? = Some(session);
    let app = test::mock_builder()
        .manage(Mutex::new(Workspace::default()))
        .manage(store)
        .manage(ExitPending::default())
        .manage(Paths(Mutex::new(VecDeque::from([
            Some(saved.clone()),
            Some(kicad.clone()),
        ]))))
        .invoke_handler(tauri::generate_handler![
            crate::desktop::pcb_design::pcb_design
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let invoke = ipc(&window)?;
    let action = |view, kind| invoke(request(view, json!({"kind":kind})));
    let first = invoke(text(&initial, None, "REV A", "frontSilk"))?;
    assert!(invoke(text(&initial, None, "stale", "frontSilk")).is_err());
    assert!(invoke(text(&first, Some(0), "  ", "backAssembly")).is_err());
    let second = invoke(text(&first, None, "Ω", "backAssembly"))?;
    let checkpoint = action(&second, "save")?;
    assert_eq!(checkpoint["dirty"], false);
    let bytes = fs::read(&saved)?;
    assert!(bytes.starts_with(br#"{"format":"TIARA-PCB-3""#));
    let (_, restored) = project::recover(&bytes)?;
    assert_eq!(serde_json::to_value(restored)?, second["layout"]);
    let changed = invoke(text(&checkpoint, Some(1), "Inspect", "frontAssembly"))?;
    assert_eq!(changed["dirty"], true);
    let autosave = app.state::<Store>().autosave_board()?.ok_or("autosave")?;
    assert_eq!(autosave.0, saved);
    let (_, recovered) = project::recover(&autosave.1)?;
    assert_eq!(serde_json::to_value(recovered)?, changed["layout"]);
    let undo = action(&changed, "undo")?;
    assert_eq!(undo["layout"], checkpoint["layout"]);
    assert_eq!(undo["dirty"], false);
    let redo = action(&undo, "redo")?;
    assert_eq!(redo["layout"], changed["layout"]);
    let removed = invoke(request(
        &redo,
        json!({"kind":"edit","edit":{"kind":"removeLegend","index":1}}),
    ))?;
    assert_eq!(removed["layout"], first["layout"]);
    let exported = action(&removed, "export")?;
    assert_eq!(exported["dirty"], true);
    let output = fs::read_to_string(kicad)?;
    assert!(output.contains("REV A") && !output.contains("Inspect"));
    assert_eq!(fs::read(saved)?, bytes);
    assert_eq!(exported["layout"]["parts"], initial["layout"]["parts"]);
    assert_eq!(exported["layout"]["tracks"], initial["layout"]["tracks"]);
    Ok(())
}

#[test]
fn reject_missing_or_downgraded_artwork() -> Test {
    let mut board = routing::board();
    let edit: Edit =
        serde_json::from_value(text(&json!({}), None, "REV A", "backSilk")["edit"].clone())?;
    board.apply(&edit)?;
    let bytes = project::encode_detached("divider", &board, Startup::Manual)?;
    let data = String::from_utf8(bytes)?;
    assert!(project::recover(data.replace("TIARA-PCB-3", "TIARA-PCB-2").as_bytes()).is_err());
    let (header, _) = data.split_once('\n').ok_or("no header")?;
    board.legends.clear();
    let missing = format!("{header}\n{}", serde_json::to_string(&board)?);
    assert!(project::recover(missing.as_bytes()).is_err());
    Ok(())
}
