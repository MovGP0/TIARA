use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

const SPI: &str = "MB85AS8MTPW-G-KBAERE1";
const SMALL: &str = "MB85R1001A";
const LARGE: &str = "MB85R4001A";
const I2C: &str = "MB85RC64TAPNF";

// Supplier pin tables, page 2 of each sheet. A leading slash denotes
// native inversion. The Type A drawing is a bottom view, mirrored here
// to follow the CERN footprint's top-side ball numbering.
const TYPE_A: &str = "VSS VSS VSS VSS SI/SO SCK /CS VSS VSS VDD VSS";
const TSOP: &str = "A11 A9 NC A8 A13 /WE CE2 A15 NC VDD NC NC \
    VSS NC NC VDD NC A16 A14 A12 A7 A6 A5 A4 \
    A3 A2 VSS A1 A0 NC NC NC I/O1 I/O2 I/O3 NC \
    VDD I/O4 I/O5 I/O6 I/O7 I/O8 NC /CE1 A10 VSS NC /OE";
const SOP: &str = "A0 A1 A2 VSS SDA SCL WP VDD";

fn verify_package(body: &Drawing, name: &str) -> Result<(), String> {
    let order = match name {
        SPI => TYPE_A,
        I2C => SOP,
        _ => TSOP,
    };
    assert_eq!(body.pins.len(), order.split_ascii_whitespace().count());
    for (i, pin) in order.split_ascii_whitespace().enumerate() {
        let pad = if name == SPI {
            [
                "A1", "A2", "A3", "B1", "B3", "C3", "D1", "D3", "E1", "E2", "E3",
            ][i]
                .to_owned()
        } else {
            (i + 1).to_string()
        };
        let signal = match (name, i + 1) {
            (LARGE, 9) => "A18",
            (LARGE, 17) => "A17",
            (LARGE, 30..=32) => "DNU/VSS",
            _ => pin.trim_start_matches('/'),
        };
        let role = match signal {
            "VDD" | "VSS" | "DNU/VSS" => "power_in",
            "SI/SO" | "SDA" => "bidirectional",
            "NC" => "free",
            s if s.starts_with("I/O") => "bidirectional",
            _ => "input",
        };
        let shape = match signal {
            "SCK" | "SCL" => "clock",
            _ if pin.starts_with('/') => "inverted",
            _ => "line",
        };
        check(body, &pad, signal, role)?;
        let terminal = body.terminal(&pad).ok_or("lost MB85 pin")?;
        assert_eq!(terminal.shape, shape, "{name} {pad}");
        assert_eq!(terminal.length_nm, 5_080_000);
        assert!(!terminal.hidden);
    }
    Ok(())
}

#[test]
fn cern_mb85_preserves_serial_buses_and_parallel_pin_exceptions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("mb85.tsm");
    for (name, capacity, interface, detail) in [
        (SPI, "1M × 8", "SPI", "3-WIRE"),
        (SMALL, "128K × 8", "A", "16"),
        (LARGE, "512K × 8", "A", "18"),
        (I2C, "8K × 8", "I²C", "PROTECT"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let description = symbol.field("Description");
        assert!(description.contains(name));
        assert_eq!(description.starts_with("Not recommended,"), name == SPI);
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        verify_package(&standard, name)?;
        verify_package(&iec, name)?;
        let marks = labels(&iec);
        assert_eq!(marks.contains(&"ADDR"), name == I2C);
        let storage = if name == SPI { "ReRAM" } else { "FRAM" };
        for mark in [storage, capacity, interface, detail] {
            assert!(marks.contains(&mark), "{name} {mark}");
        }
        if matches!(name, SMALL | LARGE) {
            for mark in ["&", "EN", "READ", "WRITE", "D", "0", "3.0–3.6 V"] {
                assert!(marks.contains(&mark), "{name} {mark}");
            }
        }
    }
    Ok(())
}
