use super::{DEFAULT_LIBRARY, SymbolLibrary, file_for, read_drawings, read_pins};
use crate::device_catalogue::Symbol;

fn installed() -> Option<std::path::PathBuf> {
    std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
}

#[test]
fn installed_comparator_triangle_and_leads_share_the_terminal_coordinate_system() {
    let Some(root) = installed() else {
        return;
    };
    let mut library = SymbolLibrary::at(Some(root));
    for (name, left, right, pin_count) in [
        ("Comparator5CO-TI", -24, 24, 5),
        ("TLV3401", -16, 32, 5),
        ("TLV3501", -16, 32, 6),
    ] {
        let drawing = library
            .drawing_of(&Symbol::Stored {
                library: "TEXAS".into(),
                device: name.into(),
            })
            .unwrap();
        let polygon = drawing
            .figures
            .iter()
            .find_map(|figure| match figure {
                crate::ddb_device::Figure::Polygon(polygon) => Some(polygon),
                _ => None,
            })
            .unwrap();
        assert_eq!(polygon.points.len(), 3, "{name}");
        assert!(
            polygon
                .points
                .contains(&crate::ddb_device::Place { x: left, y: -24 })
        );
        assert!(
            polygon
                .points
                .contains(&crate::ddb_device::Place { x: left, y: 24 })
        );
        assert!(
            polygon
                .points
                .contains(&crate::ddb_device::Place { x: right, y: 0 })
        );
        assert_eq!(drawing.pins.len(), pin_count);
        for pin in &drawing.pins {
            let at = crate::ddb_device::Place {
                x: i16::try_from(pin.offset.x * 8).unwrap(),
                y: i16::try_from(pin.offset.y * 8).unwrap(),
            };
            assert!(drawing.figures.iter().any(|figure| matches!(figure, crate::ddb_device::Figure::Shape(shape) if shape.from == at)), "{name}: {} lead", pin.name);
        }
    }
}

#[test]
fn library_visits_discover_roots_and_held_drawings_without_caching_unselected_tables()
-> std::io::Result<()> {
    use std::{collections::BTreeMap, fs};
    let root = std::env::temp_dir().join(format!("tiara-ddb-visit-{}", std::process::id()));
    fs::create_dir(&root)?;
    let migrated = root.join("migrated");
    fs::create_dir(&migrated)?;
    let files = [
        root.join("Acme.Ddb"),
        root.join("notes.txt"),
        migrated.join("ACME.ddb"),
        migrated.join("Logic.DDB"),
    ];
    for path in &files {
        fs::write(path, [])?;
    }
    let folder = root.join("Directory.ddb");
    fs::create_dir(&folder)?;
    let mut symbols = SymbolLibrary::with_user_catalogue(Some(root.clone()), migrated.clone());
    assert_eq!(symbols.library_names(), ["Acme", DEFAULT_LIBRARY, "Logic"]);
    let generated = Symbol::Automatic(vec!["A".into(), "B".into()]);
    let Some(drawing) = symbols.drawing_of(&generated) else {
        return Err(std::io::Error::other("missing generated drawing"));
    };
    symbols.read.insert(
        "buffers".into(),
        BTreeMap::from([("42".into(), drawing.clone())]),
    );
    let mut other = drawing.clone();
    other.designator = "Comparator".into();
    symbols.read.insert(
        "logic".into(),
        BTreeMap::from([("42".into(), other.clone())]),
    );
    let mut visited = Vec::new();
    symbols.visit_libraries(|name, table| {
        visited.push(name.to_owned());
        if name == "buffers" {
            assert_eq!(table.get("42"), Some(&drawing));
        } else if name == "Logic" {
            assert_eq!(table.get("42"), Some(&other));
        }
    });
    assert_eq!(visited, ["Acme", "buffers", DEFAULT_LIBRARY, "Logic"]);
    assert!(!symbols.has_read(DEFAULT_LIBRARY));
    assert!(!symbols.has_read("Acme"));
    assert_eq!(symbols.cached_drawing_of(&generated), Some(&drawing));
    for path in &files {
        fs::remove_file(path)?;
    }
    fs::remove_dir(folder)?;
    fs::remove_dir(migrated)?;
    fs::remove_dir(root)?;
    Ok(())
}

#[test]
fn component_catalogue_and_ddb_libraries_have_separate_cache_identity() {
    let fixture = super::SymbolDrawing {
        designator: "Owned".into(),
        figures: Vec::new(),
        pins: Vec::new(),
    };
    let mut library = SymbolLibrary::holding(
        "clcf.cat",
        std::collections::BTreeMap::from([("10000".into(), fixture.clone())]),
    );
    assert!(library.drawing_of(&Symbol::Component(10000)).is_none());
    let stored = Symbol::Stored {
        library: "clcf.cat".into(),
        device: "10000".into(),
    };
    assert_eq!(library.drawing_of(&stored), Some(fixture));
    let Some(root) = installed() else {
        return;
    };
    let mut library = SymbolLibrary::at(Some(root));
    assert!(library.drawing_of(&Symbol::Component(10000)).is_some());
    let missing = Symbol::Stored {
        library: "clcf.cat".into(),
        device: "10000".into(),
    };
    assert!(library.drawing_of(&missing).is_none());
    assert!(library.cached_drawing_of(&missing).is_none());
}

#[test]
fn canonical_stock_geometry_is_not_the_first_rotated_variant() {
    let Some(root) = installed() else {
        return;
    };
    let mut library = SymbolLibrary::at(Some(root));
    for device in ["9", "10", "11", "13", "14", "15", "16"] {
        let drawing = library
            .drawing_of(&Symbol::Default(device.into()))
            .expect("stock drawing");
        assert_eq!(drawing.pins.len(), 2, "device {device}");
        assert_eq!(
            drawing.pins[0].offset,
            crate::schematic_document::Point::new(0, 0)
        );
        assert_eq!(
            drawing.pins[1].offset,
            crate::schematic_document::Point::new(5, 0),
            "device {device}"
        );
    }
}

#[test]
fn stock_aliases_match_the_installed_registry_codes_and_device_labels() {
    let Some(root) = installed() else {
        return;
    };
    let registry =
        crate::component_registry::Registry::read(&crate::component_registry::file_in(&root));
    for id in [
        "id_component_ground",
        "id_component_resistor",
        "id_component_capacitor",
        "id_component_inductor",
        "id_component_coupled_inductors",
        "id_component_voltage_source",
        "id_component_current_source",
        "id_component_voltage_generator",
        "id_component_current_generator",
    ] {
        let entry = registry
            .groups()
            .iter()
            .flat_map(|group| &group.entries)
            .find(|entry| entry.id == id)
            .expect("registry entry");
        assert_eq!(
            super::stock_symbol(&entry.caption()),
            Some(Symbol::Default(entry.code.to_string())),
            "{id}"
        );
    }
    let mut container = crate::obss::Container::open(std::io::BufReader::new(
        std::fs::File::open(file_for(&root, DEFAULT_LIBRARY).unwrap()).unwrap(),
    ))
    .unwrap();
    let devices = crate::ddb_device::read_all(&mut container).unwrap();
    for (id, label) in [
        ("2", "GND"),
        ("9", "R"),
        ("10", "C"),
        ("11", "L"),
        ("12", "M"),
        ("13", "IS"),
        ("14", "VS"),
        ("15", "IG"),
        ("16", "VG"),
    ] {
        assert_eq!(
            devices
                .iter()
                .find(|device| device.name == id)
                .unwrap()
                .label,
            label,
            "device {id}"
        );
    }
    assert!(super::stock_symbol("not a stock component").is_none());
}

#[test]
fn native_fallback_preserves_library_precedence_and_catalogue_identity() {
    let mut library = SymbolLibrary::at(None);
    let resistor = library.native_drawing(0x020a).unwrap();
    assert_eq!(library.cached_native_drawing(0x020a), Some(&resistor));
    assert!(library.drawing_of(&Symbol::Default("9".into())).is_none());
    assert!(library.native_drawing(0x020d).is_none());
    let mut custom = resistor;
    custom.pins[1].offset.x = 7;
    let mut supplied =
        SymbolLibrary::holding(DEFAULT_LIBRARY, [("9".into(), custom.clone())].into());
    assert_eq!(supplied.native_drawing(0x020a).as_ref(), Some(&custom));
    assert_eq!(supplied.cached_native_drawing(0x020a), Some(&custom));
}

#[test]
fn canonical_stock_pins_meet_the_independent_native_rlc_wire_endpoints() {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let document = crate::schematic_file::read(&path).unwrap();
    let mut library = SymbolLibrary::at(installed());
    for (kind, from, to) in [
        ("R", (19, 19), (24, 19)),
        ("L", (26, 19), (31, 19)),
        ("C", (33, 19), (33, 24)),
        ("VG", (19, 19), (19, 24)),
    ] {
        let mut part = document
            .parts()
            .iter()
            .find(|part| part.kind == kind)
            .unwrap()
            .clone();
        part.pins = library
            .native_drawing(document.native_component_class(part.id).unwrap())
            .unwrap()
            .pins;
        let points = part
            .pin_places()
            .into_iter()
            .map(|(_, point)| point)
            .collect::<Vec<_>>();
        assert_eq!(
            points,
            vec![
                crate::schematic_document::Point::new(from.0, from.1),
                crate::schematic_document::Point::new(to.0, to.1)
            ],
            "{kind}"
        );
        assert!(
            document
                .wires()
                .iter()
                .any(|wire| wire.from == points[1] || wire.to == points[1]),
            "{kind} second terminal must meet an original wire"
        );
    }
}

#[test]
fn without_an_installation_nothing_has_pins_and_nothing_breaks() {
    let mut library = SymbolLibrary::at(None);
    assert!(
        library
            .pins_of(&Symbol::Default("10".to_owned()))
            .is_empty()
    );
    assert!(
        library
            .drawing_of(&Symbol::Default("10".to_owned()))
            .is_none()
    );
    assert!(
        library
            .pins_of(&Symbol::Stored {
                library: "DAC".to_owned(),
                device: "DAC8411".to_owned(),
            })
            .is_empty()
    );
}

#[test]
fn a_symbol_the_original_draws_itself_is_never_looked_up() {
    let mut library = SymbolLibrary::at(installed());
    assert!(
        library
            .pins_of(&Symbol::Drawn("<AutoShape>".to_owned()))
            .is_empty()
    );
    // And nothing was read to find that out.
    assert!(!library.has_read(DEFAULT_LIBRARY));
}

#[test]
fn a_library_is_read_once_and_kept() {
    let Some(installation) = installed() else {
        return;
    };
    let mut library = SymbolLibrary::at(Some(installation));
    assert!(!library.has_read(DEFAULT_LIBRARY));

    let first = library.pins_of(&Symbol::Default("10".to_owned()));
    assert!(library.has_read(DEFAULT_LIBRARY));
    let again = library.pins_of(&Symbol::Default("10".to_owned()));
    assert_eq!(first, again);
}

#[test]
fn a_two_terminal_part_has_two_pins_five_squares_apart() {
    let Some(installation) = installed() else {
        return;
    };
    let mut library = SymbolLibrary::at(Some(installation));
    // Device 10 of DEVICES.DDB is a two-terminal part whose pins sit
    // at (0, 0) and (40, 0) in its own units - five squares.
    let pins = library.pins_of(&Symbol::Default("10".to_owned()));
    assert_eq!(pins.len(), 2);
    let across = (pins[0].offset.x - pins[1].offset.x).abs();
    let down = (pins[0].offset.y - pins[1].offset.y).abs();
    assert_eq!(across.max(down), 5);
    assert_eq!(across.min(down), 0);
}

#[test]
fn a_library_is_found_whatever_case_its_name_is_written_in() {
    let Some(installation) = installed() else {
        return;
    };
    // The catalogue writes `TinaICs`, the file is `TINAICS.DDB`.
    let found = file_for(&installation, "tinaics");
    assert!(found.is_some());
    assert_eq!(found, file_for(&installation, "TINAICS"));
    assert_eq!(file_for(&installation, "no such library"), None);
}

#[test]
fn a_library_file_is_found_without_an_installed_copy() {
    let installation = std::env::temp_dir().join(format!(
        "tiara-symbol-file-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&installation);
    std::fs::create_dir_all(&installation).unwrap();
    std::fs::write(installation.join("not-a-library.txt"), []).unwrap();
    let expected = installation.join("TinaICs.DDB");
    std::fs::write(&expected, []).unwrap();

    assert_eq!(file_for(&installation, "tinaics"), Some(expected));
    assert_eq!(file_for(&installation, "missing"), None);
    assert_eq!(file_for(&installation.join("absent"), "tinaics"), None);

    let _ = std::fs::remove_dir_all(&installation);
}

#[test]
fn a_named_library_gives_a_chip_its_pins() {
    let Some(installation) = installed() else {
        return;
    };
    let mut library = SymbolLibrary::at(Some(installation));
    // DAC8411 is in `dac.ddb`, and the catalogue would name that
    // library `dac` whatever case the file uses.
    let pins = library.pins_of(&Symbol::Stored {
        library: "DAC".to_owned(),
        device: "DAC8411".to_owned(),
    });
    assert!(!pins.is_empty(), "DAC8411 should carry pins");
    let names: Vec<&str> = pins.iter().map(|pin| pin.name.as_str()).collect();
    assert!(pins.iter().any(|pin| pin.name == "D0"), "{names:?}");
}

#[test]
fn a_device_the_library_does_not_carry_has_no_pins() {
    let Some(installation) = installed() else {
        return;
    };
    let mut library = SymbolLibrary::at(Some(installation));
    assert!(
        library
            .pins_of(&Symbol::Default("no such device".to_owned()))
            .is_empty()
    );
}

#[test]
fn every_device_in_the_default_library_reads_its_pins() {
    let Some(installation) = installed() else {
        return;
    };
    let Some(file) = file_for(&installation, DEFAULT_LIBRARY) else {
        return;
    };
    let table = read_pins(&file);
    assert!(table.len() > 200, "only {} devices", table.len());
    // Most of them have pins; the ones that do not are the pieces of
    // drawing that carry none.
    let with_pins = table.values().filter(|pins| !pins.is_empty()).count();
    assert!(with_pins * 2 > table.len(), "only {with_pins} carry pins");
}

#[test]
fn installed_symbols_keep_non_pin_geometry() {
    let Some(installation) = installed() else {
        return;
    };
    let Some(file) = file_for(&installation, DEFAULT_LIBRARY) else {
        return;
    };
    let drawings = read_drawings(&file);
    let drawing = drawings.get("10").expect("device 10");

    assert!(!drawing.pins.is_empty());
    assert!(
        drawing
            .figures
            .iter()
            .any(|figure| !matches!(figure, crate::ddb_device::Figure::Pin { .. }))
    );
}

#[test]
fn native_dc_current_source_pin_order() {
    use crate::schematic_document::Point;
    let fallback = super::native_fallback(0x020e).unwrap();
    let pins = &fallback.pins;
    assert_eq!(pins.len(), 2);
    assert_eq!(
        (pins[0].name.as_str(), pins[0].offset),
        ("1", Point::new(0, 0))
    );
    assert_eq!(
        (pins[1].name.as_str(), pins[1].offset),
        ("2", Point::new(5, 0))
    );
    if let Some(root) = installed() {
        let mut library = SymbolLibrary::at(Some(root));
        let original = library.drawing_of(&Symbol::Default("13".into())).unwrap();
        assert_eq!(&original.pins, pins);
    }
}
