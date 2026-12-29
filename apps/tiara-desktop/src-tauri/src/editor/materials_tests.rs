use super::*;
use crate::Edit;
use tiara_circuit::schematic_document::{Document, Point, Sheet};

struct ReportFile(PathBuf);

impl ReportFile {
    fn new(extension: &str) -> Result<Self, String> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        Ok(Self(folder.join(format!(
            "materials-{}-{}.{}",
            std::process::id(),
            NEXT_REPORT.fetch_add(1, Ordering::Relaxed),
            extension
        ))))
    }
}

impl Drop for ReportFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn custom_headings_follow_reopened_designs_and_invalidate_old_exports() -> Result<(), String> {
    let path = ReportFile::new("json")?;
    let mut prefs = crate::EditorPreferences::read(&path.0);
    let mut workspace = crate::Workspace::default();
    workspace.new_document(true);
    let old = workspace.open_materials();
    let pending = workspace
        .active_mut()
        .prepare_materials_export(&old.session, &old.revision)?;
    let names = ["Maker", "  ", "Lot", "Bin"].map(str::to_owned);
    prefs.set_schematic_options(crate::SchematicEditorOptions {
        bom_headings: Some(names),
        ..prefs.schematic_options()
    })?;
    workspace.configure_bom_headings(prefs.bom_headings());
    let output = ReportFile::new("txt")?;
    assert!(
        workspace
            .active_mut()
            .export_materials(&pending, Some(&output.0))
            .is_err()
    );
    assert!(!output.0.exists());
    let report = workspace.open_materials();
    assert_eq!(
        &report.grid.headers[5..],
        ["Maker", "Parameter 2", "Lot", "Bin"]
    );
    let selected = workspace.active_mut().create_materials(
        &report.session,
        ReportSettings {
            included_fields: [true, false, false, false, true, false, true],
            ..report.settings
        },
    )?;
    let export = workspace
        .active_mut()
        .prepare_materials_export(&selected.session, &selected.revision)?;
    assert!(
        export
            .bytes
            .starts_with(b"#\tQuantity\tLabel\tParameter 2\tBin\t\r\n1.\t")
    );
    let fixture = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc");
    for tab in [&mut workspace, &mut crate::Workspace::default()] {
        let reopened = crate::EditorPreferences::read(&path.0);
        tab.configure_bom_headings(reopened.bom_headings());
        tab.open(&fixture)?;
        let editor = tab.active_mut();
        let id = editor
            .sheet
            .part_called("R1")
            .ok_or("Missing resistor")?
            .number();
        editor.edit(Edit::Select { id: Some(id) })?;
        let props = editor.component_properties(id)?;
        assert_eq!(props.bom_headings, Some(reopened.bom_headings()));
        assert!(!editor.is_modified());
        assert_eq!(
            &tab.open_materials().grid.headers[5..],
            ["Maker", "Parameter 2", "Lot", "Bin"]
        );
    }
    Ok(())
}

#[test]
fn workspace_reports_keep_their_tab_name_across_rebuilds_and_export_suggestions()
-> Result<(), String> {
    let mut workspace = super::super::Workspace::default();
    let tab = workspace.new_document(true);
    let report = workspace.open_materials();
    assert_eq!(report.source_name, tab.name);
    let rebuilt = workspace
        .active_mut()
        .create_materials(&report.session, report.settings)?;
    assert_eq!(rebuilt.source_name, tab.name);
    assert_eq!(
        workspace
            .active_mut()
            .prepare_materials_export(&rebuilt.session, &rebuilt.revision)?
            .suggested_name,
        format!("{}-materials.txt", tab.name)
    );
    Ok(())
}

#[test]
fn initial_report_and_grouped_export_use_actual_parts_without_editing_the_circuit()
-> Result<(), String> {
    let path = ReportFile::new("txt")?;
    let mut editor = Editor::default();
    editor.example();
    let before = serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?;
    let report = editor.open_materials();
    assert_eq!(report.settings.order_by, OrderBy::Value);
    assert_eq!(report.settings.included_fields, [true; 7]);
    assert_eq!(report.grid.rows.len(), 2);
    assert!(report.can_export && report.error.is_none());
    let report = editor.create_materials(
        &report.session,
        ReportSettings {
            single_component_per_line: false,
            included_fields: [false, true, false, false, false, false, false],
            ..report.settings
        },
    )?;
    assert_eq!(report.grid.headers, ["#", "Quantity", "Value"]);
    assert_eq!(report.grid.rows, [vec!["1", "2", "1k"]]);
    let prepared = editor.prepare_materials_export(&report.session, &report.revision)?;
    editor.export_materials(&prepared, Some(&path.0))?;
    assert_eq!(
        std::fs::read(&path.0).map_err(|error| error.to_string())?,
        b"#\tQuantity\tValue\t\r\n1.\t2\t1k\r\n"
    );
    assert_eq!(
        serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?,
        before
    );
    assert!(editor.path.is_none());
    Ok(())
}

#[test]
fn empty_and_unsupported_reports_keep_output_disabled_without_partial_rows() -> Result<(), String> {
    let mut editor = Editor::default();
    let empty = editor.open_materials();
    assert!(!empty.can_export && empty.error.is_none());
    assert!(
        editor
            .prepare_materials_export(&empty.session, &empty.revision)
            .is_err()
    );
    editor.example();
    editor.sheet.place("Unknown", Point::new(1, 1));
    let unsupported = editor.open_materials();
    assert!(!unsupported.can_export && unsupported.grid.rows.is_empty());
    assert!(
        unsupported
            .error
            .ok_or("Missing class refusal")?
            .contains("Unknown1")
    );
    editor.example();
    let id = editor.sheet.document().parts()[1].id.number();
    let mut json =
        serde_json::to_value(editor.sheet.document()).map_err(|error| error.to_string())?;
    json["native_classes"] = serde_json::json!([[id, 0x020a]]);
    let document: Document = serde_json::from_value(json).map_err(|error| error.to_string())?;
    editor.sheet = Sheet::holding(document);
    let native = editor.open_materials();
    assert!(!native.can_export && native.grid.rows.is_empty());
    assert!(
        native
            .error
            .ok_or("Missing native refusal")?
            .contains("native Bill of Materials metadata")
    );
    Ok(())
}

#[test]
fn changed_sources_scopes_or_other_identical_documents_cannot_export_a_pending_report()
-> Result<(), String> {
    let path = ReportFile::new("txt")?;
    std::fs::write(&path.0, "Keep this file").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    editor.example();
    let report = editor.open_materials();
    let prepared = editor.prepare_materials_export(&report.session, &report.revision)?;
    let mut other = Editor::default();
    other.example();
    other.open_materials();
    assert!(other.export_materials(&prepared, Some(&path.0)).is_err());
    editor.edit(Edit::SelectAll {})?;
    editor.validate_materials_output(&report.session, &report.revision)?;
    editor.edit(Edit::Move { dx: 1, dy: 0 })?;
    assert!(
        editor
            .create_materials(&report.session, report.settings)
            .is_err()
    );
    assert!(editor.export_materials(&prepared, Some(&path.0)).is_err());
    assert_eq!(editor.export_materials(&prepared, None)?, None);
    editor.example();
    let report = editor.open_materials();
    let prepared = editor.prepare_materials_export(&report.session, &report.revision)?;
    editor.edit(Edit::SelectAll {})?;
    editor.enter_macro_scope()?;
    assert!(editor.export_materials(&prepared, Some(&path.0)).is_err());
    assert_eq!(
        std::fs::read_to_string(&path.0).map_err(|error| error.to_string())?,
        "Keep this file"
    );
    Ok(())
}

#[test]
fn recreated_reports_closed_sessions_and_file_errors_preserve_existing_files() -> Result<(), String>
{
    let path = ReportFile::new("txt")?;
    std::fs::write(&path.0, "Keep this file").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    editor.example();
    let report = editor.open_materials();
    let prepared = editor.prepare_materials_export(&report.session, &report.revision)?;
    let next = editor.create_materials(&report.session, report.settings)?;
    assert!(editor.export_materials(&prepared, Some(&path.0)).is_err());
    let prepared = editor.prepare_materials_export(&next.session, &next.revision)?;
    assert!(
        editor
            .export_materials(&prepared, Some(&path.0.with_extension("tsm")))
            .is_err()
    );
    assert!(
        editor
            .export_materials(&prepared, Some(&path.0.join("blocked.txt")))
            .is_err()
    );
    editor.close_materials("another-session");
    editor.validate_materials_output(&next.session, &next.revision)?;
    editor.close_materials(&next.session);
    assert!(editor.export_materials(&prepared, Some(&path.0)).is_err());
    assert_eq!(
        std::fs::read_to_string(&path.0).map_err(|error| error.to_string())?,
        "Keep this file"
    );
    Ok(())
}

#[test]
fn macro_report_uses_only_the_active_scope_and_settings_reject_unknown_input() -> Result<(), String>
{
    let mut editor = Editor::default();
    editor.example();
    let resistor = editor.sheet.document().parts()[1].id;
    editor.sheet.select(resistor, false);
    editor.enter_macro_scope()?;
    let report = editor.open_materials();
    assert_eq!(report.grid.rows.len(), 1);
    assert_eq!(report.grid.rows[0][2], "R1");
    let mut json = serde_json::to_value(report.settings).map_err(|error| error.to_string())?;
    json["includedFields"] = serde_json::json!([true, true, true, true, true, true]);
    assert!(serde_json::from_value::<ReportSettings>(json.clone()).is_err());
    json["includedFields"] = serde_json::json!([true, true, true, true, true, true, true]);
    json["inventedOption"] = true.into();
    assert!(serde_json::from_value::<ReportSettings>(json).is_err());
    Ok(())
}

#[test]
fn report_export_cannot_replace_an_open_circuit_in_another_tab() -> Result<(), String> {
    let circuit = ReportFile::new("tsm")?;
    let mut workspace = super::super::Workspace::default();
    workspace.active_mut().save(&circuit.0)?;
    let bytes = std::fs::read(&circuit.0).map_err(|error| error.to_string())?;
    workspace.new_document(true);
    let report = workspace.active_mut().open_materials();
    let prepared = workspace
        .active_mut()
        .prepare_materials_export(&report.session, &report.revision)?;
    assert!(
        workspace
            .export_materials(&prepared, Some(&circuit.0))
            .unwrap_err()
            .contains("open circuit")
    );
    assert_eq!(
        std::fs::read(&circuit.0).map_err(|error| error.to_string())?,
        bytes
    );
    Ok(())
}
