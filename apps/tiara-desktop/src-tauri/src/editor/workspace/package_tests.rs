use super::*;
use tiara_circuit::{
    schematic_document::{Pin, Point},
    symbol_library::{SymbolDrawing, SymbolLibrary},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[path = "package_replacements_tests.rs"]
mod replacements;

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
    let original = editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc"))?;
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

// Small independent catalogues exercise the same file lookup and package
// mapper as a user-supplied library, including the EDS catalogue switch.
fn catalogue_snapshot(
    workspace: &mut Workspace,
    library: &str,
) -> Result<Snapshot, Box<dyn std::error::Error>> {
    const DUAL_D: &str = "(3/1@CLR 1/1@D 2/1@CLK 6/1@PRE 5/1@Q 4/1@NQ 8@GND 4/2@NQ 5/2@Q 6/2@PRE 2/2@CLK 1/2@D 3/2@CLR 7@VCC)";
    let catalogue = if library == "EDS" {
        format!("[DigitalICs]\n74HC74=DIL14 {DUAL_D};\n")
    } else {
        format!(
            "[DigitalICs]\n\
            SN74LS74=DIP14 {DUAL_D};\n\
            QuadNand=DIP14 (1/1@A 2/1@B 3/1@Y 1/2@A 2/2@B 3/2@Y 4@GND 3/3@Y 1/3@A 2/3@B 3/4@Y 1/4@A 2/4@B 5@VCC);\n\
            UA741=DIP8 (0@NC 2@Minus 1@Plus 5@Low 0@NC 3@Out 4@High 0@NC);\n\
            [Mixed]\nVolts=PAIR (1@+ 2@-);\nCurrent=PAIR (1@1 2@2);\n\
            Pair=DIP8 (1@Y 2@B 3@NC 4@NC 5@C 6@A 7@NC 8@NC);\n\
            [Spice]\nPair=DIP8 (1@A 2@B 3@Y 4@C 5@NC 6@NC 7@NC 8@NC);\n"
        )
    };
    let home = std::env::temp_dir().join(format!(
        "tiara-pads-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let folder = home.join(format!("{library}.PCB"));
    fs::create_dir_all(&folder)?;
    let path = folder.join("TINA.PDB");
    fs::write(&path, catalogue)?;
    workspace.set_packages(Libraries::at(library, Some(&home), &home));
    let snapshot = workspace.snapshot();
    fs::remove_file(path)?;
    fs::remove_dir(folder)?;
    fs::remove_dir(home)?;
    Ok(snapshot)
}

fn with_packages(
    workspace: &mut Workspace,
    name: &str,
    library: &str,
) -> Result<Snapshot, Box<dyn std::error::Error>> {
    let path = Path::new(env!("TIARA_TEST_FIXTURES"))
        .join("digital")
        .join(format!("{name}.tsc"));
    *workspace.active_mut() = crate::editor::digital::tests::fixture_editor();
    workspace.active_mut().open(&path)?;
    catalogue_snapshot(workspace, library)
}

#[test]
fn native_macro_uses_the_embedded_symbol_and_outer_mixed_package() -> TestResult {
    let mut workspace = Workspace::default();
    let snapshot = with_packages(&mut workspace, "native-half-adder", "TINA")?;
    let symbol = snapshot
        .symbols
        .iter()
        .find(|s| s.class == Some(MACRO_RECORD_TAG))
        .ok_or("missing half adder")?;
    let part = snapshot
        .parts
        .iter()
        .find(|part| part.id.number() == symbol.id)
        .ok_or("missing macro part")?;
    assert!(symbol.available && !symbol.automatic);
    assert_eq!(symbol.name, "Schematic macro");
    assert!(
        part.pins
            .iter()
            .map(|pin| pin.name.as_str())
            .eq(["A", "B", "Y", "C"])
    );
    assert_eq!(symbol.package_pads, [["6"], ["2"], ["1"], ["5"]]);
    // Displaying pad labels does not authorize exporting or replacing the package.
    assert!(key_for_class(part, MACRO_RECORD_TAG).is_none());
    let mut mismatched = part.clone();
    mismatched.pins.swap(0, 1);
    assert!(key_for(&mismatched, symbol).is_none());
    Ok(())
}

#[test]
fn macro_pad_labels_require_every_connected_terminal_exactly_once() -> TestResult {
    let database = Document::parse(
        b"[Spice]\nExample=Pair (A@plus B@minus C@plus D@NC);\n[DigitalICs]\nExample=Pair (1@A 2@B);\n",
    )?;
    let lookup = |section| {
        PackageMapper(Pdb {
            section,
            component: "Example",
            footprint: "Pair",
            unit: 1,
        })
        .with_permutations(&database, &[])
    };
    let package = lookup(SectionKind::Spice)?;
    let project = |names: &[&str]| {
        macro_pads(
            &names.iter().copied().map(String::from).collect::<Vec<_>>(),
            &package,
        )
    };
    assert_eq!(project(&["minus", "plus"]), [vec!["B"], vec!["A", "C"]]);
    assert!(project(&["plus"]).is_empty());
    assert!(project(&["plus", "plus"]).is_empty());
    assert!(project(&["minus", "unknown"]).is_empty());
    assert!(project(&["minus", "plus", "NC"]).is_empty());
    let ordinal = lookup(SectionKind::DigitalIcs)?;
    assert!(macro_pads(&["1".into(), "2".into()], &ordinal).is_empty());
    Ok(())
}

#[test]
fn digital_gate_permutations_preserve_logical_pin_order() -> TestResult {
    let mut workspace = Workspace::default();
    let snapshot = with_packages(&mut workspace, "permutations", "TINA")?;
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
    let original = editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc"))?;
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

fn package_pins(snapshot: &Snapshot, class: u16) -> impl Iterator<Item = &[Vec<String>]> {
    snapshot
        .symbols
        .iter()
        .filter(move |s| s.class == Some(class))
        .map(|symbol| symbol.package_pads.as_slice())
}

#[test]
fn probe_symbols_match_polarity_on_rotated_and_renamed_parts() -> TestResult {
    let mut workspace = Workspace::default();
    for (name, tag, count) in [
        ("opamp-pads", VOLTAGE_TAP_TAG, 1),
        ("current-3", CURRENT_ARROW_TAG, 3),
        ("current-1", CURRENT_ARROW_TAG, 1),
    ] {
        let snapshot = with_packages(&mut workspace, name, "TINA")?;
        let labels: Vec<_> = package_pins(&snapshot, tag).collect();
        assert_eq!(labels.len(), count, "{name}");
        for pads in labels {
            assert_eq!(pads, [["1"], ["2"]], "{name}");
        }
    }
    Ok(())
}

#[test]
fn shift_register_has_six_ordered_signal_pads_per_flip_flop() -> TestResult {
    let mut workspace = Workspace::default();
    let snapshot = with_packages(&mut workspace, "shift-macro", "TINA")?;
    let first = snapshot
        .symbols
        .iter()
        .find(|s| s.class == Some(D_FLIP_FLOP_TAG))
        .ok_or("missing flip-flop")?;
    assert_eq!(first.name, "D flip-flop");
    let pads: Vec<_> = package_pins(&snapshot, D_FLIP_FLOP_TAG).collect();
    assert_eq!(pads.len(), 4);
    for unit in pads {
        // DIP14 is wired /CLR, D, CLK, /PRE, Q, /Q, GND on the first side.
        assert_eq!(unit, [["2"], ["3"], ["1"], ["6"], ["5"], ["4"]]);
    }
    // Copy keeps the model but the isolated device has no connected inputs.
    let mut sheet = workspace.active_mut().sheet.clone();
    let part = snapshot
        .parts
        .iter()
        .find(|p| p.id.number() == first.id)
        .ok_or("missing device")?;
    sheet.select(part.id, false);
    sheet.capture_selection()?;
    let circuit = sheet.clipboard().document();
    for ideal in [true, false] {
        let run =
            tiara_simulation::digital_solver::timing::analyze(circuit, &|_| None, 1e-6, ideal);
        assert!(
            run.is_err_and(|why| why.contains("unconnected pin D") && why.contains(&part.label))
        );
    }
    let snapshot = with_packages(&mut workspace, "shift", "TINA")?;
    let symbols: Vec<_> = snapshot
        .symbols
        .iter()
        .filter(|s| s.class == Some(D_FLIP_FLOP_TAG))
        .collect();
    assert_eq!(symbols.len(), 4);
    assert!(
        symbols
            .iter()
            .all(|s| s.available && s.package_pads.is_empty())
    );
    Ok(())
}

#[test]
fn eds_library_resolves_both_halves_of_a_shared_dil_package() -> TestResult {
    let mut workspace = Workspace::default();
    let before = with_packages(&mut workspace, "hc-register", "TINA")?;
    assert!(package_pins(&before, D_FLIP_FLOP_TAG).all(<[Vec<String>]>::is_empty));
    let snapshot = catalogue_snapshot(&mut workspace, "EDS")?;
    let mut units = Vec::new();
    for symbol in snapshot
        .symbols
        .iter()
        .filter(|s| s.class == Some(D_FLIP_FLOP_TAG))
    {
        let selection = snapshot
            .parts
            .iter()
            .find(|p| p.id.number() == symbol.id)
            .and_then(Part::native_package);
        let Some(package) = selection else {
            assert!(symbol.package_pads.is_empty());
            continue;
        };
        let expected = match package.unit {
            1 => [["2"], ["3"], ["1"], ["6"], ["5"], ["4"]],
            2 => [["12"], ["11"], ["13"], ["8"], ["9"], ["10"]],
            _ => return Err("unknown unit".into()),
        };
        assert_eq!(symbol.package_pads, expected);
        units.push(package.unit);
    }
    units.sort_unstable();
    assert_eq!(units, [1, 2]);
    assert_eq!(snapshot.parts, before.parts);
    Ok(())
}

fn pins(names: &[&str]) -> Vec<Pin> {
    names
        .iter()
        .map(|name| Pin::new(*name, Point::new(0, 0)))
        .collect()
}

#[test]
fn flip_flop_pad_order_depends_on_unit_and_verified_terminals() -> TestResult {
    let source = b"[DigitalICs]\nExample=DIP14 (3/1@CLR 1/1@D 2/1@CLK 6/1@PRE 5/1@Q 4/1@NQ 8@GND 4/2@NQ 5/2@Q 6/2@PRE 2/2@CLK 1/2@D 3/2@CLR 7@VCC);\n";
    let database = Document::parse(source)?;
    let section = SectionKind::DigitalIcs;
    let lookup = |unit| {
        PackageMapper(Pdb {
            section,
            component: "Example",
            footprint: "DIP14",
            unit,
        })
        .with_permutations(&database, &[])
    };
    let mut drawing = pins(&["D", ">", "~C~", "~Q~", "Q", "~P~"]);
    let second = lookup(2)?;
    let project = |pins: &[Pin]| pads_for(pins, Some(D_FLIP_FLOP_TAG), section, &second);
    assert_eq!(
        project(&drawing),
        [["12"], ["11"], ["13"], ["8"], ["9"], ["10"]]
    );
    drawing.swap(3, 4);
    assert!(project(&drawing).is_empty());
    assert!(lookup(3).is_err());
    Ok(())
}

#[test]
fn current_arrow_polarity_requires_one_unambiguous_complete_pair() -> TestResult {
    let section = SectionKind::Mixed;
    let tag = Some(CURRENT_ARROW_TAG);
    for (tokens, valid) in [
        ("A@- B@+", true),
        ("A@2 B@1", true),
        ("A@- B@1", false),
        ("A@- B@+ C@1 D@2", false),
        ("A@+ B@NC", false),
    ] {
        let source = format!("[Mixed]\nExample=Pair ({tokens});\n");
        let database = Document::parse(source.as_bytes())?;
        let package = PackageMapper(Pdb {
            section,
            component: "Example",
            footprint: "Pair",
            unit: 1,
        })
        .with_permutations(&database, &[])?;
        let result = pads_for(&pins(&["1", "2"]), tag, section, &package);
        if valid {
            assert_eq!(result, [["B"], ["A"]]);
        } else {
            assert!(result.is_empty(), "{tokens}");
        }
        assert!(pads_for(&pins(&["2", "1"]), tag, section, &package).is_empty());
        assert!(pads_for(&pins(&["-", "+"]), Some(VOLTAGE_TAP_TAG), section, &package).is_empty());
    }
    Ok(())
}

#[test]
fn probe_body_pose_and_op_amp_terminals_land_on_wires() -> TestResult {
    let mut workspace = Workspace::default();
    for (name, label, pins) in [
        ("current-1", "Id1", [("1", 16, 26), ("2", 16, 31)]),
        ("opamp-pads", "Vout", [("+", 51, 19), ("-", 56, 19)]),
    ] {
        let snapshot = with_packages(&mut workspace, name, "TINA")?;
        let probe = snapshot
            .parts
            .iter()
            .find(|p| p.label == label)
            .ok_or("missing probe")?;
        assert_eq!(
            probe.pin_places(),
            pins.map(|(pin, x, y)| (pin, Point::new(x, y)))
        );
        for (_, at) in probe.pin_places() {
            assert!(snapshot.wires.iter().any(|w| w.from == at || w.to == at));
        }
    }
    for name in ["opamp-pads", "opamp"] {
        let snapshot = with_packages(&mut workspace, name, "TINA")?;
        let op = snapshot
            .parts
            .iter()
            .find(|p| p.kind == "OpAmp")
            .ok_or("missing op-amp")?;
        assert_eq!(
            op.pin_places(),
            [
                ("In+", Point::new(36, 23)),
                ("In-", Point::new(36, 27)),
                ("Out", Point::new(44, 25)),
                ("V+", Point::new(39, 22)),
                ("V-", Point::new(39, 28))
            ]
        );
        for (_, at) in op.pin_places() {
            assert!(snapshot.wires.iter().any(|w| w.from == at || w.to == at));
        }
        if name == "opamp-pads" {
            let pads = package_pins(&snapshot, OP_AMP_TAG)
                .next()
                .ok_or("missing UA741")?;
            assert_eq!(pads, [["3"], ["2"], ["6"], ["7"], ["4"]]);
        }
    }
    Ok(())
}

#[test]
fn installed_jk_storage_maps_both_dip16_units_and_rejects_reordered_drawings() -> TestResult {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let source = fs::read(Path::new(&home).join("TINA.PCB/TINA.PDB"))?;
    let database = Document::parse(&source)?;
    let section = SectionKind::DigitalIcs;
    let mut library = SymbolLibrary::at(Some(home.into()));
    let symbol = tiara_circuit::symbol_library::stock_symbol_for_native_tag(JK_FLIP_FLOP_TAG)
        .ok_or("missing drawing")?;
    let drawing = library.pins_of(&symbol);
    for (unit, expected) in [
        (1, [["3"], ["1"], ["2"], ["15"], ["6"], ["5"], ["4"]]),
        (2, [["11"], ["13"], ["12"], ["14"], ["7"], ["9"], ["10"]]),
    ] {
        let package = PackageMapper(Pdb {
            section,
            component: "74LS112",
            footprint: "DIP16",
            unit,
        })
        .with_permutations(&database, &[])?;
        let pads = |pins: &[Pin]| pads_for(pins, Some(JK_FLIP_FLOP_TAG), section, &package);
        assert_eq!(pads(&drawing), expected);
        let mut reversed = drawing.clone();
        reversed.swap(0, 2);
        assert!(pads(&reversed).is_empty());
    }
    Ok(())
}

#[test]
fn single_latch_does_not_inherit_the_first_three_data_pads_of_the_74100() -> TestResult {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let source = fs::read(Path::new(&home).join("TINA.PCB/TINA.PDB"))?;
    let database = Document::parse(&source)?;
    let section = SectionKind::DigitalIcs;
    let mut library = SymbolLibrary::at(Some(home.into()));
    let symbol = tiara_circuit::symbol_library::stock_symbol_for_native_tag(LATCH_TAG)
        .ok_or("missing drawing")?;
    let drawing = library.pins_of(&symbol);
    assert_eq!(drawing.len(), 3);
    let package = PackageMapper(Pdb {
        section,
        component: "74100",
        footprint: "DIP24",
        unit: 1,
    })
    .with_permutations(&database, &[])?;
    assert!((1..=3).all(|n| !package.pads_by_number(n).is_empty()));
    assert!(pads_for(&drawing, Some(LATCH_TAG), section, &package).is_empty());
    Ok(())
}
