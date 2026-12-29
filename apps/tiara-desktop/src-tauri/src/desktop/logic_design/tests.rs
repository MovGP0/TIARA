use super::verified_draft;
use crate::Workspace;
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};
use tiara_core::macro_file;
use tiara_simulation::digital_solver::timing;

type Checked = Result<(), Box<dyn std::error::Error>>;

#[test]
fn ipc_creates_an_independent_editable_draft_only_on_acceptance() -> Checked {
    let mut workspace = Workspace::default();
    let before = workspace.new_document(true);
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![
            super::analyze_logic_design,
            super::create_logic_schematic
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |cmd: &str, variables: u8, expression: &str| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({"variables":variables,"expression":expression})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    let analyze = "analyze_logic_design";
    let create = "create_logic_schematic";
    let majority = "AB + AC + BC";
    let analysis = invoke(analyze, 3, majority)?;
    assert_eq!(analysis["minterms"], json!([3, 5, 6, 7]));
    assert_eq!(analysis["maxterms"], json!([0, 1, 2, 4]));
    assert_eq!(analysis["exact"], true);
    assert!(invoke(create, 3, "A + (B").is_err());
    assert!(invoke(create, 6, "A + F").is_err_and(|e| e.contains("two to five")));
    let state = app.state::<Mutex<Workspace>>();
    let unchanged = state.lock().map_err(|_| "workspace lock")?.snapshot();
    assert_eq!(unchanged.documents.len(), before.documents.len());
    assert_eq!(unchanged.document_id, before.document_id);
    let created = invoke(create, 3, majority)?;
    assert_eq!(created["modified"], true);
    assert_eq!(created["canUndo"], false);
    let mut work = state.lock().map_err(|_| "workspace lock")?;
    let active = work.snapshot();
    assert_eq!(active.documents.len(), before.documents.len() + 1);
    assert_ne!(active.document_id, before.document_id);
    assert_eq!(
        active
            .parts
            .iter()
            .filter(|part| part.kind == "AND")
            .count(),
        3
    );
    assert_eq!(
        active.parts.iter().filter(|part| part.kind == "OR").count(),
        2
    );
    assert_eq!(active.symbols.len(), active.parts.len());
    assert!(active.symbols.iter().all(|symbol| symbol.available));
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("Majority.tsm");
    work.active_mut().save(&path)?;
    let opened = work.active_mut().open(&path)?;
    assert_eq!(opened.symbols.len(), opened.parts.len());
    assert!(opened.symbols.iter().all(|symbol| symbol.available));
    let restored = work.activate(&before.document_id)?;
    drop(work);
    let draft = macro_file::read(&path)?;
    check_rows(&draft.circuit, 3, |word| word.count_ones() >= 2)?;
    assert_eq!(restored.modified, before.modified);
    assert_eq!(restored.parts, before.parts);
    assert_eq!(restored.wires, before.wires);
    Ok(())
}

fn check_rows(
    document: &tiara_circuit::schematic_document::Document,
    variables: u8,
    expected: fn(u32) -> bool,
) -> Checked {
    let rows = 1_u32 << variables;
    for ideal in [true, false] {
        let run = timing::analyze(document, &|_| None, f64::from(rows) * 1e-6, ideal)?;
        assert_eq!(run.lanes.len(), usize::from(variables) + 1);
        for (index, lane) in (0..=variables).zip(&run.lanes) {
            let name = if index == variables {
                "Fout".into()
            } else {
                char::from(b'A' + index).to_string()
            };
            assert_eq!(lane.name, name);
            let edges = &run.nets[&lane.net];
            for word in 0..rows {
                let high = if index == variables {
                    expected(word)
                } else {
                    word & (1 << (variables - 1 - index)) != 0
                };
                let sample = (u64::from(word) + 1) * 1_000_000 - 1;
                let level = edges
                    .iter()
                    .rev()
                    .find(|edge| edge.at_ps <= sample)
                    .map(|edge| edge.level);
                assert_eq!(
                    level,
                    Some(high.into()),
                    "lane {name} row {word} ideal {ideal}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn generated_timing_survives_reopen_including_constants_and_fanout() -> Checked {
    type Case = (u8, &'static str, fn(u32) -> bool);
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("Function.tsm");
    let cases: &[Case] = &[
        (2, "A + /A", |_| true),
        (2, "BB'", |_| false),
        (3, "A", |w| w & 4 != 0),
        (3, "/C", |w| w & 1 == 0),
        (3, "AB + /AC", |w| {
            if w & 4 == 0 { w & 1 != 0 } else { w & 2 != 0 }
        }),
        (5, "A ^ B ^ C ^ D ^ E", |w| w.count_ones() % 2 == 1),
    ];
    for &(variables, expression, expected) in cases {
        let circuit = verified_draft(variables, expression)?;
        check_rows(&circuit, variables, expected)?;
        macro_file::write(
            &path,
            &macro_file::Macro {
                circuit,
                ..Default::default()
            },
        )?;
        let reopened = macro_file::read(&path)?;
        check_rows(&reopened.circuit, variables, expected)?;
    }
    Ok(())
}
