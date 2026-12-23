use super::*;
use std::fs;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Result<Self, String> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "tiara-parts-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).map_err(|e| e.to_string())?;
        let root = Self(path.canonicalize().map_err(|e| e.to_string())?);
        root.write("sym-lib-table",r#"(sym_lib_table (lib(name "Logic")(type "KiCad")(uri "${KIPRJMOD}/chips.kicad_sym")))"#)?;
        root.write(
            "chips.kicad_sym",
            r#"(kicad_symbol_lib(version 20241209)(symbol "Gate"
            (property "Footprint" "Sockets:DIP")(property "MPN" "ABC")
            (property "Sim.Library" "test.lib")(property "Sim.Pins" "1=in 2=out")
            (symbol "Gate_1_1" (pin input line (at -5 0 0) (length 2) (name "In") (number "1"))
            (pin output line (at 5 0 180) (length 2) (name "Out") (number "2")))))"#,
        )?;
        root.write("test.lib", ".subckt Gate in out\n.ends Gate")?;
        fs::create_dir(root.0.join("Sockets.pretty")).map_err(|e| e.to_string())?;
        root.write(
            "Sockets.pretty/DIP.kicad_mod",
            r#"(footprint "DIP" (layer "F.Cu")(model "${MODELS}/body.step"))"#,
        )?;
        Ok(root)
    }
    fn write(&self, file: &str, bytes: &str) -> Result<(), String> {
        fs::write(self.0.join(file), bytes).map_err(|e| e.to_string())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn tables_search_links_and_atomic_duplicate_rejection() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut db = Catalogue::default();
    db.add(files::load(&f.0.join("sym-lib-table"), None)?)?;
    let Asset::Source(src, kind) = &db.item(0)?.asset else {
        return Err("missing table".into());
    };
    let path = files::resolve(&f.0, &src.uri, &db.variables)?;
    db.add(files::load(&path, Some((&src.nickname, *kind)))?)?;
    assert_eq!(db.find("logic abc", 0).rows[0].name, "Gate");
    assert_eq!(db.find("", 1).rows.len(), 1);
    assert_eq!(db.detail(1)?.links[0].status, "Available");
    assert_eq!(db.detail(1)?.footprint_id, None);
    let folder = f.0.join("Sockets.pretty");
    db.add(files::load(&folder, None)?)?;
    assert_eq!(db.detail(1)?.footprint_id, Some(2));
    assert!(db.detail(2)?.links[0].status.contains("MODELS"));
    db.variables.insert("MODELS".into(), f.0.clone());
    f.write("body.step", "")?;
    assert_eq!(db.detail(2)?.links[0].status, "Available");
    for bad in [
        "../bad.lib",
        "//remote/test",
        "https://example.com",
        "${MODELS}/../test.lib",
    ] {
        assert!(files::resolve(&f.0, bad, &db.variables).is_err());
    }
    assert!(db.add(files::load(&folder, None)?).is_err());
    assert_eq!(db.items.len(), 3);
    f.write("Sockets.pretty/bad.kicad_mod", "(footprint")?;
    assert!(files::load(&folder, None).is_err());
    Ok(())
}

#[test]
fn draft_library_part_keeps_metadata_and_numbered_pins() -> Result<(), String> {
    use tiara_circuit::device_catalogue::Symbol;
    use tiara_circuit::schematic_document::Point;
    let f = Fixture::new()?;
    let items = files::load(&f.0.join("chips.kicad_sym"), None)?;
    assert!(placement(&items[0], 2).is_err());
    let mut editor = crate::Editor::default();
    let placed = editor.place_model(&placement(&items[0], 1)?, Point::new(4, 5))?;
    assert_eq!(placed.parts[0].pins.len(), 2);
    assert_eq!(placed.parts[0].pins[1].name, "2");
    let path = f.0.join("gate.tsm");
    editor.save(&path)?;
    let saved = crate::Editor::default().open(&path)?;
    assert_eq!(saved.parts, placed.parts);
    let id = saved.parts[0].catalogue.as_ref().ok_or("lost metadata")?;
    let Symbol::Library {
        fields, pin_names, ..
    } = &id.symbol
    else {
        return Err("lost symbol".into());
    };
    assert_eq!(pin_names, &["In", "Out"]);
    assert!(
        fields
            .iter()
            .any(|(k, v)| k == "Sim.Pins" && v == "1=in 2=out")
    );
    assert!(editor.edit(crate::Edit::Undo {})?.parts.is_empty());
    assert_eq!(editor.edit(crate::Edit::Redo {})?.parts, placed.parts);
    Ok(())
}

#[test]
fn unpacked_libraries_keep_the_folder_alias_and_resolve_across_files() -> Result<(), String> {
    let f = Fixture::new()?;
    let folder = f.0.join("Logic.kicad_symdir");
    fs::create_dir(&folder).map_err(|why| why.to_string())?;
    f.write(
        "Logic.kicad_symdir/1.kicad_sym",
        r#"(kicad_symbol_lib(version 20260101)(symbol "Alias"(extends "Gate")))"#,
    )?;
    fs::copy(f.0.join("chips.kicad_sym"), folder.join("2.KICAD_SYM"))
        .map_err(|why| why.to_string())?;
    let items = files::load(&folder, None)?;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].library, "Logic");
    assert_eq!(placement(&items[0], 1)?.pins, ["1", "2"]);
    let table = files::load(&folder, Some(("NewName", Kind::Symbol)))?;
    assert_eq!(table[1].library, "NewName");
    f.write(
        "Logic.kicad_symdir/conflict.kicad_mod",
        "(footprint P(layer F.Cu))",
    )?;
    assert!(files::load(&folder, None).is_err());
    assert_eq!(
        files::load(&folder, Some(("Logic", Kind::Symbol)))?.len(),
        2
    );
    Ok(())
}
