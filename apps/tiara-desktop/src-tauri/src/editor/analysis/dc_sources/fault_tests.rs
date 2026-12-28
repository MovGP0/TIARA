use crate::editor::output_path_tests::TestFile;
use crate::editor::{NodalProbeTarget, NodalVoltageReading};
use crate::{AnalysisRequest, Editor, Workspace};
use std::io::Cursor;
use tiara_circuit::obss::Container;
use tiara_circuit::schematic_document::Point;
use tiara_circuit::schematic_file::ComponentFault;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn fault_file(tag: u16, mode: u8) -> Result<TestFile> {
    let mut bytes =
        include_bytes!(concat!(env!("TIARA_TEST_FIXTURES"), "/analog/divider.tsc")).to_vec();
    let records = Container::open(Cursor::new(&bytes))?.records()?;
    let record = records
        .iter()
        .find(|r| r.tag == tag)
        .ok_or("Missing divider component")?;
    let offset = usize::try_from(record.next())? - 1;
    assert_eq!(bytes[offset], 0);
    bytes[offset] = mode;
    let file = TestFile::new("tsc");
    std::fs::write(&file.0, bytes)?;
    Ok(file)
}

fn check_current(editor: &mut Editor, label: &str, expected: f64) -> Result {
    let plan = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let page = editor.finish_analysis(&plan, plan.execute()?)?;
    let column = format!("I({label})");
    let index = page
        .table
        .columns
        .iter()
        .position(|name| name == &column)
        .ok_or_else(|| format!("{column} missing from {:?}", page.table.columns))?;
    let actual = page.table.rows[0][index];
    let tolerance = expected.abs().mul_add(1e-7, 1e-14);
    assert!(
        (actual - expected).abs() < tolerance,
        "{label}: {actual} vs {expected}"
    );
    let part = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.label == label)
        .ok_or("Missing part")?;
    let pins = part.joins();
    let [a, b] = pins.as_slice() else {
        return Err("Missing terminals".into());
    };
    let reading = editor.probe_nodal_voltage(&NodalProbeTarget {
        result_id: page.id,
        part: Some(part.id),
        at: Point::new(a.x.midpoint(b.x), a.y.midpoint(b.y)),
        wire: None,
    })?;
    assert!(
        matches!(reading, Some(NodalVoltageReading::DcMeter {meter,unit:"A",value})
        if meter == label && (value - expected).abs() < tolerance)
    );
    Ok(())
}

#[test]
fn enabled_faults_follow_tabs_undo_and_redo_without_changing_the_saved_circuit() -> Result {
    let file = fault_file(0x020a, 1)?;
    let short = fault_file(0x020a, 2)?;
    let mut workspace = Workspace::default();
    workspace.open(&file.0)?;
    let editor = workspace.active_mut();
    check_current(editor, "VS1", -10.0 / (2.0 + 8.0))?;
    let old = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let first = editor.sheet.part_called("R1").ok_or("Missing R1")?;
    editor.sheet.rename(first, "V1");
    editor.sheet.undo();
    workspace.configure_faults(true);
    let editor = workspace.active_mut();
    assert!(!editor.is_modified());
    assert!(editor.finish_analysis(&old, old.execute()?).is_err());
    check_current(editor, "R1", 10.0 / (1e9 + 8.0))?;
    editor.sheet.redo();
    check_current(editor, "V1", 10.0 / (1e9 + 8.0))?;
    editor.sheet.undo();
    check_current(editor, "R1", 10.0 / (1e9 + 8.0))?;
    workspace.open(&short.0)?;
    check_current(workspace.active_mut(), "R1", 10.0 / (1e-6 + 8.0))?;
    workspace.configure_faults(false);
    for path in [&file.0, &short.0] {
        workspace.open(path)?;
        assert!(!workspace.active_mut().is_modified());
        check_current(workspace.active_mut(), "VS1", -10.0 / (2.0 + 8.0))?;
    }
    Ok(())
}

#[test]
fn passive_fault_properties_drive_reopened_divider_current() -> Result {
    let file = fault_file(0x020a, 0)?;
    let mut previous = ComponentFault::Normal;
    for (mode, resistance) in [
        (ComponentFault::Open, 1e9),
        (ComponentFault::Short, 1e-6),
        (ComponentFault::Normal, 4.0),
    ] {
        let mut workspace = Workspace::default();
        workspace.open(&file.0)?;
        let editor = workspace.active_mut();
        let id = editor.sheet.part_called("R1").ok_or("Missing R1")?.number();
        editor.edit(crate::Edit::Select { id: Some(id) })?;
        let props = editor.component_properties(id)?;
        assert_eq!(props.fault, Some(previous));
        editor.apply_component_properties_with_fault(
            &props.session,
            "R1".into(),
            "4".into(),
            None,
            None,
            Some(mode),
        )?;
        editor.save(&file.0)?;
        let mut reopened = Workspace::default();
        reopened.open(&file.0)?;
        // The supply current is reported even when R1 has no fault branch.
        check_current(reopened.active_mut(), "VS1", -10.0 / (4.0 + 8.0))?;
        reopened.configure_faults(true);
        check_current(reopened.active_mut(), "VS1", -10.0 / (resistance + 8.0))?;
        previous = mode;
    }
    Ok(())
}

#[test]
fn faulted_voltage_source_keeps_its_label_and_probe_across_repeated_analyses() -> Result {
    let mut workspace = Workspace::default();
    workspace.configure_faults(true);
    for mode in [1, 2] {
        let source = fault_file(0x020f, mode)?;
        workspace.open(&source.0)?;
        check_current(workspace.active_mut(), "VS1", 0.0)?;
        workspace.configure_faults(false);
        check_current(workspace.active_mut(), "VS1", -1.0)?;
        workspace.configure_faults(true);
        check_current(workspace.active_mut(), "VS1", 0.0)?;
    }
    Ok(())
}
