use super::super::{Edit, Editor, output_path_tests::TestFile, properties::PropertyEdit};
use std::path::Path;
use tiara_circuit::schematic_file::ComponentFault;
use tiara_core::bill_of_materials::{ComponentRecord, ReportSettings, generate_report_rows};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn parameters() -> [String; 4] {
    ["Engineering", "Shelf B", "42|A", "50 µA"].map(str::to_owned)
}

fn check_report(editor: &Editor, name: &str) -> Result {
    let part = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == name)
        .ok_or("Missing edited component")?;
    let package = part.native_package().map_or("", |id| id.footprint.as_str());
    let record = ComponentRecord::from_eligible_part(part, package)?;
    assert_eq!(&record.fields[3..], parameters());
    let rows = generate_report_rows(&[record], &ReportSettings::default());
    let row = rows.first().ok_or("Expected one Bill of Materials row")?;
    assert!(
        parameters().iter().all(|field| row.contains(field)),
        "missing parameter"
    );
    Ok(())
}

#[test]
fn bom_parameters_share_the_native_edit_and_reach_the_report_after_reopen() -> Result {
    let mut editor = Editor::default();
    editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc"))?;
    let id = editor.sheet.part_called("R1").ok_or("Missing R1")?.number();
    editor.edit(Edit::Select { id: Some(id) })?;
    let props = editor.component_properties(id)?;
    assert_eq!(props.bom_parameters, Some(Default::default()));
    editor.cancel_component_properties(&props.session);
    let submit = |editor: &mut Editor, session: &str, values| {
        editor.apply_properties(
            session,
            "R7".into(),
            "4700".into(),
            PropertyEdit::Analog {
                signal: None,
                startup: None,
                fault: Some(ComponentFault::Open),
            },
            Some(values),
            None,
        )
    };
    assert!(submit(&mut editor, &props.session, parameters()).is_err());
    let props = editor.component_properties(id)?;
    let mut bad = parameters();
    bad[3] = "bad\tfield".into();
    assert!(submit(&mut editor, &props.session, bad).is_err());
    assert!(!editor.is_modified());
    submit(&mut editor, &props.session, parameters())?;
    check_report(&editor, "R7")?;
    editor.edit(Edit::Undo {})?;
    assert!(!editor.is_modified());
    let restored = editor.component_properties(id)?;
    assert_eq!(restored.part.label, "R1");
    assert_eq!(restored.fault, Some(ComponentFault::Normal));
    assert_eq!(restored.bom_parameters, props.bom_parameters);
    editor.edit(Edit::Redo {})?;
    let out = TestFile::new("tsc");
    editor.save(&out.0)?;
    let mut reopened = Editor::default();
    reopened.open(&out.0)?;
    check_report(&reopened, "R7")
}

#[test]
fn module_name_changes_only_the_footprint_and_reopens() -> Result {
    let fixture = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    check_module_name(&fixture, "R", "R0805")
}

#[test]
fn original_module_name_matches_the_routed_board() -> Result {
    let Some(source) = std::env::var_os("TIARA_TEST_MODULE_TSC") else {
        return Ok(());
    };
    let source = Path::new(&source);
    let board = std::fs::read(source.with_file_name("OPAMP2 routed.TPC"))?;
    // Locate the package by its reference in the independent board table.
    // 0x3A98 = footprint, 0x3AAA = class, 0x3A9D = instance, 0x3A99 = reference.
    let name = board
        .windows(2)
        .enumerate()
        .filter(|(_, key)| *key == 0x3a98_u16.to_le_bytes())
        .find_map(|(start, _)| {
            let mut row = board.get(start..)?;
            let mut field = |key: u16| {
                if row.get(..2)? != key.to_le_bytes() {
                    return None;
                }
                let end = 3 + usize::from(*row.get(2)?);
                let bytes = row.get(3..end)?;
                row = row.get(end..)?;
                Some(bytes)
            };
            let name = field(0x3a98)?;
            if field(0x3aaa)? != b"PACKAGE" {
                return None;
            }
            field(0x3a9d)?;
            (field(0x3a99)? == b"R2").then_some(name)
        })
        .ok_or("Missing board footprint for R2")?;
    check_module_name(source, "R2", std::str::from_utf8(name)?)
}

fn check_module_name(source: &Path, label: &str, expected: &str) -> Result {
    let mut editor = Editor::default();
    let bytes = std::fs::read(source)?;
    editor.open(source)?;
    let id = editor
        .sheet
        .part_called(label)
        .ok_or("Missing resistor")?
        .number();
    editor.edit(Edit::Select { id: Some(id) })?;
    let props = editor.component_properties(id)?;
    assert_eq!(props.module_name.as_deref(), Some(expected));
    assert_eq!(props.module_name_editable, Some(true));
    editor.cancel_component_properties(&props.session);
    assert!(!editor.is_modified() && !editor.sheet.can_undo());
    let original = editor.component_properties(id)?;
    let apply = |editor: &mut Editor, module| {
        editor.apply_properties(
            &original.session,
            original.part.label.clone(),
            original.part.value.clone(),
            PropertyEdit::Analog {
                signal: None,
                startup: None,
                fault: None,
            },
            None,
            Some(module),
        )
    };
    assert!(apply(&mut editor, "R1206 (X)").is_err());
    assert!(!editor.is_modified() && !editor.sheet.can_undo());
    apply(&mut editor, "R1206")?;
    editor.edit(Edit::Undo {})?;
    assert_eq!(
        editor.component_properties(id)?.module_name.as_deref(),
        Some(expected)
    );
    editor.edit(Edit::Redo {})?;
    let output = TestFile::new("tsc");
    editor.save(&output.0)?;
    assert_eq!(std::fs::read(source)?, bytes);
    let mut reopened = Editor::default();
    reopened.open(&output.0)?;
    let id = reopened
        .sheet
        .part_called(label)
        .ok_or("Missing reopened resistor")?
        .number();
    reopened.edit(Edit::Select { id: Some(id) })?;
    let saved = reopened.component_properties(id)?;
    assert_eq!(saved.module_name.as_deref(), Some("R1206"));
    assert_eq!(saved.part.value, original.part.value);
    assert_eq!(saved.bom_parameters, original.bom_parameters);
    assert_eq!(
        saved.part.native_package().map(|p| p.component.as_str()),
        Some("R")
    );
    Ok(())
}

#[test]
fn authored_bom_parameters_round_trip_on_a_native_led() -> Result {
    let Some(source) = std::env::var_os("TIARA_TEST_BOM_LED_TSC") else {
        return Ok(());
    };
    let mut editor = Editor::default();
    editor.open(Path::new(&source))?;
    let id = editor
        .sheet
        .part_called("LED0")
        .ok_or("Missing LED0")?
        .number();
    editor.edit(Edit::Select { id: Some(id) })?;
    let props = editor.component_properties(id)?;
    let values = props.bom_parameters.ok_or("Missing parameter table")?;
    assert!(values.iter().all(|v| !v.is_empty()));
    let edit = PropertyEdit::Analog {
        signal: None,
        startup: None,
        fault: None,
    };
    editor.apply_properties(
        &props.session,
        props.part.label,
        props.part.value,
        edit,
        Some(parameters()),
        None,
    )?;
    let out = TestFile::new("tsc");
    editor.save(&out.0)?;
    let mut reopened = Editor::default();
    reopened.open(&out.0)?;
    check_report(&reopened, "LED0")?;
    let control = reopened
        .sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.label == "LED1")
        .ok_or("Missing LED1")?;
    assert!(
        control
            .native_bom_parameters()
            .is_some_and(|v| v != &parameters())
    );
    Ok(())
}
