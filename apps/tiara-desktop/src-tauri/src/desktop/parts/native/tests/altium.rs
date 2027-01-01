use super::{Asset, Store, fs, placement};
use flate2::{Compression, write::ZlibEncoder};
use std::io::{Cursor, Write};
use std::path::Path;

const LIBRARY: &str = r#"(kicad_symbol_lib (version 20241209)(generator "TIARA")
(symbol "ZPair" (property "Reference" "U")(property "Value" "ZPair")
(symbol "ZPair_1_1"
  (rectangle(start -2.54 1.27)(end 2.54 -1.27)(stroke(width 0.254)(type solid))(fill(type none)))
  (pin input line(at -5.08 0 0)(length 2.54)(name "2")(number "1"))
  (pin output line(at 5.08 0 180)(length 2.54)(name "OUT")(number "2"))))
(symbol "APair" (extends "ZPair")(property "Value" "APair")))"#;

fn integrated(file: &Path, library: &[u8]) -> std::io::Result<()> {
    let mut container = cfb::CompoundFile::create(Cursor::new(Vec::new()))?;
    container.create_storage("/SchLib")?;
    let mut compressed = ZlibEncoder::new(vec![2], Compression::fast());
    compressed.write_all(library)?;
    container
        .create_stream("/SchLib/0.SchLib")?
        .write_all(&compressed.finish()?)?;
    container.create_storage("/PCBLib")?;
    container
        .create_stream("/PCBLib/0.PcbLib")?
        .write_all(b"opaque footprint bytes")?;
    fs::write(file, container.into_inner().into_inner())
}

fn check(store: &Store, library: &str) -> Result<(), String> {
    for name in ["APair", "ZPair"] {
        let id = store
            .symbols()?
            .lookup(library, name)?
            .ok_or("Missing part")?;
        let item = store.item(id)?;
        assert_eq!(placement(&item, 1, 1)?.pins.len(), 2);
        let Asset::Symbol(part) = item.asset else {
            return Err("Missing symbol".into());
        };
        let pins = part
            .pins
            .into_iter()
            .map(|p| (p.number, p.name, p.position_nm, p.electrical))
            .collect::<Vec<_>>();
        assert_eq!(
            pins,
            [
                ("1".into(), "2".into(), [-5_080_000, 0], "input".into()),
                ("2".into(), "OUT".into(), [5_080_000, 0], "output".into())
            ]
        );
    }
    Ok(())
}

#[test]
fn altium_import_placement_native_backup_and_kicad_round_trip() -> Result<(), String> {
    let io = |why: std::io::Error| why.to_string();
    let dir = tempfile::tempdir().map_err(io)?;
    let root = dir.path().canonicalize().map_err(io)?;
    let store = Store::new(root.join("db"));
    let source = root.join("Source.kicad_sym");
    fs::write(&source, LIBRARY).map_err(io)?;
    let revision = store.import(&source, None)?;
    let db = store.symbols()?;
    let report = db.preview(
        "Source",
        revision,
        crate::desktop::parts::LibraryFormat::SchLib,
    )?;
    assert_eq!(report.count, 2);
    assert!(!report.warnings.is_empty());
    let schlib = root.join("Schematic.SchLib");
    assert!(
        db.export_as(
            "Source",
            revision,
            &schlib,
            Some((crate::desktop::parts::LibraryFormat::SchLib, false))
        )
        .is_err()
    );
    assert!(!schlib.exists());
    db.export_as(
        "Source",
        revision,
        &schlib,
        Some((crate::desktop::parts::LibraryFormat::SchLib, true)),
    )?;
    integrated(
        &root.join("Integrated.IntLib"),
        &fs::read(&schlib).map_err(io)?,
    )
    .map_err(io)?;
    for (name, ext, copy) in [
        ("Schematic.SchLib", "schlib", "Separate"),
        ("Integrated.IntLib", "intlib", "Packed"),
    ] {
        let file = root.join(name);
        let bytes = fs::read(&file).map_err(io)?;
        let first = store.import(&file, None)?;
        fs::remove_file(file).map_err(io)?;
        assert_eq!(db.format(name, first)?.extension(), ext);
        check(&store, name)?;
        assert_eq!(store.find("ZPair", 0, false, true, Some(name))?.total, 1);
        let backup = root.join(format!("backup.{ext}"));
        db.export(name, first, &backup)?;
        assert_eq!(bytes, fs::read(backup).map_err(io)?);
        let target = root.join(format!("{copy}.kicad_sym"));
        assert_eq!(
            db.preview(name, first, crate::desktop::parts::LibraryFormat::KiCad)?
                .count,
            2
        );
        db.export_as(
            name,
            first,
            &target,
            Some((crate::desktop::parts::LibraryFormat::KiCad, true)),
        )?;
        store.import(&target, None)?;
        check(&store, copy)?;
    }
    Ok(())
}
