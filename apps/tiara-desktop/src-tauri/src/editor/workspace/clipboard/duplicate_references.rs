use super::{Edit, Point, Workspace};
use crate::editor::editor_tests::test_file;
use crate::{AnalysisRequest, AnalysisRun, Editor, EditorPreferences};
use std::collections::BTreeMap;
use std::path::Path;
use tiara_circuit::spice_netlist;
use tiara_simulation::analysis_request::{DcTransferSettings, Spacing, SweepSettings};

const SHIFT: i32 = 100;

fn paste_copy(workspace: &mut Workspace) -> Result<(), String> {
    workspace.edit_schematic(Edit::SelectAll {}, false)?;
    workspace.edit_schematic(Edit::Copy {}, false)?;
    let preview = workspace.stage_clipboard_selection();
    let stage = preview.pending_selection.ok_or("Missing paste preview")?;
    let mut options = EditorPreferences::read(Path::new("")).schematic_options();
    options.renumber_on_paste = false;
    let placed = workspace.place_clipboard_selection(
        &preview.interactive_owner,
        stage.id,
        stage.anchor.moved(SHIFT, 0),
        options.paste_labels(),
        Some(true),
    )?;
    for part in stage.parts {
        let copy = placed
            .parts
            .iter()
            .find(|other| other.at == part.at.moved(SHIFT, 0) && other.kind == part.kind)
            .ok_or("Missing copied component")?;
        assert_eq!(copy.label, part.label);
        assert_eq!(copy.value, part.value);
    }
    Ok(())
}

// Coordinates survive a file round trip even if native record IDs change.
fn assignments(editor: &Editor) -> BTreeMap<String, (String, Point)> {
    let document = editor.sheet.document();
    let references = spice_netlist::element_references(document);
    document
        .parts()
        .iter()
        .filter_map(|part| {
            let name = references.get(&part.id)?;
            Some((name.clone(), (part.label.clone(), part.at)))
        })
        .collect()
}

fn run(editor: &mut Editor, request: AnalysisRequest) -> Result<AnalysisRun, String> {
    let prepared = editor.prepare_analysis(request)?;
    let result = prepared.execute()?;
    assert_eq!(result.engine, "Built-in solver");
    editor.finish_analysis(&prepared, result)
}

fn sweep(name: &str) -> AnalysisRequest {
    AnalysisRequest::DcTransfer {
        settings: DcTransferSettings {
            main: SweepSettings {
                input: name.into(),
                start: "2".into(),
                end: "4".into(),
                points: "3".into(),
                sweep_type: Spacing::Linear,
            },
            ..DcTransferSettings::default()
        },
    }
}

fn column(result: &AnalysisRun, name: &str) -> Result<usize, String> {
    result
        .table
        .columns
        .iter()
        .position(|column| column == name)
        .ok_or_else(|| format!("Missing {name} in {:?}", result.table.columns))
}

fn check_dividers(
    editor: &mut Editor,
    original: &[String],
    tap: Point,
    upper: f64,
    lower: f64,
) -> Result<(), String> {
    let voltage = |point| {
        let node = spice_netlist::node_at(editor.sheet.document(), point).ok_or("Missing tap")?;
        Ok::<_, String>(format!("V({node})"))
    };
    let first = voltage(tap)?;
    let second = voltage(tap.moved(SHIFT, 0))?;
    assert_ne!(first, second);
    let sources = editor.analysis_status().sources;
    assert_eq!(sources.len(), 6);
    for name in original {
        assert!(sources.contains(name));
        assert!(sources.contains(&format!("{name}_2")));
    }

    // Only the pasted divider has been edited to 5 V.
    let point = run(editor, AnalysisRequest::OperatingPoint)?;
    for (branch, bias) in [(&original[0], 10.0), (&format!("{}_2", original[0]), 5.0)] {
        let i = column(&point, &format!("I({branch})"))?;
        assert!((point.table.rows[0][i] + bias / (upper + lower)).abs() < 1e-10);
    }

    let fixed = 10.0 * lower / (upper + lower);
    for name in &original[..2] {
        let target = format!("{name}_2");
        let result = run(editor, sweep(&target))?;
        assert_eq!(result.table.columns[0], target);
        let a = column(&result, &first)?;
        let b = column(&result, &second)?;
        assert_eq!(result.table.rows.len(), 3);
        for (row, x) in result.table.rows.iter().zip([2.0, 3.0, 4.0]) {
            let expected = if name == &original[0] {
                x * lower / (upper + lower)
            } else {
                5.0 * lower / (x + lower)
            };
            assert!((row[a] - fixed).abs() < 1e-10);
            assert!((row[b] - expected).abs() < 1e-10);
        }
        let repeat = run(editor, AnalysisRequest::Repeat)?;
        assert_eq!(repeat.table.columns, result.table.columns);
        assert_eq!(repeat.table.rows, result.table.rows);
    }
    Ok(())
}

fn copy_edit_and_reopen(
    workspace: &mut Workspace,
    file: &str,
    tap: Point,
    upper: f64,
    lower: f64,
) -> Result<(), Box<dyn std::error::Error>> {
    let names = workspace.active().analysis_status().sources;
    assert_eq!(names.len(), 3);
    paste_copy(workspace)?;
    let editor = workspace.active_mut();
    let before = assignments(editor);
    assert_eq!(before.len(), 6);
    for name in &names {
        let (caption, at) = &before[name];
        assert_eq!(
            before[&format!("{name}_2")],
            (caption.clone(), at.moved(SHIFT, 0))
        );
    }
    let source = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.at == before[&names[0]].1.moved(SHIFT, 0))
        .ok_or("Missing pasted source")?;
    editor.edit(Edit::Value {
        id: source.id.number(),
        value: "5".into(),
    })?;
    assert_eq!(assignments(editor), before);
    check_dividers(editor, &names, tap, upper, lower)?;
    let path = test_file(file)?;
    editor.save(&path)?;
    let mut reopened = Editor::default();
    reopened.open(&path)?;
    std::fs::remove_file(path)?;
    assert_eq!(assignments(&reopened), before);
    check_dividers(&mut reopened, &names, tap, upper, lower)?;
    Ok(())
}

#[test]
fn native_paste_preserves_captions_and_sweeps_by_allocated_reference()
-> Result<(), Box<dyn std::error::Error>> {
    let mut workspace = Workspace::default();
    workspace.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc"))?;
    copy_edit_and_reopen(
        &mut workspace,
        "paste-duplicate-labels.tsc",
        Point::new(22, 12),
        2.0,
        8.0,
    )
}

#[test]
fn draft_paste_preserves_captions_and_sweeps_by_allocated_reference()
-> Result<(), Box<dyn std::error::Error>> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    copy_edit_and_reopen(
        &mut workspace,
        "paste-duplicate-labels.tsm",
        Point::new(44, 20),
        1000.0,
        1000.0,
    )
}
