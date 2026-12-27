use super::*;
use tiara_core::diagram_persistence::tdr::{AxisEdit, PresentationEdit, Record};

const SYSTEM_WINDOW: u32 = 0x8000_0005;
const EXTRA_STYLE: u32 = 0x4000_0000;

#[test]
fn overlay_grid_rebinds_one_slot_without_moving_the_curves() -> TestResult {
    let bytes = diagrams::annotated()?;
    let file = write_archive(&bytes)?;
    let mut workspace = Workspace::default();
    let run = open(&mut workspace, &file.0)?
        .result
        .ok_or("Missing overlay")?;
    let plots = &run.archive.as_ref().ok_or("Missing plots")?.plots;
    assert_eq!(plots.len(), 3);
    let mut pairs = plots[0].grid_axes.clone();
    assert_eq!(pairs.len(), 3);
    let target = &plots[2].axes;
    pairs[1] = [target.x_axis, target.y_axis.ok_or("Missing target Y")?];
    assert_ne!(pairs, plots[0].grid_axes);
    let editor = workspace.active_mut();
    let stale = editor.prepare_result_archive_save(&run.id)?;
    assert!(editor.stage_result_archive_grid("stale", 2, 1).is_err());
    assert!(editor.stage_result_archive_grid(&run.id, 3, 0).is_err());
    assert!(editor.stage_result_archive_grid(&run.id, 2, 3).is_err());
    let result = editor
        .stage_result_archive_grid(&run.id, 2, 1)?
        .result
        .ok_or("Missing staged grid")?;
    let changed = result.archive.ok_or("Missing staged plots")?;
    assert_eq!(changed.plots[0].grid_axes, pairs);
    assert!(changed.plots[2].grid_axes.is_empty());
    let pending = editor.prepare_result_archive_save(&run.id)?;
    assert!(
        workspace
            .finish_result_archive_save(&stale, &file.0)
            .is_err()
    );
    assert_eq!(fs::read(&file.0)?, bytes);
    workspace.finish_result_archive_save(&pending, &file.0)?;
    let reopened = open(&mut Workspace::default(), &file.0)?
        .result
        .ok_or("Missing saved grid")?;
    let saved = reopened.archive.ok_or("Missing saved plots")?;
    assert_eq!(saved.plots[0].grid_axes, pairs);
    assert_eq!(saved.plots.len(), plots.len());
    let original = tdr::decode(&bytes)?;
    let after = tdr::decode(&saved.bytes)?;
    assert_eq!(original.chart_pages()?, after.chart_pages()?);
    let unchanged = |o: &&Object<'_>| !matches!(o.kind, ObjectKind::Grid { .. });
    assert!(
        original
            .objects
            .iter()
            .filter(unchanged)
            .eq(after.objects.iter().filter(unchanged))
    );
    Ok(())
}

fn comparison_with_native_styles() -> std::io::Result<Vec<u8>> {
    let bytes = diagrams::comparison()?;
    let mut archive = tdr::decode(&bytes)?;
    archive.objects.push(Object {
        kind: ObjectKind::Opaque,
        records: vec![Record {
            tag: 0x0488,
            revision: 0x28,
            payload: b"Unrelated extension",
        }],
    });
    let axis = &archive.chart_pages()?[1].coordinates[0].axes[0];
    let font = ChartFont {
        color: SYSTEM_WINDOW,
        style_flags: EXTRA_STYLE,
        ..axis.formatting.caption_font
    };
    tdr::encode_edited(
        &archive,
        &[PresentationEdit::Axis {
            id: axis.id,
            edit: AxisEdit {
                caption_font: Some(font),
                ..AxisEdit::default()
            },
        }],
    )
}

fn layout(
    x: &AxisPresentation,
    groups: &[&[usize]],
) -> Result<Vec<ArchiveLayout>, serde_json::Error> {
    let rows = groups
        .iter()
        .enumerate()
        .map(|(index, indexes)| {
            serde_json::json!({
                "indexes": indexes,
                "x": x,
                "y": computed_axis(&format!("Row {index}"), [-1.0, 1.0], false),
                "unzoomedX": [0.0, 1.0],
                "unzoomedY": [-3.0, 3.0]
            })
        })
        .collect::<Vec<_>>();
    serde_json::from_value(serde_json::json!([{"plot":0, "rows":rows}]))
}

fn check_native_bindings(original: &[u8], saved: &[u8], row_count: usize) -> TestResult {
    let before = tdr::decode(original)?;
    let after = tdr::decode(saved)?;
    let immutable = |object: &&Object<'_>| {
        matches!(
            object.kind,
            ObjectKind::Provider { .. } | ObjectKind::Opaque | ObjectKind::Text { .. }
        )
    };
    assert!(
        before
            .objects
            .iter()
            .filter(immutable)
            .eq(after.objects.iter().filter(immutable))
    );
    let pages = before.chart_pages()?;
    let updated = after.chart_pages()?;
    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0], pages[0]);
    let group = &updated[1].coordinates[0];
    assert_eq!(group.axes.len(), 2 * row_count);
    for pair in group.axes.as_chunks::<2>().0 {
        let x = &pair[0];
        assert_eq!(axis_label(x), "Measured time (s)");
        assert_eq!(x.unit_suffix, b"s)");
        assert_eq!(x.formatting.caption_font.color, SYSTEM_WINDOW);
        assert_eq!(x.formatting.caption_font.style_flags, EXTRA_STYLE | 4);
        assert_eq!(x.formatting.number_font.family, b"Consolas");
    }
    let original = &pages[1].coordinates[0].curves;
    assert_eq!(group.curves.len(), original.len());
    for (saved, original) in group.curves.iter().zip(original) {
        assert_eq!((saved.id, &saved.source), (original.id, &original.source));
    }
    assert_eq!(group.curves[0].pen.width, 4);
    Ok(())
}

#[test]
fn split_collect_and_split_again_from_another_page_preserves_the_shared_archive() -> TestResult {
    let source = comparison_with_native_styles()?;
    let input = write_archive(&source)?;
    let output = TestFile::new("tdr");
    let mut workspace = Workspace::default();
    let opened = open(&mut workspace, &input.0)?;
    let first = &opened.pages[0].id;
    let run = opened.result.ok_or("Missing comparison")?;
    stage_axis_and_pen(&mut workspace, &run)?;
    let mut x = shown_x(&run, 0)?;
    x.title = "Measured time (s)".into();
    x.axis_font.underline = true;
    x.number_font.family = "Consolas".into();
    let split = [&[1, 3][..], &[0, 2][..]];
    for groups in [&split[..], &[&[0, 1, 2, 3][..]][..], &split[..]] {
        let editor = workspace.active_mut();
        editor.stage_result_archive_layout(&run.id, layout(&x, groups)?)?;
        // Save from the sibling page to exercise the shared pending archive.
        editor.change_result_page(ResultPageAction::Activate { id: first.clone() })?;
        let pending = editor.prepare_result_archive_save(first)?;
        workspace.finish_result_archive_save(&pending, &output.0)?;
        assert_eq!(fs::read(&input.0)?, source);
        check_native_bindings(&source, &fs::read(&output.0)?, groups.len())?;
        workspace
            .active_mut()
            .change_result_page(ResultPageAction::Activate { id: run.id.clone() })?;
    }
    let reopened = open(&mut Workspace::default(), &output.0)?
        .result
        .ok_or("Missing saved comparison")?;
    let archive = reopened.archive.ok_or("Missing archive")?;
    let plot = &archive.plots[0];
    assert_eq!(plot.saved_rows.len(), 2);
    for (row, indexes) in plot.saved_rows.iter().zip(split) {
        assert_eq!(row.indexes, indexes);
    }
    assert_eq!(
        plot.curves
            .iter()
            .map(|c| c.data.points.len())
            .collect::<Vec<_>>(),
        [122, 20_000, 32, 16]
    );
    Ok(())
}

#[test]
fn partial_or_digital_layout_does_not_replace_the_draft_or_file() -> TestResult {
    for original in [diagrams::annotated()?, diagrams::digital()?] {
        let file = write_archive(&original)?;
        let mut workspace = Workspace::default();
        let run = open(&mut workspace, &file.0)?
            .result
            .ok_or("Missing page")?;
        let editor = workspace.active_mut();
        let pending = editor.prepare_result_archive_save(&run.id)?;
        let attempt =
            editor.stage_result_archive_layout(&run.id, layout(&shown_x(&run, 0)?, &[&[0], &[1]])?);
        assert!(attempt.is_err_and(|reason| reason.contains("complete analog diagram")));
        assert_eq!(fs::read(&file.0)?, original);
        workspace.finish_result_archive_save(&pending, &file.0)?;
        assert_eq!(fs::read(&file.0)?, original);
    }
    Ok(())
}
