//! Synthetic dual-unit part with alias and a two-module footprint library.
use super::*;
use tiara_format_kicad_symbol::Symbols;
use tiara_format_ports::Import;

const LIB: &str = include_str!(concat!(
    env!("TIARA_TEST_FIXTURES"),
    "/KiCadLegacy/Logic.lib"
));
const DCM: &str = include_str!(concat!(
    env!("TIARA_TEST_FIXTURES"),
    "/KiCadLegacy/Logic.dcm"
));
const MODULES: &str = include_str!(concat!(
    env!("TIARA_TEST_FIXTURES"),
    "/KiCadLegacy/Sockets.mod"
));
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn fixture() -> TestResult<Fixture> {
    let f = Fixture::new()?;
    f.write("Logic.lib", LIB)?;
    f.write("Logic.dcm", DCM)?;
    f.write("Sockets.mod", MODULES)?;
    Ok(f)
}

#[test]
fn legacy_kicad_alias_is_searchable_wireable_and_portable() -> TestResult {
    let f = fixture()?;
    let db = f.0.join("db");
    let session = Store::new(db.clone());
    let first = session.import(&f.0.join("Logic.dcm"), None)?;
    let refresh = session.import(&f.0.join("Logic.lib"), None)?;
    assert_ne!(refresh, first);
    assert!(session.item(first).is_err());
    drop(session);
    for name in ["Logic.lib", "Logic.dcm"] {
        fs::remove_file(f.0.join(name))?;
    }
    let store = Store::new(db);
    let list = store.find("alias-923 alternate", 0, false, true, Some("Logic"))?;
    assert_eq!(list.total, 1);
    let id = list.rows[0].id;
    let alias = store.item(id)?;
    assert_eq!(alias.name, "DualAlt");
    let Asset::Symbol(symbol) = &alias.asset else {
        return Err("missing alias".into());
    };
    assert_eq!(symbol.field("Description"), "Alternate low current buffer");
    assert_eq!(symbol.field("Datasheet"), "https://example.invalid/alt.pdf");
    assert_eq!(placement(&alias, 1, 1)?.pins, ["1", "2"]);
    assert_eq!(placement(&alias, 2, 1)?.pins, ["3", "4"]);
    for unit in 1..=2 {
        wiring::probe_unit(&alias, unit, 1, &[], &f.0.join(format!("unit{unit}.tsm")))?;
    }
    let package = store.import(&f.0.join("Sockets.mod"), None)?;
    assert_eq!(store.detail(id)?.footprint_id, Some(package));
    let comparison = store.compare(id, package)?;
    assert_eq!(comparison.check.mapping.ok_or("no mapping")?.len(), 4);
    let mut definition = store.definition(id)?;
    let description = definition
        .fields
        .iter_mut()
        .find(|f| f.name == "Description")
        .ok_or("missing description")?;
    "Updated alias".clone_into(&mut description.value);
    let edit = serde_json::from_value(
        serde_json::json!({"action":"replace","id":id,"text":definition.text,"fields":definition.fields}),
    )?;
    let changed = store.change("Logic", refresh, &edit)?;
    let destination = f.0.join("Rewritten.kicad_sym");
    let catalogue = store.symbols()?;
    let revision = catalogue.libraries()?[0].revision;
    assert_eq!(store.item(changed.id)?.name, "DualAlt");
    catalogue.export("Logic", revision, &destination)?;
    let parts = Symbols.import(&fs::read(&destination)?)?;
    assert_eq!(parts.len(), 2);
    let edited = parts
        .iter()
        .find(|p| p.name == "DualAlt")
        .ok_or("missing alias")?;
    assert_eq!(edited.field("Description"), "Updated alias");
    assert_eq!(edited.pins, symbol.pins);
    assert_eq!(
        parts
            .iter()
            .find(|p| p.name == "DualBuffer")
            .ok_or("base")?
            .field("Description"),
        "Two independent logic buffers"
    );
    if let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") {
        let output = std::process::Command::new(cli)
            .args(["sym", "export", "svg", "--symbol", "DualAlt", "--output"])
            .arg(&f.0)
            .arg(&destination)
            .output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            f.0.read_dir()?
                .flatten()
                .any(|e| e.path().extension().is_some_and(|ext| ext == "svg"))
        );
    }
    Ok(())
}

#[test]
fn legacy_kicad_refuses_spice_and_bad_refresh_without_losing_symbols() -> TestResult {
    let f = fixture()?;
    let store = Store::new(f.0.join("db"));
    let lib = f.0.join("Logic.lib");
    let id = store.import(&lib, None)?;
    f.write(
        "Logic.dcm",
        "EESchema-DOCLIB Version 2.0\n$CMP DualAlt\nD partial",
    )?;
    assert!(
        store
            .import(&lib, None)
            .is_err_and(|e| e.contains("$ENDCMP"))
    );
    f.write("Logic.dcm", DCM)?;
    f.write(
        "Logic.lib",
        &LIB.replace("#End Library", "DEF Partial U 0 40 Y Y 1 F N\nDRAW"),
    )?;
    assert!(store.import(&lib, None).is_err());
    for name in ["Logic.lib", "driver.mod"] {
        f.write(name, "* SPICE library\n.SUBCKT Demo 1 2\nR 1 2 10\n.ENDS\n")?;
        assert!(
            store
                .import(&f.0.join(name), None)
                .is_err_and(|why| why.contains("SPICE"))
        );
    }
    assert_eq!(store.item(id)?.name, "DualBuffer");
    assert_eq!(store.find("alias-923", 0, false, true, None)?.total, 1);
    f.write("Orphan.dcm", DCM)?;
    assert!(
        store
            .import(&f.0.join("Orphan.dcm"), None)
            .is_err_and(|why| why.contains("matching"))
    );
    Ok(())
}

#[test]
fn legacy_kicad_tables_retain_nicknames_and_individual_module_names() -> TestResult {
    let f = fixture()?;
    let store = Store::new(f.0.join("db"));
    f.write("sym-lib-table",r#"(sym_lib_table (lib(name "LogicViaTable")(type "Legacy")(uri "${KIPRJMOD}/Logic.lib")))"#)?;
    f.write(
        "fp-lib-table",
        r#"(fp_lib_table (lib(name "Sockets")(type "Legacy")(uri "${KIPRJMOD}/Sockets.mod")))"#,
    )?;
    for table in ["sym-lib-table", "fp-lib-table"] {
        let id = store.import(&f.0.join(table), None)?;
        let Load::File(path, nickname, kind) = store.get()?.source(id)? else {
            return Err("missing table entry".into());
        };
        store.import(&path, Some((&nickname, kind)))?;
    }
    let list = store.find("DualBuffer", 0, false, true, Some("LogicViaTable"))?;
    let main = store.detail(list.rows[0].id)?;
    let package = main.footprint_id.ok_or("missing package")?;
    assert_eq!(store.item(package)?.name, "Demo");
    let other = store.get()?.footprint("Sockets:Other")?;
    assert_ne!(package, other);
    let Asset::Footprint(module) = store.item(other)?.asset else {
        return Err("missing module".into());
    };
    assert_eq!(module.models[0].path, "models/Other.wrl");
    assert_eq!(module.pads[0].position_mm, [-1.27, 1.27]);
    assert_eq!(module.pads.len(), 4);
    let broken = MODULES.replace("$EndMODULE Other", "$EndMODULE Other\n$MODULE Truncated");
    f.write("Broken.mod", &broken)?;
    assert!(store.import(&f.0.join("Broken.mod"), None).is_err());
    assert!(store.get()?.footprint("Broken:Demo").is_err());
    Ok(())
}

#[test]
fn legacy_kicad_folder_import_recognizes_libraries_by_header() -> TestResult {
    let f = Fixture::new()?;
    let store = Store::new(f.0.join("db"));
    let folder = f.0.join("collection");
    fs::create_dir(&folder)?;
    f.write("collection/Gates.LIB", LIB)?;
    f.write("collection/Gates.DcM", DCM)?;
    f.write("collection/Mosfet.lib", "* SPICE\n.MODEL M_A NMOS\n")?;
    f.write("collection/diode.mod", "* SPICE\n.MODEL D_A D\n")?;
    let id = store.import(&folder, None)?;
    assert_eq!(store.item(id)?.library, "Gates");
    assert_eq!(store.find("alias-923", 0, false, true, None)?.total, 1);
    fs::remove_file(folder.join("Gates.LIB"))?;
    f.write("collection/Sockets.MOD", MODULES)?;
    let package = store.import(&folder, None)?;
    assert_eq!(store.item(package)?.library, "Sockets");
    assert_eq!(store.detail(id)?.footprint_id, Some(package));
    Ok(())
}

#[test]
fn legacy_kicad_matches_official_upgrade_when_cli_is_configured() -> TestResult {
    use tiara_format_kicad_footprint::Footprints;
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let f = fixture()?;
    // Use local paths so that KiCad can find the matching sidecar.
    for (command, dest, source) in [
        ("sym", "Reference.kicad_sym", "Logic.lib"),
        ("fp", "Reference.pretty", "Sockets.mod"),
    ] {
        let output = std::process::Command::new(&cli)
            .current_dir(&f.0)
            .args([command, "upgrade", "--output", dest, source])
            .output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let parts = files::load(&f.0.join("Logic.lib"), None)?;
    let reference = Symbols.import(&fs::read(f.0.join("Reference.kicad_sym"))?)?;
    assert_eq!(parts.len(), reference.len());
    for candidate in parts {
        let Asset::Symbol(symbol) = candidate.asset else {
            return Err("missing symbol".into());
        };
        let expected = reference
            .iter()
            .find(|p| p.name == symbol.name)
            .ok_or("missing reference")?;
        assert_eq!(symbol.pins, expected.pins);
        for key in [
            "Value",
            "Description",
            "Datasheet",
            "ki_keywords",
            "Footprint",
            "ki_fp_filters",
        ] {
            assert_eq!(
                symbol.field(key),
                expected.field(key),
                "{} {key}",
                symbol.name
            );
        }
    }
    let modules = files::load(&f.0.join("Sockets.mod"), None)?;
    assert_eq!(modules.len(), 2);
    for candidate in modules {
        let Asset::Footprint(mut module) = candidate.asset else {
            return Err("missing module".into());
        };
        let mut reference = Footprints.import(&fs::read(
            f.0.join("Reference.pretty")
                .join(format!("{}.kicad_mod", module.name)),
        )?)?;
        for pad in module.pads.iter_mut().chain(&mut reference.pads) {
            pad.layers.sort();
        }
        assert_eq!(module.pads, reference.pads);
        assert_eq!(module.models, reference.models);
    }
    Ok(())
}

#[test]
fn legacy_kicad_model_paths_and_transforms_follow_the_selected_module() -> TestResult {
    use crate::desktop::parts::models::preview;
    let f = fixture()?;
    fs::create_dir(f.0.join("models"))?;
    let modules = MODULES
        .replace("Other.wrl", "Other.step")
        .replace("Of 0 0 0", "Of 5 1 4")
        .replace("Sc 1 1 1", "Sc 2 1 1");
    f.write("Sockets.mod", &modules)?;
    f.write("models/Demo.wrl",r"#VRML V2.0 utf8
        Transform { translation 1 0 0 children [Shape {
          appearance Appearance {material Material {diffuseColor 0.1 0.5 0.2 transparency 0.25}}
          geometry IndexedFaceSet {coord Coordinate {point [1 0 0,0 1 0,0 0 0]} coordIndex [0 1 2 -1]}
        }] }")?;
    f.write(
        "models/Other.step",
        include_str!("../../../../../../../crates/formats/step/tests/fixtures/two-instances.step"),
    )?;
    let mut db = Catalogue::default();
    db.add(files::load(&f.0.join("Sockets.mod"), None)?)?;
    let load = |name| -> Result<_, String> {
        let id = db.footprint(name)?;
        preview(&db.model_path(id, 0)?, db.model(id, 0)?)
    };
    let vrml = load("Sockets:Demo")?;
    let surface = &vrml.surfaces[0];
    assert!((surface.material.opacity - 0.75).abs() < 1e-8);
    assert!((surface.material.diffuse[1] - 0.5).abs() < 1e-8);
    // One point at x=1 plus translation 1, each VRML unit is 2.54 mm.
    let [x, y, z] = surface.positions[0];
    assert!(
        (x - 5.).abs() < 1e-8
            && (y - 4.0_f64.mul_add(-2.54, 1.)).abs() < 1e-8
            && (z - 4.).abs() < 1e-8
    );
    let step = load("Sockets:Other")?;
    assert_eq!(step.surfaces.len(), 2);
    // The first STEP occurrence places (2,3,5) at (17,2,5) mm. The footprint
    // doubles X, rotates clockwise by 90 degrees, then adds (5,1,4).
    assert!(
        step.surfaces
            .iter()
            .flat_map(|surface| &surface.positions)
            .any(|[x, y, z]| (x - 7.).abs() < 1e-8
                && (y + 33.).abs() < 1e-8
                && (z - 9.).abs() < 1e-8)
    );
    Ok(())
}
