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
