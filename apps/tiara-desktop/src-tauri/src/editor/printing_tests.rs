use super::*;
use crate::{Edit, EditorPreferences, Workspace};
use tiara_circuit::page_setup::{Orientation, Paper};
use tiara_circuit::schematic_document::{NoteKind, Point, ShapeKind};

fn page() -> PageInfo {
    EditorPreferences::read(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../../.temp/print-default-unwritten-{}.json",
            std::process::id()
        )),
    )
    .page()
}

fn editor() -> Result<Editor, String> {
    let mut editor = Editor::default();
    editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(2, 3),
    })?;
    Ok(editor)
}

fn measured(editor: &Editor, bounds: Bounds) -> Vec<PrintMeasurement> {
    let snapshot = editor.snapshot();
    snapshot
        .parts
        .iter()
        .map(|item| item.id.number())
        .chain(snapshot.wires.iter().map(|item| item.id.number()))
        .chain(snapshot.shapes.iter().map(|item| item.id.number()))
        .chain(snapshot.notes.iter().map(|item| item.id.number()))
        .map(|id| PrintMeasurement { id, bounds })
        .collect()
}

fn bounds() -> Bounds {
    Bounds {
        left: -20.0,
        top: -40.0,
        right: 1980.0,
        bottom: 960.0,
    }
}

#[test]
fn complete_content_fits_physical_margins_using_independent_shrink_only_formulas()
-> Result<(), String> {
    let mut editor = editor()?;
    editor.edit(Edit::Wire {
        from: Point::new(0, 0),
        to: Point::new(10, 0),
    })?;
    editor.edit(Edit::Shape {
        kind: ShapeKind::Rectangle,
        from: Point::new(1, 1),
        to: Point::new(5, 5),
    })?;
    editor.edit(Edit::Note {
        kind: NoteKind::Text,
        at: Point::new(9, 9),
    })?;
    let before = serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?;
    let info = editor.open_print_preview(page())?;
    let measured = measured(&editor, bounds());
    assert_eq!(measured.len(), 4);
    let layout = editor.layout_print_preview(&info.session, &info.page.setup, &measured)?;
    let width = 190.0 * 72.0 / 25.4;
    let height = 277.0 * 72.0 / 25.4;
    let scale = ((width - 24.0) / 2000.0_f32)
        .min((height - 24.0) / 1000.0)
        .min(1.0);
    assert!((layout.scale - scale).abs() < 1e-6);
    // Align the measured content center (980, 460) with the printable center.
    let expected_left = (-980.0_f32).mul_add(scale, 10.0 * 72.0 / 25.4 + width / 2.0);
    let expected_top = (-460.0_f32).mul_add(scale, 10.0 * 72.0 / 25.4 + height / 2.0);
    assert!((layout.left - expected_left).abs() < 0.0002);
    assert!((layout.top - expected_top).abs() < 0.0002);
    editor.validate_print_preview(&info.session, &layout.revision, &info.page.setup)?;
    assert_eq!(
        serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?,
        before
    );
    let tiny = measured
        .iter()
        .map(|item| PrintMeasurement {
            id: item.id,
            bounds: Bounds {
                left: 0.0,
                top: 0.0,
                right: 5.0,
                bottom: 5.0,
            },
        })
        .collect::<Vec<_>>();
    let natural = editor.layout_print_preview(&info.session, &info.page.setup, &tiny)?;
    assert!((natural.scale - 1.0).abs() < 1e-6);
    let huge = measured
        .iter()
        .map(|item| PrintMeasurement {
            id: item.id,
            bounds: Bounds {
                left: -1e6,
                top: -1e6,
                right: 1e6,
                bottom: 1e6,
            },
        })
        .collect::<Vec<_>>();
    let small = editor.layout_print_preview(&info.session, &info.page.setup, &huge)?;
    assert!(small.scale > 0.0 && small.scale < 0.01);
    assert!(
        editor
            .validate_print_preview(&info.session, &layout.revision, &info.page.setup)
            .is_err()
    );
    Ok(())
}

#[test]
fn missing_duplicate_unknown_inverted_and_nonfinite_measurements_cannot_reuse_a_ready_layout()
-> Result<(), String> {
    let mut editor = editor()?;
    let info = editor.open_print_preview(page())?;
    let valid = measured(&editor, bounds());
    let mut unknown = valid.clone();
    unknown[0].id = u32::MAX;
    let mut inverted = valid.clone();
    inverted[0].bounds.right = inverted[0].bounds.left - 1.0;
    let mut not_finite = valid.clone();
    not_finite[0].bounds.top = f32::NAN;
    let mut overflow = valid.clone();
    overflow[0].bounds.left = -f32::MAX;
    overflow[0].bounds.right = f32::MAX;
    for invalid in [
        vec![],
        vec![valid[0].clone(), valid[0].clone()],
        unknown,
        inverted,
        not_finite,
        overflow,
    ] {
        let previous = editor.layout_print_preview(&info.session, &info.page.setup, &valid)?;
        assert!(
            editor
                .layout_print_preview(&info.session, &info.page.setup, &invalid)
                .is_err()
        );
        assert!(
            editor
                .validate_print_preview(&info.session, &previous.revision, &info.page.setup)
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn print_requires_current_document_scope_page_session_and_measured_revision() -> Result<(), String>
{
    let mut editor = editor()?;
    let info = editor.open_print_preview(page())?;
    let measured = measured(&editor, bounds());
    assert!(
        editor
            .validate_print_preview(&info.session, "unmeasured", &info.page.setup)
            .is_err()
    );
    let layout = editor.layout_print_preview(&info.session, &info.page.setup, &measured)?;
    let mut other_page = info.page.setup;
    other_page.orientation = Orientation::Landscape;
    assert!(
        editor
            .validate_print_preview(&info.session, &layout.revision, &other_page)
            .is_err()
    );
    let mut other = self::editor()?;
    other.open_print_preview(page())?;
    assert!(
        other
            .validate_print_preview(&info.session, &layout.revision, &info.page.setup)
            .is_err()
    );
    editor.edit(Edit::Select { id: None })?;
    editor.validate_print_preview(&info.session, &layout.revision, &info.page.setup)?;
    editor.edit(Edit::Select {
        id: Some(measured[0].id),
    })?;
    editor.enter_macro_scope()?;
    assert!(
        editor
            .validate_print_preview(&info.session, &layout.revision, &info.page.setup)
            .is_err()
    );
    editor.leave_macro_scope()?;
    editor.edit(Edit::Place {
        kind: "C".into(),
        at: Point::new(10, 8),
    })?;
    assert!(
        editor
            .validate_print_preview(&info.session, &layout.revision, &info.page.setup)
            .is_err()
    );
    let current = editor.open_print_preview(page())?;
    assert!(
        editor
            .layout_print_preview(&info.session, &info.page.setup, &measured)
            .is_err()
    );
    editor.close_print_preview(&current.session);
    assert!(
        editor
            .layout_print_preview(&current.session, &current.page.setup, &measured)
            .is_err()
    );
    Ok(())
}

#[test]
fn page_orientation_and_no_printable_area_use_actual_page_settings() -> Result<(), String> {
    let mut editor = editor()?;
    let mut page = page();
    page.setup.paper = Paper::A3;
    page.setup.orientation = Orientation::Landscape;
    let info = editor.open_print_preview(page)?;
    let measured = measured(&editor, bounds());
    let layout = editor.layout_print_preview(&info.session, &info.page.setup, &measured)?;
    let across = (400.0 * 72.0 / 25.4 - 24.0) / 2000.0_f32;
    let down = (277.0 * 72.0 / 25.4 - 24.0) / 1000.0_f32;
    assert!((layout.scale - across.min(down).min(1.0)).abs() < 1e-6);
    let mut page = self::page();
    page.setup.margins.left = 210.0;
    let blocked = editor.open_print_preview(page)?;
    assert!(
        editor
            .layout_print_preview(&blocked.session, &blocked.page.setup, &measured)
            .unwrap_err()
            .contains("no printable area")
    );
    assert!(Editor::default().open_print_preview(self::page()).is_err());
    Ok(())
}

#[test]
fn workspace_preview_uses_tab_name_and_closes_its_session_after_tab_activation()
-> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.active_mut().edit(Edit::Place {
        kind: "V".into(),
        at: Point::new(0, 0),
    })?;
    let owner = workspace.snapshot().document_id;
    let info = workspace.open_print_preview(page())?;
    assert_eq!(info.document.name, "Noname");
    workspace.new_document(false);
    workspace.close_print_preview(&info.session);
    workspace.activate(&owner)?;
    assert!(
        workspace
            .active_mut()
            .validate_print_preview(&info.session, "old", &info.page.setup)
            .unwrap_err()
            .contains("no longer active")
    );
    Ok(())
}
