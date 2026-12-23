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

fn resistor_symbols() -> SymbolLibrary {
    SymbolLibrary::holding(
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
    )
}

#[test]
fn switching_catalogue_refreshes_labels_and_print_without_editing() -> TestResult {
    let home = std::env::temp_dir().join(format!("tiara-pcb-{}", std::process::id()));
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.symbols = resistor_symbols();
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
    let mut selected = Vec::new();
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
            selected.push(
                snapshot
                    .parts
                    .iter()
                    .find(|p| p.id.number() == symbol.id)
                    .ok_or("missing gate")?
                    .id,
            );
        }
    }
    assert_eq!(gates.len(), 2);
    let file = std::env::temp_dir().join(format!("tiara-swaps-{}.tsm", std::process::id()));
    let editor = workspace.active_mut();
    for (index, id) in selected.iter().enumerate() {
        editor.sheet.select(*id, index != 0);
    }
    editor.enter_macro_scope()?;
    let export = editor.prepare_macro_export()?;
    editor.export_macro(&export, Some(&file))?;
    editor.open(&file)?;
    fs::remove_file(file)?;
    let reloaded = workspace.snapshot();
    assert_eq!(reloaded.parts.len(), selected.len());
    for id in selected {
        let find = |sheet: &Snapshot| {
            sheet
                .symbols
                .iter()
                .find(|s| s.id == id.number())
                .map(|s| s.package_pads.clone())
        };
        assert_eq!(find(&snapshot), find(&reloaded));
    }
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

#[test]
fn export_scope_and_reopen_nested_draft_use_the_current_catalogue() -> TestResult {
    let home = std::env::temp_dir().join(format!("tiara-pcb-draft-{}", std::process::id()));
    let file = home.join("scope.tsm");
    let draft = home.join("nested.tsm");
    let folder = home.join("DATABASES");
    fs::create_dir_all(&folder)?;
    let catalogue = folder.join("TINA.PDB");
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.symbols = resistor_symbols();
    let original = editor.open(&Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC"))?;
    let part = original
        .parts
        .iter()
        .find(|p| p.kind == "R")
        .ok_or("missing resistor")?;
    let selection = part.native_package_selection().ok_or("missing package")?;
    let write = |first: &str| {
        fs::write(
            &catalogue,
            format!(
                "[Mixed]\n{}={} ({first}@1 PAD2@2)\n",
                selection.id.component, selection.id.footprint
            ),
        )
    };
    write("OLDPAD")?;
    workspace.set_packages(Libraries::at("TINA", None, &home));
    assert_eq!(resistor(&workspace.snapshot()), [["OLDPAD"], ["PAD2"]]);
    let editor = workspace.active_mut();
    editor.sheet.select(part.id, false);
    editor.enter_macro_scope()?;
    let prepared = editor.prepare_macro_export()?;
    editor.export_macro(&prepared, Some(&file))?;
    let text = fs::read_to_string(&file)?;
    assert!(!text.contains("OLDPAD"));
    let saved: serde_json::Value = serde_json::from_str(&text)?;
    assert_eq!(saved["version"], 14);
    assert_eq!(
        saved["packageSelections"]
            .as_array()
            .ok_or("missing list")?
            .len(),
        1
    );
    let mut draft_workspace = Workspace::default();
    let draft_editor = draft_workspace.active_mut();
    draft_editor.symbols = resistor_symbols();
    let opened = draft_editor.open(&file)?;
    assert_eq!(opened.parts.len(), 1);
    assert_eq!(opened.parts[0].native_package_selection(), Some(selection));
    let body = draft_editor.sheet.project_document();
    draft_editor.sheet = tiara_circuit::schematic_document::Sheet::default();
    let instance = draft_editor.sheet.place("Macro", Point::new(0, 0));
    assert!(draft_editor.sheet.set_macro_body(instance, body));
    draft_editor.save(&draft)?;
    write("NEWPAD")?;
    draft_workspace.set_packages(Libraries::at("TINA", None, &home));
    let editor = draft_workspace.active_mut();
    editor.open(&draft)?;
    editor.sheet.select(instance, false);
    editor.enter_macro_scope()?;
    let nested = draft_workspace.snapshot();
    assert_eq!(nested.parts[0].native_package_selection(), Some(selection));
    assert_eq!(resistor(&nested), [["NEWPAD"], ["PAD2"]]);
    for path in [file, draft, catalogue] {
        fs::remove_file(path)?;
    }
    fs::remove_dir(folder)?;
    fs::remove_dir(home)?;
    Ok(())
}
