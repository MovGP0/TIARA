use super::*;
use crate::Edit;

fn open(workspace: &mut Workspace) -> ExplorerInfo {
    workspace
        .component_explorer(ExplorerAction::Open {})
        .unwrap()
        .info
        .unwrap()
}

fn place(workspace: &mut Workspace, kind: &str, at: Point) {
    workspace
        .active_mut()
        .edit(Edit::Place {
            kind: kind.into(),
            at,
        })
        .unwrap();
}

#[test]
fn tree_preserves_open_circuit_and_part_order_and_uses_scoped_node_identities() {
    let mut workspace = Workspace::default();
    place(&mut workspace, "R", Point::new(2, 3));
    place(&mut workspace, "C", Point::new(20, 3));
    workspace.new_document(false);
    place(&mut workspace, "L", Point::new(10, 10));
    let info = open(&mut workspace);
    assert_eq!(info.rows.len(), 5);
    assert_eq!(
        info.rows
            .iter()
            .map(|row| row.label.as_str())
            .collect::<Vec<_>>(),
        ["Noname", "R1 (R)", "C1 (C)", "Noname1", "L1 (L)"]
    );
    assert!(info.rows[0].parent.is_none());
    assert_eq!(
        info.rows[1].parent.as_deref(),
        Some(info.rows[0].identity.as_str())
    );
    assert_eq!(
        info.rows[4].parent.as_deref(),
        Some(info.rows[3].identity.as_str())
    );
    assert_ne!(info.rows[1].identity, info.rows[4].identity);
    assert_eq!(info.query, "<Search>");
}

#[test]
fn choosing_another_circuits_part_activates_it_and_replaces_selection_without_editing_either_sheet()
{
    let mut workspace = Workspace::default();
    place(&mut workspace, "R", Point::new(2, 3));
    let first = workspace.snapshot().document_id;
    workspace.new_document(false);
    place(&mut workspace, "C", Point::new(20, 3));
    workspace.active_mut().edit(Edit::SelectAll {}).unwrap();
    let second = workspace.snapshot().document_id;
    let before_first = workspace.open[0].editor.sheet.project_document();
    let before_second = workspace.open[1].editor.sheet.project_document();
    let info = open(&mut workspace);
    let reply = workspace
        .component_explorer(ExplorerAction::Select {
            session: info.session.clone(),
            node: info.rows[1].node.clone(),
        })
        .unwrap();
    let selected = reply.document.unwrap();
    assert_eq!(selected.document_id, first);
    assert_eq!(selected.selected, [1]);
    assert_eq!(reply.reveal, Some(Point::new(2, 3)));
    assert!(
        workspace.open[0]
            .editor
            .sheet
            .project_document()
            .same_contents(&before_first)
    );
    assert!(
        workspace.open[1]
            .editor
            .sheet
            .project_document()
            .same_contents(&before_second)
    );
    assert_eq!(workspace.open[1].editor.snapshot().selected, [1]);
    assert_eq!(workspace.snapshot().documents[1].id, second);
    assert_eq!(
        reply.info.unwrap().selected.as_deref(),
        Some(info.rows[1].identity.as_str())
    );
}

#[test]
fn choosing_an_inactive_root_clears_only_the_current_selection_without_page_activation() {
    let mut workspace = Workspace::default();
    place(&mut workspace, "R", Point::new(2, 3));
    workspace.new_document(false);
    place(&mut workspace, "C", Point::new(20, 3));
    workspace.active_mut().edit(Edit::SelectAll {}).unwrap();
    let active = workspace.snapshot().document_id;
    let info = open(&mut workspace);
    let reply = workspace
        .component_explorer(ExplorerAction::Select {
            session: info.session,
            node: info.rows[0].node.clone(),
        })
        .unwrap();
    assert_eq!(reply.document.unwrap().document_id, active);
    assert!(workspace.snapshot().selected.is_empty());
    assert!(reply.reveal.is_none());
}

#[test]
fn changed_sources_replaced_views_and_unknown_nodes_are_refused_before_selection_changes() {
    let mut workspace = Workspace::default();
    place(&mut workspace, "R", Point::new(2, 3));
    let info = open(&mut workspace);
    workspace
        .active_mut()
        .edit(Edit::Value {
            id: 1,
            value: "2k".into(),
        })
        .unwrap();
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    assert!(
        workspace
            .component_explorer(ExplorerAction::Select {
                session: info.session.clone(),
                node: info.rows[1].node.clone()
            })
            .unwrap_err()
            .contains("Refresh")
    );
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
    let current = workspace
        .component_explorer(ExplorerAction::Refresh {
            session: info.session.clone(),
        })
        .unwrap()
        .info
        .unwrap();
    assert!(
        workspace
            .component_explorer(ExplorerAction::Select {
                session: info.session,
                node: info.rows[1].node.clone()
            })
            .is_err()
    );
    assert!(
        workspace
            .component_explorer(ExplorerAction::Select {
                session: current.session,
                node: info.rows[1].node.clone()
            })
            .is_err()
    );
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
}

#[test]
fn macro_scope_changes_cannot_retarget_a_reused_part_number() {
    let mut workspace = Workspace::default();
    place(&mut workspace, "R", Point::new(2, 3));
    let mut child = tiara_circuit::schematic_document::Sheet::default();
    child.place("C", Point::new(50, 60));
    let editor = workspace.active_mut();
    let instance = editor.sheet.place("Macro", Point::new(30, 30));
    assert!(
        editor
            .sheet
            .set_macro_body(instance, child.project_document())
    );
    let info = open(&mut workspace);
    workspace.active_mut().sheet.select(instance, false);
    workspace.active_mut().enter_macro_scope().unwrap();
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    assert!(
        workspace
            .component_explorer(ExplorerAction::Select {
                session: info.session.clone(),
                node: info.rows[1].node.clone()
            })
            .is_err()
    );
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
    let current = workspace
        .component_explorer(ExplorerAction::Refresh {
            session: info.session,
        })
        .unwrap()
        .info
        .unwrap();
    assert_eq!(current.rows.len(), 2);
    assert_eq!(current.rows[1].label, "C1 (C)");
    assert_ne!(current.rows[1].identity, info.rows[1].identity);
}

#[cfg(windows)]
#[test]
fn live_search_selects_prefix_matches_and_f3_falls_back_to_root_then_resumes() {
    let mut workspace = Workspace::default();
    place(&mut workspace, "R", Point::new(2, 3));
    place(&mut workspace, "R", Point::new(20, 3));
    let info = open(&mut workspace);
    for (next, selected) in [
        (false, vec![1]),
        (true, vec![2]),
        (true, vec![]),
        (true, vec![1]),
    ] {
        let reply = workspace
            .component_explorer(ExplorerAction::Search {
                session: info.session.clone(),
                query: "r".into(),
                next,
            })
            .unwrap();
        assert_eq!(reply.document.unwrap().selected, selected);
    }
    let reply = workspace
        .component_explorer(ExplorerAction::Search {
            session: info.session,
            query: " \t".into(),
            next: false,
        })
        .unwrap();
    assert!(reply.document.is_none());
    assert_eq!(workspace.snapshot().selected, [1]);
}

#[test]
fn close_frees_the_view_and_foreign_sessions_cannot_clear_selection() {
    let mut workspace = Workspace::default();
    place(&mut workspace, "R", Point::new(2, 3));
    workspace.active_mut().edit(Edit::SelectAll {}).unwrap();
    let info = open(&mut workspace);
    let mut other = Workspace::default();
    let foreign = open(&mut other);
    assert_ne!(info.session, foreign.session);
    assert!(
        workspace
            .component_explorer(ExplorerAction::Close {
                session: foreign.session
            })
            .is_err()
    );
    assert_eq!(workspace.snapshot().selected, [1]);
    assert!(
        workspace
            .component_explorer(ExplorerAction::Close {
                session: info.session.clone()
            })
            .unwrap()
            .info
            .is_none()
    );
    assert!(
        workspace
            .component_explorer(ExplorerAction::Select {
                session: info.session,
                node: info.rows[1].node.clone()
            })
            .is_err()
    );
}

#[test]
fn selection_only_refresh_keeps_node_tokens_but_renamed_or_removed_circuits_do_not() {
    let mut workspace = Workspace::default();
    place(&mut workspace, "R", Point::new(2, 3));
    let info = open(&mut workspace);
    workspace
        .component_explorer(ExplorerAction::Select {
            session: info.session.clone(),
            node: info.rows[1].node.clone(),
        })
        .unwrap();
    let refreshed = workspace
        .component_explorer(ExplorerAction::Refresh {
            session: info.session.clone(),
        })
        .unwrap()
        .info
        .unwrap();
    assert_eq!(refreshed.session, info.session);
    assert_eq!(refreshed.rows[1].node, info.rows[1].node);
    workspace.open[0].unnamed = "Renamed circuit".into();
    let renamed = workspace
        .component_explorer(ExplorerAction::Refresh {
            session: info.session,
        })
        .unwrap()
        .info
        .unwrap();
    assert_ne!(renamed.session, refreshed.session);
    assert_eq!(renamed.rows[0].label, "Renamed circuit");
    workspace.new_document(false);
    place(&mut workspace, "C", Point::new(20, 3));
    workspace.open.remove(0);
    workspace.active = 0;
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    assert!(
        workspace
            .component_explorer(ExplorerAction::Select {
                session: renamed.session,
                node: renamed.rows[1].node.clone()
            })
            .is_err()
    );
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
}

#[test]
fn properties_activate_and_select_the_target_before_opening_its_real_editor_session() {
    let mut workspace = Workspace::default();
    place(&mut workspace, "R", Point::new(2, 3));
    let owner = workspace.snapshot().document_id;
    workspace.new_document(false);
    place(&mut workspace, "C", Point::new(20, 3));
    let other = serde_json::to_value(workspace.snapshot()).unwrap();
    let info = open(&mut workspace);
    let reply = workspace
        .component_explorer(ExplorerAction::Properties {
            session: info.session,
            node: info.rows[1].node.clone(),
        })
        .unwrap();
    assert_eq!(reply.document.unwrap().document_id, owner);
    let properties = reply.properties.unwrap();
    assert_eq!(properties.part.label, "R1");
    workspace
        .active_mut()
        .apply_component_properties(&properties.session, "RX1".into(), "2k".into())
        .unwrap();
    assert_eq!(workspace.snapshot().parts[0].label, "RX1");
    assert_eq!(
        serde_json::to_value(workspace.open[1].editor.snapshot()).unwrap()["parts"],
        other["parts"]
    );
}

#[test]
fn locked_properties_refusal_does_not_activate_a_different_circuit_or_clear_selection() {
    let mut workspace = Workspace::default();
    place(&mut workspace, "R", Point::new(2, 3));
    workspace.active_mut().edit(Edit::SelectAll {}).unwrap();
    workspace
        .active_mut()
        .edit(Edit::Lock { locked: true })
        .unwrap();
    workspace.new_document(false);
    place(&mut workspace, "C", Point::new(20, 3));
    workspace.active_mut().edit(Edit::SelectAll {}).unwrap();
    let info = open(&mut workspace);
    assert!(!info.rows[1].properties_available);
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    assert!(
        workspace
            .component_explorer(ExplorerAction::Properties {
                session: info.session,
                node: info.rows[1].node.clone()
            })
            .unwrap_err()
            .contains("unlocked")
    );
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
}

#[test]
fn native_parts_are_projected_without_touching_the_source_file_or_save_checkpoint() {
    let sequence = crate::editor::NEXT_DOCUMENT.fetch_add(1, Ordering::Relaxed);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.temp")
        .join(format!(
            "explorer-native-{}-{sequence}.tsc",
            std::process::id()
        ));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut sheet = tiara_circuit::schematic_document::Sheet::default();
    sheet.place("R", Point::new(13, 17));
    tiara_circuit::schematic_file::write(&path, &mut sheet).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let mut workspace = Workspace::default();
    workspace.open(&path).unwrap();
    let info = open(&mut workspace);
    let row = info.rows.iter().find(|row| row.part.is_some()).unwrap();
    let reply = workspace
        .component_explorer(ExplorerAction::Select {
            session: info.session,
            node: row.node.clone(),
        })
        .unwrap();
    assert_eq!(reply.reveal, Some(Point::new(13, 17)));
    assert!(!reply.document.unwrap().modified);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn malformed_requests_do_not_supply_raw_page_or_object_mutation_access() {
    for value in [
        serde_json::json!({"type":"open","owner":"forged"}),
        serde_json::json!({"type":"select","session":"x","node":"x","part":1}),
        serde_json::json!({"type":"search","session":"x","query":"r","next":true,"index":99}),
        serde_json::json!({"type":"activate","owner":"forged"}),
    ] {
        assert!(serde_json::from_value::<ExplorerAction>(value).is_err());
    }
}
