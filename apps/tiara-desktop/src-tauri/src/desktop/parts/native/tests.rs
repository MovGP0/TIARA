use super::super::{Asset, Store, placement};
use std::fs;
use tiara_format_ddb::{Device, Element, Library, Primitive, Record, ShortString};

fn terminal(tag: u8, x: i16, facing: u8) -> Primitive {
    let mut body = vec![0; 46];
    body[..2].copy_from_slice(&[1, tag]);
    body[19] = 32;
    body[20] = facing;
    body[21..23].copy_from_slice(&x.to_le_bytes());
    Primitive {
        kind: 100,
        version: 0x105,
        body,
    }
}

pub(in crate::desktop::parts) fn device() -> Result<Vec<u8>, String> {
    Library {
        revision: 9,
        records: vec![Record::Device {
            version: 0x105,
            device: Device {
                extra: Some(0),
                elements: vec![Element {
                    drawing: [vec![terminal(b'A', -16, 0), terminal(b'B', 16, 2)], vec![]],
                    ..Element::default()
                }],
                name: ShortString::from_text("TestSymbol").map_err(|why| why.to_string())?,
                label: ShortString::from_text("U").map_err(|why| why.to_string())?,
                ..Device::default()
            },
        }],
        trailer: vec![0x81; 550_000],
        ..Library::default()
    }
    .encode()
    .map_err(|why| why.to_string())
}

#[test]
fn original_tina_files_survive_restart_and_export_without_sources() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let root = dir.path().canonicalize().map_err(|why| why.to_string())?;
    let symbols = device()?;
    let models = b"M\xfcller\r\nLOCKED opaque\nMODEL N 43 [A]\r\n";
    for (name, bytes, format) in [
        ("Example.DDB", symbols.as_slice(), "ddb"),
        ("Example.tld", models.as_slice(), "tld"),
    ] {
        let path = root.join(name);
        fs::write(&path, bytes).map_err(|why| why.to_string())?;
        let location = root.join("db");
        let store = Store::new(location.clone());
        let first = store.import(&path, None)?;
        fs::write(&path, b"broken").map_err(|why| why.to_string())?;
        assert!(store.import(&path, None).is_err());
        fs::remove_file(path).map_err(|why| why.to_string())?;
        drop(store);
        let store = Store::new(location);
        let db = store.symbols()?;
        assert_eq!(db.format(name, first)?.extension(), format);
        assert!(db.definition(first).is_err());
        let page = store.find("Example", 0, false, true, Some(name))?;
        assert_eq!(page.total, 1);
        assert_eq!(page.rows[0].id, first);
        let item = store.item(first)?;
        if format == "tld" {
            let Asset::Symbol(component) = &item.asset else {
                return Err("Expected model.".into());
            };
            assert!(component.pins.is_empty());
            assert!(placement(&item, 1, 1).is_err());
        }
        let dest = root.join(format!("copy.{format}"));
        assert!(
            db.export(name, first, &root.join("wrong.kicad_sym"))
                .is_err()
        );
        db.export(name, first, &dest)?;
        assert_eq!(fs::read(&dest).map_err(|why| why.to_string())?, bytes);
        let copy = store.import(&dest, None)?;
        let Asset::Symbol(reopened) = store.item(copy)?.asset else {
            return Err("Expected exported symbol.".into());
        };
        let Asset::Symbol(before) = item.asset else {
            return Err("Expected original symbol.".into());
        };
        assert_eq!(before, reopened);
        db.remove(name, first)?;
        assert!(db.item(first).is_err());
    }
    Ok(())
}

#[test]
fn linked_devices_and_models_reopen_from_export_in_a_fresh_store() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let root = dir.path().canonicalize().map_err(|why| why.to_string())?;
    let target = root.join("output");
    fs::create_dir(&target).map_err(|why| why.to_string())?;
    let symbols = "Pair.ddb";
    let models = "Pair.tld";
    fs::write(root.join(symbols), device()?).map_err(|why| why.to_string())?;
    fs::write(
        root.join(models),
        b"Example\r\nSUBCKT X B A Pair:TestSymbol [Logic]\r\n",
    )
    .map_err(|why| why.to_string())?;
    let mut previous = None;
    for (number, folder) in [&root, &target].into_iter().enumerate() {
        let store = Store::new(root.join(format!("catalogue-{number}")));
        let ddb = store.import(&folder.join(symbols), None)?;
        let tld = store.import(&folder.join(models), None)?;
        let item = store.item(tld)?;
        assert_eq!(placement(&item, 1, 1)?.pins.len(), 2);
        let Asset::Symbol(part) = item.asset else {
            return Err("Expected a mapped device.".into());
        };
        assert_eq!(part.field("TINA.Model"), "X");
        assert_eq!(part.field("TINA.Symbol"), "Pair:TestSymbol");
        assert_eq!(part.pins.len(), 2);
        if let Some(original) = previous.take() {
            assert_eq!(part, original);
        } else {
            store
                .symbols()?
                .export(symbols, ddb, &target.join(symbols))?;
            store.symbols()?.export(models, tld, &target.join(models))?;
            previous = Some(part);
        }
    }
    Ok(())
}

#[test]
fn conversion_round_trip_preserves_terminal_identities_and_requires_approval() -> Result<(), String>
{
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let root = dir.path().canonicalize().map_err(|why| why.to_string())?;
    let source = root.join("Pair.ddb");
    fs::write(&source, device()?).map_err(|why| why.to_string())?;
    let store = Store::new(root.join("db"));
    let first = store.import(&source, None)?;
    let db = store.symbols()?;
    let terminals = |id| {
        let item = store.item(id)?;
        assert_eq!(placement(&item, 1, 1)?.pins.len(), 2);
        let Asset::Symbol(part) = item.asset else {
            return Err("Expected symbol.".to_owned());
        };
        Ok(part
            .pins
            .iter()
            .map(|p| (p.number.clone(), p.name.clone(), p.position_nm))
            .collect::<Vec<_>>())
    };
    let expected = terminals(first)?;
    assert_eq!(expected[0].1, "A");
    assert_eq!(expected[1].1, "B");
    let mut revision = first;
    for (name, target, filename) in [
        ("Pair.ddb", "kicad_sym", "Copy.kicad_sym"),
        ("Copy", "ddb", "back.ddb"),
    ] {
        let target = crate::desktop::parts::LibraryFormat::parse(target)?;
        let report = db.preview(name, revision, target)?;
        assert_eq!(report.count, 1);
        assert!(!report.warnings.is_empty());
        assert!(
            db.preview(name, revision, crate::desktop::parts::LibraryFormat::Tld)
                .is_err()
        );
        assert!(db.preview(name, revision + 1, target).is_err());
        let dest = root.join(filename);
        assert!(
            db.export_as(name, revision, &dest, Some((target, false)))
                .is_err()
        );
        assert!(!dest.exists());
        db.export_as(name, revision, &dest, Some((target, true)))?;
        assert!(
            db.export_as(name, revision, &dest, Some((target, true)))
                .is_err()
        );
        revision = store.import(&dest, None)?;
        assert_eq!(terminals(revision)?, expected);
    }
    Ok(())
}

mod altium;
