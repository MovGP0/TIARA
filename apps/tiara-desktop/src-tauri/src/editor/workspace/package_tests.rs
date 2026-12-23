use super::*;
use tiara_circuit::{
    schematic_document::{Pin, Point},
    symbol_library::{SymbolDrawing, SymbolLibrary},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn resistor(snapshot: &Snapshot) -> &[Vec<String>] {
    snapshot
        .symbols
        .iter()
        .find(|symbol| symbol.class == Some(0x020a))
        .map_or(&[], |symbol| symbol.package_pads.as_slice())
}

#[test]
fn switching_catalogue_refreshes_labels_and_print_without_editing() -> TestResult {
    let home = std::env::temp_dir().join(format!("tiara-pcb-{}", std::process::id()));
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.symbols = SymbolLibrary::holding(
        "DEVICES",
        BTreeMap::from([(
            "9".into(),
            SymbolDrawing {
                designator: "R".into(),
                figures: vec![],
                pins: vec![
                    Pin::new("1", Point::new(-3, 0)),
                    Pin::new("2", Point::new(3, 0)),
                ],
            },
        )]),
    );
    let original = editor.open(&Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC"))?;
    let symbol = original
        .symbols
        .iter()
        .find(|s| s.class == Some(0x020a))
        .ok_or("missing resistor")?;
    let selection = original
        .parts
        .iter()
        .find(|p| p.id.number() == symbol.id)
        .and_then(Part::native_package_selection)
        .ok_or("missing package")?;
    let id = &selection.id;
    let write = |folder: &str, pads: &str| -> std::io::Result<()> {
        let directory = home.join(folder);
        fs::create_dir_all(&directory)?;
        fs::write(
            directory.join("tina.pdb"),
            format!("[Mixed]\n{}={} ({pads})\n", id.component, id.footprint),
        )
    };
    write("DATABASES", "X1@1 X2@2")?;
    write("ALTIUM.PCB", "B@1 A@2")?;
    workspace.set_packages(Libraries::at("TINA", Some(&home), &home));
    let first = workspace.snapshot();
    assert_eq!(resistor(&first), [["X1"], ["X2"]]);
    let page = crate::EditorPreferences::read(&home.join("settings.json")).page();
    let print = workspace.open_print_preview(page)?;
    assert_eq!(resistor(&print.document), resistor(&first));
    workspace.set_packages(Libraries::at("ALTIUM", Some(&home), &home));
    assert!(workspace.active_mut().printing.is_none());
    let second = workspace.snapshot();
    assert_eq!(resistor(&second), [["B"], ["A"]]);
    assert_eq!(original.parts, second.parts);
    assert_eq!(original.wires, second.wires);
    assert_eq!(original.modified, second.modified);
    write("ALTIUM.PCB", "A@1 A@2")?;
    assert_eq!(resistor(&workspace.snapshot()), resistor(&second));
    workspace.packages.clear();
    assert!(resistor(&workspace.snapshot()).is_empty());
    workspace.set_packages(Libraries::at("../TINA", Some(&home), &home));
    assert!(resistor(&workspace.snapshot()).is_empty());
    for name in ["DATABASES", "ALTIUM.PCB"] {
        fs::remove_file(home.join(name).join("tina.pdb"))?;
        fs::remove_dir(home.join(name))?;
    }
    fs::remove_dir(home)?;
    Ok(())
}

#[test]
fn installed_digital_gate_permutations_preserve_logical_pin_order() -> TestResult {
    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let mut workspace = Workspace::default();
    workspace.configure_pcb_library("TINA");
    let snapshot =
        workspace.open(&Path::new(env!("TIARA_EXAMPLES")).join("PCB/Digital lock/Digilock.TSC"))?;
    let mut gates = Vec::new();
    for symbol in snapshot.symbols.iter().filter(|s| s.class == Some(0x05ee)) {
        let Some(selection) = snapshot
            .parts
            .iter()
            .find(|p| p.id.number() == symbol.id)
            .and_then(Part::native_package_selection)
        else {
            continue;
        };
        if selection.id.unit == 3 && !selection.permutations.is_empty() {
            gates.push(&symbol.package_pads);
        }
    }
    assert_eq!(gates.len(), 2);
    assert!(
        gates
            .iter()
            .any(|pads| pads.as_slice() == [["9"], ["10"], ["8"]]),
        "{gates:?}"
    );
    assert!(
        gates
            .iter()
            .any(|pads| pads.as_slice() == [["10"], ["9"], ["8"]]),
        "{gates:?}"
    );
    Ok(())
}
