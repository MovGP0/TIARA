//! Exercise the database mapper without needing an installed ODBC data source.
use super::{
    Asset, Catalogue, Fixture, cern, files,
    wiring::{probe_unit, verify_wired_styles},
};
use std::fmt::Write as _;
use tiara_circuit::{library_symbol, netlist};
use tiara_parts::database::{Binding, Display, Row, Table};

struct Assignment {
    vendor: &'static str,
    key: &'static str,
    symbol: &'static str,
    footprint: &'static str,
    contacts: usize,
    previous: usize,
}

const ROWS: [Assignment; 6] = [
    Assignment {
        vendor: "SAMTEC",
        key: "SAMTEC_CLP-128-02-L-D",
        symbol: "Connector 56 Female [alt]",
        footprint: "SAMTEC SMD:SAMTEC_CLP-128-02-X-D",
        contacts: 56,
        previous: 52,
    },
    Assignment {
        vendor: "HARTING",
        key: "HARTING_09 12 000 9905",
        symbol: "Connector 1 Male [alt]",
        footprint: "HARTING THD:HARTING_09 12 000 9905",
        contacts: 1,
        previous: 2,
    },
    Assignment {
        vendor: "SAMTEC",
        key: "SAMTEC_TLW-101-01-G-S-RA",
        symbol: "Connector 1 Male [alt]",
        footprint: "SAMTEC THD:SAMTEC_TLW-101-01-G-S-RA",
        contacts: 1,
        previous: 2,
    },
    Assignment {
        vendor: "SAMTEC",
        key: "SAMTEC_SSW-111-01-L-S",
        symbol: "Connector 11 Female [alt]",
        footprint: "SAMTEC THD:SAMTEC_SSW-111-01-X-S",
        contacts: 11,
        previous: 12,
    },
    Assignment {
        vendor: "SAMTEC",
        key: "SAMTEC_HTSW-111-23-L-S",
        symbol: "Connector 11 Male [alt]",
        footprint: "SAMTEC THD:SAMTEC_HTSW-111-23-X-S",
        contacts: 11,
        previous: 10,
    },
    Assignment {
        vendor: "SAMTEC",
        key: "SAMTEC_SSW-113-01-L-S",
        symbol: "Connector 13 Female [alt]",
        footprint: "SAMTEC THD:SAMTEC_SSW-113-01-X-S",
        contacts: 13,
        previous: 14,
    },
];

fn table(vendor: &str) -> Table {
    Table {
        prefix: vendor.into(),
        table: vendor.into(),
        key: "Part Number Nocolon".into(),
        symbol: "LibSymbol".into(),
        fields: vec![Binding {
            column: "LibFootprint".into(),
            field: "Footprint".into(),
            display: Display {
                placed: false,
                chooser: true,
                show_name: false,
                inherit: false,
            },
        }],
        exclude_bom: String::new(),
        exclude_board: String::new(),
        exclude_sim: String::new(),
    }
}

fn row(v: &Assignment, alternate: bool) -> Row {
    let (key, symbol) = if alternate {
        (format!("{} [alt]", v.key), v.symbol)
    } else {
        (v.key.to_owned(), v.symbol.trim_end_matches(" [alt]"))
    };
    Row::from([
        ("Part Number Nocolon".to_owned(), key),
        ("LibSymbol".to_owned(), format!("Connectors:{symbol}")),
        ("LibFootprint".to_owned(), v.footprint.to_owned()),
    ])
}

// Only the pad identifiers model the package. Synthetic land positions
// keep the test independent of vendor footprint libraries.
fn check_lands(f: &Fixture, v: &Assignment, symbol: &tiara_parts::Component) -> Result<(), String> {
    let (library, name) = v.footprint.split_once(':').ok_or("missing footprint")?;
    let folder = f.0.join(format!("{library}.pretty"));
    std::fs::create_dir_all(&folder).map_err(|why| why.to_string())?;
    let duplicate = v.key == "HARTING_09 12 000 9905";
    let mut land = format!(r#"(footprint "{name}" (layer "F.Cu")"#);
    for (x, number) in (1..=v.contacts).chain(duplicate.then_some(1)).enumerate() {
        write!(
            land,
            r#" (pad "{number}" smd rect (at {x} 0) (size 0.5 0.5) (layers "F.Cu"))"#
        )
        .map_err(|why| why.to_string())?;
    }
    land.push(')');
    let path = folder.join(format!("{name}.kicad_mod"));
    std::fs::write(&path, land).map_err(|why| why.to_string())?;
    let items = files::load(&path, None)?;
    let Asset::Footprint(footprint) = &cern::find(&items, name)?.asset else {
        return Err("missing footprint".into());
    };
    let mapping = symbol
        .check_pads(footprint)
        .mapping
        .ok_or("incomplete mapping")?;
    assert_eq!(mapping.len(), v.contacts);
    if duplicate {
        assert_eq!(mapping[0].number, "1");
        assert_eq!(mapping[0].indices, [0, 1]);
    }
    Ok(())
}

#[test]
fn catalogue_uses_numbered_lands_in_both_styles() -> Result<(), String> {
    let f = Fixture::new()?;
    let sources: Vec<_> = cern::library("Connectors")?
        .into_iter()
        .filter(|item| {
            ROWS.iter()
                .any(|v| v.symbol == item.name || v.symbol.trim_end_matches(" [alt]") == item.name)
        })
        .collect();
    assert_eq!(sources.len(), 10);
    for item in &sources {
        let Asset::Symbol(base) = &item.asset else {
            return Err(item.name.clone());
        };
        assert!(base.field("Footprint").is_empty());
    }
    let mut db = Catalogue::default();
    db.add(sources)?;
    let mut parts = Vec::new();
    for v in &ROWS {
        let table = table(v.vendor);
        parts.push(table.bind(&row(v, false), false)?);
        parts.push(table.bind(&row(v, true), false)?);
    }
    db.add_parts("CERN Vendors", parts)?;
    for (index, v) in ROWS.iter().enumerate() {
        for alternate in [false, true] {
            let suffix = if alternate { " [alt]" } else { "" };
            let key = format!("{}/{}{suffix}", v.vendor, v.key);
            let item = cern::find(&db.items, &key)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(item.name.clone());
            };
            assert_eq!(symbol.pins.len(), v.contacts, "{key}");
            assert_eq!(symbol.field("Footprint"), v.footprint, "{key}");
            check_lands(&f, v, symbol)?;
            let file = f.0.join(format!("bound-{index}-{alternate}.tsm"));
            let drawing = verify_wired_styles(item, 1, &file)?;
            assert_eq!(drawing.pins.len(), v.contacts, "{key}");
            for n in 1..=v.contacts {
                let pin = drawing.terminal(&n.to_string()).ok_or("lost contact")?;
                let x = if alternate && n % 2 == 0 {
                    12_700_000
                } else {
                    -5_080_000
                };
                let row = if alternate { n.div_ceil(2) } else { n };
                let y = if !alternate && v.contacts == 1 {
                    -1_270_000
                } else {
                    -2_540_000 * i32::try_from(row).map_err(|e| e.to_string())?
                };
                assert_eq!(pin.position_nm, [x, y], "{key} pad {n}");
            }
        }
    }
    Ok(())
}

// Recreate the historical pin layout with synthetic artwork. Old drawings
// live inside the saved macro and must never inherit new catalogue pins.
fn old_symbol(v: &Assignment) -> Result<String, String> {
    let name = v.symbol;
    let mut pins = String::new();
    for n in 1..=v.previous {
        let (x, angle) = if n % 2 == 1 {
            ("-5.08", 0)
        } else {
            ("12.7", 180)
        };
        let y = 254 * n.div_ceil(2);
        writeln!(
            pins,
            r#"(pin bidirectional line (at {x} -{}.{:02} {angle}) (length 5.08)
            (name "{n}") (number "{n}"))"#,
            y / 100,
            y % 100
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(format!(
        r#"(kicad_symbol_lib (version 20260101) (generator "synthetic")
      (symbol "{name}" (body_styles "Standard" "IEC 60617") (in_bom yes) (on_board yes)
        (property "Reference" "J" (at 0 2.54 0))
        (symbol "{name}_1_0" {pins})
        (symbol "{name}_1_1" (rectangle (start 0 0) (end 7.62 -5.08) (stroke (width 0.254) (type default)) (fill (type none))))
        (symbol "{name}_1_2" (circle (center 3.81 -2.54) (radius 1.27) (stroke (width 0.254) (type default)) (fill (type none))))))"#
    ))
}

#[test]
fn legacy_schematics_keep_even_retired_contacts_on_reopen() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut cases = Vec::new();
    for (index, v) in ROWS.iter().enumerate() {
        f.write("Connectors.kicad_sym", &old_symbol(v)?)?;
        let items = files::load(&f.0.join("Connectors.kicad_sym"), None)?;
        let mut db = Catalogue::default();
        db.add(items)?;
        db.add_parts(
            "CERN Vendors",
            vec![table(v.vendor).bind(&row(v, true), false)?],
        )?;
        let key = format!("{}/{} [alt]", v.vendor, v.key);
        for (binding, name) in [v.symbol, key.as_str()].into_iter().enumerate() {
            let item = cern::find(&db.items, name)?;
            for style in 1..=2 {
                let path = f.0.join(format!("legacy-{index}-{binding}-{style}.tsm"));
                let (probes, drawing) = probe_unit(item, 1, style, &[], &path)?;
                assert_eq!(drawing.pins.len(), v.previous);
                cases.push((v, path, probes, drawing));
            }
        }
    }
    // Replace the same file the old drawings came from. Exercise a fresh
    // placement in the editor before it opens the historical schematic.
    let path = f.0.join("Connectors.kicad_sym");
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Connectors.kicad_sym");
    std::fs::copy(source, &path).map_err(|why| why.to_string())?;
    let corrected = files::load(&path, None)?;
    for (v, saved, probes, original) in cases {
        let item = cern::find(&corrected, v.symbol)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err("missing replacement symbol".into());
        };
        assert_eq!(symbol.pins.len(), v.contacts);
        let mut reopened = crate::Editor::default();
        let entry = super::configured_placement(item, 1, original.style, &[])?;
        let state = reopened.place_model(
            &entry,
            tiara_circuit::schematic_document::Point::new(50, 50),
        )?;
        assert_eq!(state.parts[0].pin_places().len(), v.contacts);
        reopened.open(&saved)?;
        let resaved = saved.with_extension("reopened.tsm");
        reopened.save(&resaved)?;
        let doc = tiara_core::macro_file::read(&resaved)
            .map_err(|why| why.to_string())?
            .circuit;
        assert_eq!(
            library_symbol::embedded(&doc.parts()[0]),
            Some(&original),
            "{}",
            v.key
        );
        let nets = netlist::nets(&doc);
        assert_eq!(nets.len(), v.previous);
        for (pad, at) in probes {
            let net = nets
                .iter()
                .find(|net| net.holds(at))
                .ok_or("lost legacy wire")?;
            assert_eq!(net.pins.len(), 1);
            assert_eq!(net.pins[0].1, pad, "{}", v.key);
        }
    }
    Ok(())
}
