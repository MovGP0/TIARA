use super::*;
use crate::Edit;
use tiara_circuit::schematic_document::Point;

struct InventoryFile(PathBuf);

impl InventoryFile {
    fn new(extension: &str) -> Result<Self, String> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        Ok(Self(folder.join(format!(
            "finder-{}-{}.{}",
            std::process::id(),
            NEXT_SESSION.fetch_add(1, Ordering::Relaxed),
            extension
        ))))
    }
}

impl Drop for InventoryFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn search(
    editor: &mut Editor,
    query: &str,
    library: &ComponentLibrary,
) -> Result<FinderInfo, String> {
    let info = editor.open_finder(library)?;
    editor.change_finder_input(&info.session, query.into(), Some(MatchPosition::Anywhere))?;
    editor.search_finder(&info.session, library)
}

#[test]
fn stock_search_insert_and_query_history_preserve_the_sheet_and_checkpoint() -> Result<(), String> {
    let library = ComponentLibrary::default();
    let mut editor = Editor::default();
    let before = serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?;
    let info = search(&mut editor, "resistor", &library)?;
    assert_eq!(info.total, 1);
    assert!(info.can_insert);
    assert_eq!(info.history, ["resistor"]);
    let choice = editor.insert_finder(&info.session, &info.revision, &library)?;
    assert_eq!(choice.tool, "R");
    assert_eq!(choice.document_id, editor.snapshot().document_id);
    editor.close_finder(&info.session);
    let reopened = editor.open_finder(&library)?;
    assert_eq!(reopened.query, "resistor");
    assert_eq!(reopened.history, ["resistor"]);
    assert_eq!(reopened.total, 0);
    assert!(!reopened.can_insert);
    let again = editor.search_finder(&reopened.session, &library)?;
    assert_eq!(again.history.len(), 1);
    assert_eq!(
        serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?,
        before
    );
    Ok(())
}

#[test]
fn query_changes_missing_results_and_stale_selection_never_transfer_a_component()
-> Result<(), String> {
    let library = ComponentLibrary::default();
    let mut editor = Editor::default();
    let first = search(&mut editor, "resistor", &library)?;
    assert!(
        editor
            .select_finder(
                &first.session,
                &first.revision,
                FinderSelection::Select { id: u32::MAX },
                &library
            )
            .is_err()
    );
    let input =
        editor.change_finder_input(&first.session, "missing".into(), Some(MatchPosition::Start))?;
    assert!(!input.searched && input.total == 0 && !input.can_insert);
    assert!(
        editor
            .insert_finder(&first.session, &first.revision, &library)
            .is_err()
    );
    let empty = editor.search_finder(&input.session, &library)?;
    assert!(empty.searched && empty.total == 0 && !empty.can_insert);
    assert_eq!(empty.history, ["resistor"]);
    assert!(
        editor
            .insert_finder(&empty.session, &empty.revision, &library)
            .is_err()
    );
    Ok(())
}

#[test]
fn typeahead_and_keyboard_selection_use_the_shared_match_state() -> Result<(), String> {
    let library = ComponentLibrary::default();
    let mut editor = Editor::default();
    let info = search(&mut editor, "r", &library)?;
    let next = editor.select_finder(
        &info.session,
        &info.revision,
        FinderSelection::Last,
        &library,
    )?;
    assert_eq!(next.selected_index, Some(next.total - 1));
    let keyed = editor.finder_key(&info.session, &info.revision, 'R', 10, &library)?;
    assert_eq!(
        keyed
            .entries
            .iter()
            .find(|row| Some(row.component_id) == keyed.selected)
            .ok_or("Selected result")?
            .name,
        "Resistor"
    );
    let first = editor.select_finder(
        &info.session,
        &info.revision,
        FinderSelection::First,
        &library,
    )?;
    let stepped = editor.select_finder(
        &info.session,
        &info.revision,
        FinderSelection::Step { delta: -1 },
        &library,
    )?;
    assert_eq!(stepped.selected, first.selected);
    assert!(
        editor
            .select_finder(
                &info.session,
                &info.revision,
                FinderSelection::Step { delta: i32::MAX },
                &library
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn native_registry_modes_and_replaced_scopes_are_guarded() -> Result<(), String> {
    let library = ComponentLibrary::default();
    let mut editor = Editor {
        native_file: true,
        ..Editor::default()
    };
    let diode = search(&mut editor, "diode", &library)?;
    assert!(!diode.can_insert && diode.reason.is_some());
    assert!(
        editor
            .insert_finder(&diode.session, &diode.revision, &library)
            .is_err()
    );
    editor.native_file = false;
    let info = search(&mut editor, "resistor", &library)?;
    editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(0, 0),
    })?;
    assert!(
        editor
            .insert_finder(&info.session, &info.revision, &library)
            .is_err()
    );
    let info = search(&mut editor, "resistor", &library)?;
    editor.enter_macro_scope()?;
    assert!(
        editor
            .insert_finder(&info.session, &info.revision, &library)
            .is_err()
    );
    Ok(())
}

#[test]
fn inventory_save_covers_all_parts_and_guards_cancel_errors_other_owners_and_closed_sessions()
-> Result<(), String> {
    let file = InventoryFile::new("txt")?;
    let library = ComponentLibrary::default();
    let mut editor = Editor::default();
    let info = search(&mut editor, "resistor", &library)?;
    let prepared = editor.prepare_finder_export(&info.session)?;
    assert_eq!(editor.export_finder(&prepared, None)?, None);
    editor.export_finder(&prepared, Some(&file.0))?;
    let written = std::fs::read_to_string(&file.0).map_err(|error| error.to_string())?;
    assert!(written.contains("Capacitor\tBasic"));
    assert!(written.contains("Current source\tBasic"));
    assert!(written.contains("Diode\tBasic"));
    assert!(written.contains("Impedance meter\tInstruments"));
    assert!(written.contains("Oscilloscope\tInstruments"));
    assert!(written.contains("Supply rail\tPower"));
    assert!(written.contains("Protective earth\tGround"));
    assert!(written.contains("Ground\tGround"));
    assert!(written.ends_with("#Total number of components: 33\r\n"));
    assert!(
        editor
            .export_finder(&prepared, Some(&file.0.with_extension("tsm")))
            .is_err()
    );
    assert!(
        editor
            .export_finder(&prepared, Some(&file.0.join("bad.txt")))
            .is_err()
    );
    let mut other = Editor::default();
    other.open_finder(&library)?;
    assert!(other.export_finder(&prepared, Some(&file.0)).is_err());
    editor.close_finder(&info.session);
    assert!(editor.export_finder(&prepared, Some(&file.0)).is_err());
    assert_eq!(
        std::fs::read_to_string(&file.0).map_err(|error| error.to_string())?,
        written
    );
    Ok(())
}

#[test]
fn inventory_save_cannot_replace_an_open_circuit() -> Result<(), String> {
    let file = InventoryFile::new("tsm")?;
    let library = ComponentLibrary::default();
    let mut workspace = super::super::Workspace::default();
    workspace.active_mut().save(&file.0)?;
    let bytes = std::fs::read(&file.0).map_err(|error| error.to_string())?;
    workspace.new_document(false);
    let info = workspace.active_mut().open_finder(&library)?;
    let prepared = workspace
        .active_mut()
        .prepare_finder_export(&info.session)?;
    assert!(
        workspace
            .export_finder(&prepared, Some(&file.0))
            .unwrap_err()
            .contains("open circuit")
    );
    assert_eq!(
        std::fs::read(&file.0).map_err(|error| error.to_string())?,
        bytes
    );
    Ok(())
}
