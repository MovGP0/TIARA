//! Signed DC checks using owned records at the native migration boundaries.
use std::io::Cursor;
use tiara_circuit::obss::Container;
use tiara_circuit::schematic_document::{Point, Sheet, WireKind};
use tiara_circuit::schematic_file::{place_stock, read_bytes_with_symbols};
use tiara_circuit::spice_netlist::{native_operating_point, node_at};
use tiara_circuit::symbol_library::SymbolLibrary;
use tiara_simulation::dc_solver::operating_point;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const CURRENT: u16 = 0x020e;
const VOLTAGE: u16 = 0x020f;

fn legacy_source(tag: u16, revision: u16, level: f64, resistance: f64) -> TestResult<Vec<u8>> {
    let fixture = include_bytes!(concat!(env!("TIARA_TEST_FIXTURES"), "/analog/current.tsc"));
    let mut container = Container::open(Cursor::new(fixture))?;
    let records = container.records()?;
    let source = records
        .iter()
        .find(|r| r.tag == tag)
        .ok_or("Missing source")?;
    let mut body = container.read(*source)?[..8].to_vec();
    body.extend([3, 3, b'X', b'1', 0]); // caption direction differs from the body
    body.extend([0, 0, 0]);
    if revision >= 0x34 {
        body.extend([1, 0]);
    }
    body.extend([1, 0]);
    if revision >= 0x35 {
        body.push(0);
    }
    body.extend([0; 5]);
    if revision < 0x2a {
        body.extend([0xff; 22]);
    } else {
        body.extend([0; 2]);
    }
    if revision >= 0x24 {
        body.extend([0; 4]);
        if revision >= 0x35 {
            body.push(0);
        }
    }
    if revision >= 0x25 {
        body.extend([0; 4]);
    }
    if revision >= 0x34 {
        body.extend([0; 5]);
    }
    if revision >= 0x27 {
        body.extend([0; 21]);
    }
    if revision >= 0x28 {
        body.extend([1, 0]);
    }
    if revision >= 0x2b {
        body.extend([0; 4]);
    }
    if revision >= 0x2c {
        body.extend([0; 2]);
    }
    if revision >= 0x35 {
        body.push(1);
    }
    body.extend(level.to_le_bytes());
    if revision >= 0x22 {
        if revision >= 0x35 {
            body.push(0);
        }
        body.extend(resistance.to_le_bytes());
        if tag == CURRENT && revision >= 0x26 {
            body.push(0);
        }
    }
    if revision >= 0x35 {
        body.extend([0, 1, 0, 0]);
    } else {
        body.extend([1, 0]);
    }
    let mut bytes = fixture[..usize::try_from(records[0].next())?].to_vec();
    bytes.extend(tag.to_le_bytes());
    bytes.extend(revision.to_le_bytes());
    bytes.extend(u32::try_from(body.len())?.to_le_bytes());
    bytes.extend(body);
    bytes.extend(&fixture[fixture.len() - 8..]);
    Ok(bytes)
}

fn loaded_voltage(tag: u16, revision: u16, level: f64, resistance: f64) -> TestResult<f64> {
    let mut symbols = SymbolLibrary::at(None);
    let bytes = legacy_source(tag, revision, level, resistance)?;
    let mut sheet = Sheet::holding(read_bytes_with_symbols(&bytes, &mut symbols)?);
    let source = &sheet.document().parts()[0];
    let pin = |name| {
        source
            .pin_places()
            .into_iter()
            .find_map(|(key, at)| (key == name).then_some(at))
            .ok_or("Missing terminal")
    };
    let (tap, reference) = if tag == CURRENT {
        (pin("2")?, pin("1")?)
    } else {
        (pin("+")?, pin("-")?)
    };
    let load = Point::new(40, 50);
    place_stock(&mut sheet, &mut symbols, "R", load, "1000")?;
    for location in [reference, Point::new(45, 50)] {
        place_stock(&mut sheet, &mut symbols, "GND", location, "")?;
    }
    assert!(sheet.draw_wire(tap, load, WireKind::Wire).is_some());
    let document = sheet.project_document();
    let node = node_at(&document, tap).ok_or("Missing tap")?;
    let deck = native_operating_point(&document, "Legacy source into 1 kΩ")?;
    let table = operating_point(&deck)?;
    Ok(table
        .column(&format!("V({node})"))
        .ok_or("Missing load voltage")?[0])
}

#[test]
fn legacy_dc_resistance_defaults_and_signed_load_voltage() -> TestResult {
    for revision in 0x1a..0x36 {
        for sign in [-1., 1.] {
            let current = sign * 0.003;
            let voltage = sign * 3.;
            let expected = if revision < 0x26 {
                voltage
            } else {
                current * (1000. * 500. / 1500.)
            };
            let actual = loaded_voltage(CURRENT, revision, current, 500.)?;
            assert!(
                (actual - expected).abs() < 1e-10,
                "IS {revision:#x}: {actual} vs {expected}"
            );
            if revision < 0x2a {
                let expected = if revision < 0x22 {
                    voltage
                } else {
                    voltage * 1000. / 1500.
                };
                let actual = loaded_voltage(VOLTAGE, revision, voltage, 500.)?;
                assert!(
                    (actual - expected).abs() < 1e-10,
                    "VS {revision:#x}: {actual} vs {expected}"
                );
            }
        }
    }
    Ok(())
}
