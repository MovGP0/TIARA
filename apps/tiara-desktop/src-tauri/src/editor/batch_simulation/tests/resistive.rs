use super::{AnalysisRequest, BatchAnalysis, Editor};
use tiara_circuit::device_catalogue::{Identity, Kind, Symbol};
use tiara_circuit::schematic_document::{Pin, Point, WireKind};
use tiara_circuit::spice_netlist;

// Deliberately store the wiper last in drawing order. The library mapping
// binds terminal number 2 to the wiper, not the second or third drawing pin.
fn loaded_track() -> Editor {
    let mut editor = Editor::default();
    let sheet = &mut editor.sheet;
    for y in [0, 8, 16] {
        sheet.draw_wire(Point::new(0, y), Point::new(4, y), WireKind::Wire);
    }
    let numbers = ["3", "1", "2"].map(str::to_owned).to_vec();
    let identity = Identity {
        catalogue: "example.kicad_sym".into(),
        name: "Variable".into(),
        category: "Passive".into(),
        maker: String::new(),
        kind: Kind::Model,
        model_pins: numbers.clone(),
        symbol: Symbol::Library {
            subcircuit: None,
            unit: 1,
            drawing: None,
            fields: [
                ("Reference", "RV"),
                ("Value", "1k 40%"),
                ("Sim.Device", "R"),
                ("Sim.Type", "POT"),
                ("Sim.Pins", "1=r0 2=wiper 3=r1"),
            ]
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .to_vec(),
            numbers,
            pin_names: vec![String::new(); 3],
            exclude_from_sim: false,
            include_in_bom: true,
            on_board: true,
        },
    };
    let pin = |name, y| Pin::new(name, Point::new(0, y));
    sheet.place_catalogue(
        identity,
        Point::new(0, 0),
        vec![pin("3", 16), pin("1", 0), pin("2", 8)],
    );
    let pair = |height| vec![pin("1", 0), pin("2", height)];
    sheet.place_pinned_with_value("V", Point::new(4, 0), pair(16), "10");
    sheet.place_pinned_with_value("R", Point::new(4, 8), pair(8), "1k");
    sheet.place_pinned("GND", Point::new(0, 16), vec![pin("1", 0)]);
    editor
}

#[test]
fn loaded_wiper_and_nested_load_match_ordinary_dc_without_editing_the_sheet() -> Result<(), String>
{
    let mut editor = loaded_track();
    let before = editor.netlist();
    let node =
        spice_netlist::node_at(editor.sheet.document(), Point::new(4, 8)).ok_or("missing wiper")?;
    let status = editor.analysis_status();
    assert_eq!(status.sources, ["V1", "POT RV1", "R1"]);
    editor.analysis_settings.dc_transfer.nested.input = "POT RV1".into();
    let dialog = editor.open_batch_simulation()?;
    assert_eq!(dialog.sources, status.sources);
    let mut draft = dialog.settings;
    assert_eq!(draft.dc_transfer.nested.input, "V1");
    draft.included.dc_transfer = true;
    draft.nested_enabled = true;
    let settings = &mut draft.dc_transfer;
    settings.main.input = "POT RV1".into();
    settings.main.start = "25".into();
    settings.main.end = "75".into();
    settings.main.points = "3".into();
    settings.nested.input = "R1".into();
    settings.nested.start = "1k".into();
    settings.nested.end = "2k".into();
    settings.nested.points = "2".into();
    let request = AnalysisRequest::DcTransfer {
        settings: settings.clone(),
    };
    let mut invalid = draft.clone();
    invalid.dc_transfer.nested.input = "POT RV1".into();
    let issues = editor.accept_batch_simulation(&dialog.session, invalid)?;
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].analysis, BatchAnalysis::DcTransfer);
    let issues = editor.accept_batch_simulation(&dialog.session, draft)?;
    assert!(issues.is_empty(), "{issues:?}");
    let (_, batch) = editor
        .take_batch_simulation(&dialog.session)?
        .requests
        .into_iter()
        .next()
        .ok_or("No DC sweep")?;
    let result = editor.prepare_batch_analysis(batch)?.execute()?;
    let ordinary = editor.prepare_analysis(request)?.execute()?;
    assert_eq!(ordinary.table.rows, result.table.rows);
    assert_eq!(ordinary.table.columns, result.table.columns);
    assert_eq!(result.table.rows.len(), 3);
    for load in [1000.0, 2000.0] {
        let label = format!("V({node}) [R1={load}]");
        let index = result
            .table
            .columns
            .iter()
            .position(|key| key == &label)
            .ok_or(label)?;
        for (row, percent) in result.table.rows.iter().zip([25.0, 50.0, 75.0]) {
            assert_eq!(row[0].to_bits(), f64::to_bits(percent));
            let upper = 1000.0 * percent / 100.0;
            let lower = 1.0 / (1.0 / (1000.0 - upper) + 1.0 / load);
            let expected = 10.0 * lower / (upper + lower);
            assert!((row[index] - expected).abs() < 1e-8, "{row:?}");
        }
    }
    assert_eq!(editor.netlist(), before);
    Ok(())
}
