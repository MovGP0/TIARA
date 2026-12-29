use super::*;
use tiara_core::pcb_design::{Land, NetRule, Package, Rules};

fn contact(reference: &str, at: Point, net: Option<&str>) -> Package {
    Package {
        reference: reference.into(),
        value: String::new(),
        footprint: "Test:Contact".into(),
        fpl: None,
        graphics: Vec::new(),
        at: Some(at),
        rotation: 0,
        pads: vec![Land {
            number: "1".into(),
            at: [0.; 2],
            size: [if net.is_some() { 1. } else { 2.5 }; 2],
            angle: 0.,
            kind: "thru_hole".into(),
            shape: "circle".into(),
            drill: Some([0.5; 2]),
            radius: None,
            net: net.map(str::to_owned),
            layers: vec!["*.Cu".into()],
            stack: None,
        }],
    }
}

pub(super) fn board() -> Layout {
    Layout {
        width: 30.,
        height: 20.,
        rules: Rules {
            layers: 2,
            nets: vec![NetRule {
                net: "B".into(),
                class: None,
                width: Some(0.635),
            }],
            ..Rules::default()
        },
        parts: vec![
            contact("J1", [5., 10.], Some("A")),
            contact("J2", [25., 10.], Some("A")),
            contact("J3", [5., 4.], Some("B")),
            contact("J4", [25., 4.], Some("B")),
            contact("X1", [15., 9.85], None),
        ],
        tracks: Vec::new(),
        legends: Vec::new(),
    }
}

fn run_plan(kind: &str, engine: &str, layer: &str) -> Test {
    let dir = tempfile::tempdir()?;
    let board = board();
    let original = dir.path().join("board.tiara-pcb");
    let data = project::encode_detached("divider", &board, settings::Startup::Manual)?;
    let session = Session::recovered(&original, &data)?;
    let initial = serde_json::to_value(session.view(None))?;
    let store = Store::new(dir.path().join("settings.json"));
    *store.lock()? = Some(session);
    let app = test::mock_builder()
        .manage(Mutex::new(Workspace::default()))
        .manage(store)
        .manage(ExitPending::default())
        .invoke_handler(tauri::generate_handler![
            crate::desktop::pcb_design::pcb_design
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let invoke = ipc(&window)?;
    let plan = |view, nets| request(view, json!({"kind":kind,"layer":layer,"nets":nets}));
    let accept = |view, nets| request(view, json!({"kind":"acceptRoutes","nets":nets}));
    for bad in [json!([]), json!(["A", "A"]), json!(["missing"])] {
        assert!(invoke(plan(&initial, bad)).is_err());
    }
    let preview = invoke(plan(&initial, json!(["A", "B"])))?;
    assert_eq!(preview["layout"], initial["layout"]);
    assert_eq!(preview["canUndo"], false);
    let proposal = &preview["proposal"];
    assert_eq!(proposal["engine"], engine);
    assert_eq!(proposal["layer"], layer);
    assert_eq!(proposal["nets"], 2);
    assert_eq!(proposal["issues"], json!([]));
    assert!(
        proposal["length"]
            .as_f64()
            .is_some_and(|length| length > 40.)
    );
    assert!(invoke(accept(&initial, json!(["A"]))).is_err());
    assert!(invoke(accept(&preview, json!(["missing"]))).is_err());
    assert!(
        invoke(request(
            &preview,
            json!({"kind":"edit","edit":{"kind":"clearTracks"}})
        ))
        .is_err()
    );
    let discard = invoke(request(&preview, json!({"kind":"discardRoutes"})))?;
    assert!(discard["proposal"].is_null());
    assert_eq!(discard["layout"], initial["layout"]);
    assert_eq!(discard["canUndo"], false);
    let repeated = invoke(plan(&discard, json!(["A", "B"])))?;
    let partial = invoke(accept(&repeated, json!(["B"])))?;
    let tracks = partial["layout"]["tracks"].as_array().ok_or("No tracks")?;
    assert!(!tracks.is_empty());
    assert!(
        tracks
            .iter()
            .all(|t| t["net"] == "B" && t["layer"] == layer && t["width"] == 0.635)
    );
    let undo = invoke(request(&partial, json!({"kind":"undo"})))?;
    assert_eq!(undo["layout"], initial["layout"]);
    let redo = invoke(request(&undo, json!({"kind":"redo"})))?;
    assert_eq!(redo["layout"], partial["layout"]);
    let opposite = if layer == "front" { "back" } else { "front" };
    let more = invoke(request(
        &redo,
        json!({"kind":kind,"layer":opposite,"nets":["A"]}),
    ))?;
    let complete = invoke(accept(&more, json!(["A"])))?;
    assert_eq!(complete["issues"], json!([]));
    assert_eq!(complete["layout"]["parts"], initial["layout"]["parts"]);
    let all = complete["layout"]["tracks"].as_array().ok_or("No routes")?;
    assert!(all.starts_with(tracks));
    assert!(
        all[tracks.len()..]
            .iter()
            .all(|t| t["net"] == "A" && t["layer"] == opposite)
    );
    Ok(())
}

#[test]
fn chosen_nets_preview_discard_accept_and_undo() -> Test {
    run_plan("previewRoutes", "builtin", "front")
}

#[test]
fn external_topola_routes_both_faces_around_a_hole_with_mixed_widths() -> Test {
    if std::env::var("TIARA_TEST_TOPOLA").as_deref() == Ok("1") {
        run_plan("topola", "topola", "back")?;
    }
    Ok(())
}
