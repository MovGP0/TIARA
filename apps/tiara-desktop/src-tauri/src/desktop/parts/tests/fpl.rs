use super::*;
use tiara_format_fpl::{Fpl, Library, Record};
use tiara_format_ports::Export;

fn record(tag: &str, data: Vec<u8>) -> Record {
    Record {
        tag: tag.as_bytes().to_vec(),
        subtype: if tag == "[END_OF_FILE]" { 0 } else { 2 },
        data,
    }
}

fn text(value: &str) -> Vec<u8> {
    let utf16 = value.encode_utf16().collect::<Vec<_>>();
    let mut bytes = u32::try_from(utf16.len())
        .unwrap_or_default()
        .to_le_bytes()
        .to_vec();
    bytes.extend(utf16.into_iter().flat_map(u16::to_le_bytes));
    bytes
}

fn through_pad(records: &mut Vec<Record>, number: &str, x: f32) {
    records.push(record(
        "TPad",
        [
            text(number),
            vec![1],
            text("TOP\r\nBOTTOM\r\nIN1\r\nDRILLD\r\nDRILLT"),
        ]
        .concat(),
    ));
    for (name, radius) in [
        ("TOP", 28.0),
        ("BOTTOM", 24.0),
        ("IN1", 25.0),
        ("DRILLD", 10.0),
        ("DRILLT", 10.0),
    ] {
        let mut shape = [text(number), text(name)].concat();
        let center = if name == "BOTTOM" { x + 4.0 } else { x };
        shape.extend(
            [center, 0.0, radius, 10.0]
                .into_iter()
                .flat_map(f32::to_le_bytes),
        );
        records.push(record("TSLFilledCircle", shape));
    }
}

pub(in crate::desktop::parts) fn example(path: &Path) -> Result<(), String> {
    named_pair(path, "Pair")
}

pub(in crate::desktop) fn named_pair(path: &Path, pair: &str) -> Result<(), String> {
    let mut fields = std::array::from_fn(|_| String::new());
    fields[0] = "TINA FootPrint Library".into();
    fields[1] = "V1.0".into();
    let mut records = vec![];
    for (name, side) in [
        ("DIP", "TOP"),
        ("DIP", "BOTTOM"),
        ("Pair", "TOP"),
        ("Broken", "DRILLT"),
        ("Logo", ""),
    ] {
        let header = [
            text(if name == "Pair" { pair } else { name }),
            text("Dual row"),
            text("Body"),
            vec![0; 5],
            text(""),
            vec![0; 36],
        ]
        .concat();
        records.push(record("TFootPrint", header));
        if !side.is_empty() {
            for (number, x) in [("1", 0.0_f32), ("2", 100.0)] {
                if name == "Pair" {
                    through_pad(&mut records, number, x);
                    continue;
                }
                records.push(record(
                    "TSmdPad",
                    [text(number), vec![1], text(side)].concat(),
                ));
                let mut shape = [text(number), text(side)].concat();
                shape.extend(
                    [x, 0.0, x + 40.0, 80.0, 0.0]
                        .into_iter()
                        .flat_map(f32::to_le_bytes),
                );
                shape.push(0);
                records.push(record("TSLFilledRect", shape));
            }
        }
    }
    records.push(record("[END_OF_FILE]", vec![]));
    let library = Library {
        preamble: 0,
        version: record("[FILE_VERSION]", vec![]),
        fields,
        flags: 0,
        library: record("TFootPrintLibrary", vec![]),
        name: "Test".into(),
        records,
    };
    let mut file = fs::File::create(path).map_err(|why| why.to_string())?;
    Fpl.export(&library, &mut file)
        .map_err(|why| why.to_string())
}

#[test]
fn separate_records_and_kicad_files_survive_duplicate_names_and_reload() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("Sockets.FpL");
    example(&path)?;
    let mut db = Catalogue::default();
    let ki = db.add(files::load(&f.0.join("Sockets.pretty"), None)?)?;
    let first = db.add(files::load(&path, None)?)?;
    assert_eq!(db.footprint("Sockets:DIP")?, ki);
    assert!(db.footprint("Sockets.FpL:DIP").is_err());
    let matches = db.find("sockets.fpl dip dual", 0, true);
    assert_eq!(matches.total, 2);
    for (i, (record, side)) in [(0, "F.Cu"), (5, "B.Cu")].into_iter().enumerate() {
        let row = &matches.rows[i];
        assert_eq!(row.id, first + i);
        assert_eq!(row.record, Some(record));
        let detail = db.detail(row.id)?;
        assert_eq!(detail.record, row.record);
        let Asset::Footprint(model) = detail.asset else {
            return Err("Missing footprint".into());
        };
        assert_eq!(model.pads[0].layers, [side]);
        let json = serde_json::to_value(&model.pads[0]).map_err(|why| why.to_string())?;
        assert!(json.get("copper_faces").is_none());
        assert_eq!(model.pads[1].number, "2");
    }
    assert_eq!(db.find("#5 dip", 0, false).total, 1);
    assert!(db.add(files::load(&path, None)?).is_err());
    assert_eq!(db.items.len(), 6);
    assert!(files::load(&path, Some(("ByTable", Kind::Footprint))).is_err());
    assert_eq!(db.footprint("Sockets.FpL:Pair")?, first + 2);
    let other = f.0.join("Other.fpl");
    example(&other)?;
    db.add(files::load(&other, None)?)?;
    assert_ne!(db.footprint("Other.fpl:Pair")?, first + 2);
    fs::write(&other, b"bad").map_err(|e| e.to_string())?;
    assert!(files::load(&other, None).is_err());
    assert_eq!(db.items.len(), 11);
    Ok(())
}

#[test]
fn varying_copper_stays_one_comparable_pad_per_number_and_serializes_all_faces()
-> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("Stack.FPL");
    example(&path)?;
    let mut db = Catalogue::default();
    db.add(files::load(&path, None)?)?;
    let id = db.footprint("Stack.FPL:Pair")?;
    let Asset::Footprint(model) = db.detail(id)?.asset else {
        return Err("Missing multilayer footprint".into());
    };
    assert_eq!(db.find("Stack.FPL Pair", 0, true).total, 1);
    assert_eq!(model.pads.len(), 2);
    for pad in &model.pads {
        assert_eq!(pad.drill_mm, Some([20.0 * 0.0254; 2]));
        assert!(pad.has_shape_overrides);
        assert_eq!(pad.copper_faces.len(), 3);
        let json = serde_json::to_value(pad).map_err(|why| why.to_string())?;
        let faces = &json["copper_faces"];
        assert_eq!(faces[0]["layer"], "F.Cu");
        assert_eq!(faces[1]["layer"], "B.Cu");
        assert_eq!(faces[1]["shape"], "circle");
        assert_eq!(
            faces[1]["size_mm"],
            serde_json::json!([48.0 * 0.0254, 48.0 * 0.0254])
        );
        assert_eq!(
            faces[1]["offset_mm"],
            serde_json::json!([4.0 * 0.0254, 0.0])
        );
        assert_eq!(faces[2]["layer"], "In1.Cu");
    }
    Ok(())
}

#[test]
fn mapping_errors_are_searchable_but_never_turn_into_pad_comparisons() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("Native.FPL");
    example(&path)?;
    let mut db = Catalogue::default();
    db.add(files::load(&path, None)?)?;
    let symbol_file = f.0.join("chips.kicad_sym");
    let source = fs::read_to_string(&symbol_file).map_err(|e| e.to_string())?;
    for name in ["DIP", "Pair", "Broken", "Logo"] {
        let file = format!("{name}.kicad_sym");
        f.write(
            &file,
            &source.replace("Sockets:DIP", &format!("Native.FPL:{name}")),
        )?;
        let symbol = db.add(files::load(&f.0.join(file), None)?)?;
        let detail = db.detail(symbol)?;
        match name {
            "DIP" => {
                assert!(detail.footprint_id.is_none());
                assert!(
                    detail
                        .footprint_issue
                        .is_some_and(|s| s.contains("Multiple"))
                );
                assert!(db.compare(symbol, 1)?.check.mapping.is_some());
            }
            "Pair" => {
                let check = detail.footprint_check.ok_or("Missing comparison")?;
                assert_eq!(check.record, Some(10));
                assert_eq!(check.check.mapping.ok_or("Missing pair")?.len(), 2);
            }
            _ => {
                assert!(detail.footprint_check.is_none());
                let id = detail.footprint_id.ok_or("Missing record")?;
                let Asset::UnavailableFootprint(info) = db.detail(id)?.asset else {
                    return Err("Expected metadata only".into());
                };
                assert_eq!(info.pad_count, if name == "Logo" { 0 } else { 2 });
                assert_eq!(
                    detail.footprint_issue.as_deref(),
                    Some(info.reason.as_str())
                );
                assert_eq!(db.compare(symbol, id).err(), Some(info.reason));
                assert!(db.find(&format!("Native.FPL {name}"), 0, false).rows[0].unavailable);
                assert_eq!(db.find(name, 0, true).total, 0);
            }
        }
    }
    Ok(())
}

#[test]
fn installed_footprint_files_load_together() -> Result<(), String> {
    let Some(dir) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let mut db = Catalogue::default();
    for file in ["PACKAGE.FPL", "Infineon.FPL"] {
        let path = Path::new(&dir).join(file);
        if !path.is_file() {
            continue;
        }
        let first = db.add(files::load(&path, None)?)?;
        let rows = db.find(file, 0, false).total;
        let usable = db.find(file, 0, true).total;
        assert!(usable > 0 && usable <= rows);
        assert_eq!(db.items.len() - first, rows);
        eprintln!("{file}: {rows} entries, {usable} comparable");
        let name = if file == "PACKAGE.FPL" {
            "DIP8"
        } else {
            "PG-DIP-7"
        };
        let id = db.footprint(&format!("{file}:{name}"))?;
        let Asset::Footprint(model) = db.detail(id)?.asset else {
            return Err("Missing installed package".into());
        };
        assert!(model.pads[0].drill_mm.is_some());
        assert!(
            (model.pads[1].position_mm[0] - model.pads[0].position_mm[0] - 2.54).abs() < 0.0001
        );
    }
    Ok(())
}
