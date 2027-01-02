use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Package top views in ascending pad order. A leading slash marks a low-active input.
// Keep the 44-lead assignments separate: even near-identical packages move A16.
const AS1008: &str = "NC A16 A14 A12 A7 A6 A5 A4 A3 A2 A1 A0 DQ0 DQ1 DQ2 VSS \
     DQ3 DQ4 DQ5 DQ6 DQ7 /CE A10 /OE A11 A9 A8 A13 /WE CE2 A15 VCC";
const AS2016: &str = "A4 A3 A2 A1 A0 /CE DQ0 DQ1 DQ2 DQ3 VCC VSS DQ4 DQ5 DQ6 DQ7 /WE A16 A15 A14 A13 A12 \
     NC A11 A10 A9 A8 NC DQ8 DQ9 DQ10 DQ11 VCC VSS DQ12 DQ13 DQ14 DQ15 /LB /UB /OE A7 A6 A5";
const FM18: &str = "A14 A12 A7 A6 A5 A4 A3 A2 A1 A0 DQ0 DQ1 DQ2 VSS \
     DQ3 DQ4 DQ5 DQ6 DQ7 /CE A10 /OE A11 A9 A8 A13 /WE VDD";
const FM21: &str = "A4 A3 A2 A1 A0 /CE DQ0 DQ1 DQ2 DQ3 VDD VSS DQ4 DQ5 DQ6 DQ7 /WE A16 A15 A14 A13 A12 \
     NC A11 A10 A9 A8 /ZZ DQ8 DQ9 DQ10 DQ11 VDD VSS DQ12 DQ13 DQ14 DQ15 /LB /UB /OE A7 A6 A5";
const FM22: &str = "A4 A3 A2 A1 A0 /CE DQ0 DQ1 DQ2 DQ3 VDD VSS DQ4 DQ5 DQ6 DQ7 /WE A17 A16 A15 A14 A13 \
     A12 A11 A10 A9 A8 /ZZ DQ8 DQ9 DQ10 DQ11 VDD VSS DQ12 DQ13 DQ14 DQ15 /LB /UB /OE A7 A6 A5";
const MR256: &str = "DC NC A0 A1 A2 A3 A4 /E DQ0 DQ1 VDD VSS DQ2 DQ3 /W A5 A6 A7 A8 A9 DC DC \
     DC DC A10 A11 A12 VDD VSS DC DQ4 DQ5 VDD VSS DQ6 DQ7 /G A13 A14 NC NC DC NC DC";
const MR2: &str = "A0 A1 A2 A3 A4 /E DQL0 DQL1 DQL2 DQL3 VDD VSS DQL4 DQL5 DQL6 DQL7 /W A5 A6 A7 A8 A9 \
     A10 A11 A12 A13 A14 DC DQU8 DQU9 DQU10 DQU11 VDD VSS DQU12 DQU13 DQU14 DQU15 /LB /UB /G A15 A16 A17";
const MR4: &str = "NC A19 A0 A1 A2 A3 A4 /E DQ0 DQ1 DQ2 DQ3 VDD VSS DQ4 DQ5 DQ6 DQ7 /W A5 A6 A7 A8 A9 NC NC NC \
     NC NC NC A10 A11 A12 A13 A14 DC DQ8 DQ9 DQ10 DQ11 VDD VSS DQ12 DQ13 DQ14 DQ15 /LB /UB /G A15 A16 A17 A18 NC";

fn check_package(body: &Drawing, order: &str) -> Result<(), String> {
    let pins = order.split_ascii_whitespace();
    assert_eq!(body.pins.len(), pins.clone().count());
    for (index, entry) in pins.enumerate() {
        let signal = entry.trim_start_matches('/');
        let role = match signal {
            "NC" | "DC" => "no_connect",
            "VDD" | "VCC" | "VSS" | "GND" => "power_in",
            data if data.starts_with("DQ") || data.starts_with("I/O") => "bidirectional",
            _ => "input",
        };
        let number = (index + 1).to_string();
        check(body, &number, signal, role)?;
        let pin = body.terminal(&number).ok_or("missing RAM terminal")?;
        let expected = if entry.starts_with('/') {
            "inverted"
        } else {
            "line"
        };
        assert_eq!(pin.shape, expected, "{number} {signal}");
        assert!(!pin.hidden);
        assert_eq!(pin.length_nm, 5_080_000);
    }
    Ok(())
}

#[test]
fn cern_parallel_memory_preserves_address_weights_and_byte_controls() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("parallel-memory.tsm");
    for (name, order, technology) in [
        ("AS6C1008-55SIN", AS1008, "SRAM"),
        ("AS6C2016-55ZIN", AS2016, "SRAM"),
        ("FM18W08-SG", FM18, "F-RAM"),
        ("FM21L16", FM21, "F-RAM"),
        ("FM22L16", FM22, "F-RAM"),
        ("MR256A08BYS35", MR256, "MRAM"),
        ("MR2A16AYS35", MR2, "MRAM"),
        ("MR4A16BYS35", MR4, "MRAM"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        check_package(&standard, order)?;
        check_package(&iec, order)?;
        let signals = order.split_ascii_whitespace();
        let width = signals.clone().filter(|s| s.starts_with("DQ")).count();
        let words = 1_usize << signals.filter(|s| s.starts_with('A')).count();
        let size = if words == 1 << 20 {
            format!("1M×{width}")
        } else {
            format!("{}k×{width}", words / 1024)
        };
        let range = format!("0/{}", words - 1);
        let text = labels(&iec);
        for label in [technology, "A", &size, &range] {
            assert!(text.contains(&label), "{name} {label}");
        }
        for lane in ["15…8", "7…0"] {
            assert_eq!(text.contains(&lane), width == 16, "{name}");
        }
        assert_eq!(text.contains(&"SLEEP"), order.contains("/ZZ"), "{name}");
    }
    Ok(())
}

// Ascending SOJ / SOP leads from the supplier top views. Toshiba calls pin
// 29 R/W (low to write) and numbers the data bus starting at one.
const IDT71124: &str = "A0 A1 A2 A3 /CS I/O0 I/O1 VCC GND I/O2 I/O3 /WE A4 A5 A6 A7 \
    A8 A9 A10 A11 A12 I/O4 I/O5 VCC GND I/O6 I/O7 /OE A13 A14 A15 A16";
const IS62: &str = "A14 A12 A7 A6 A5 A4 A3 A2 A1 A0 I/O0 I/O1 I/O2 GND \
    I/O3 I/O4 I/O5 I/O6 I/O7 /CE A10 /OE A11 A9 A8 A13 /WE VDD";
const MB85: &str = "A14 A12 A7 A6 A5 A4 A3 A2 A1 A0 I/O0 I/O1 I/O2 GND \
    I/O3 I/O4 I/O5 I/O6 I/O7 /CE A10 /OE A11 A9 A8 A13 /WE VCC";
const P4C: &str = "NC A16 A14 A12 A7 A6 A5 A4 A3 A2 A1 A0 I/O0 I/O1 I/O2 GND \
    I/O3 I/O4 I/O5 I/O6 I/O7 /CE1 A10 /OE A11 A9 A8 A13 /WE CE2 A15 VCC";
const TC554: &str = "A18 A16 A14 A12 A7 A6 A5 A4 A3 A2 A1 A0 I/O1 I/O2 I/O3 GND \
    I/O4 I/O5 I/O6 I/O7 I/O8 /CE A10 /OE A11 A9 A8 A13 /WE A17 A15 VDD";

#[test]
fn cern_parallel_byte_ram_preserves_selects_and_write_conditions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("parallel-byte-ram.tsm");
    for (name, order) in [
        ("IDT71124S15YGI", IDT71124),
        ("IS62C256AL-xxU", IS62),
        ("IS62LV256AL-xxU", IS62),
        ("MB85R256H", MB85),
        ("P4C1024L-xxSxx", P4C),
        ("TC554001AF-70L", TC554),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        check_package(&standard, order)?;
        check_package(&iec, order)?;
        let signals = order.split_ascii_whitespace();
        let width = signals.clone().filter(|s| s.starts_with("I/O")).count();
        let words = 1_usize << signals.filter(|s| s.starts_with('A')).count();
        let depth = words / 1024;
        let (suffix, output, write) = if order == MB85 {
            (" [FRAM]", "~{2},3EN/G4", "3,~{4}C1/G2")
        } else {
            ("", "~{2},3EN", "3C1/G2")
        };
        let title = format!("RAM {depth}k × {width}{suffix}");
        let range = format!("{depth}k−1");
        let text = labels(&iec);
        assert_eq!(text.contains(&"[LATCH]"), order == MB85, "{name}");
        let highest_bit = (words.ilog2() - 1).to_string();
        assert!(text.contains(&highest_bit.as_str()), "{name}");
        for label in ["A", "A,1D", "G3", output, write, &title, &range] {
            assert!(text.contains(&label), "{name} {label}");
        }
        assert_eq!(text.contains(&"&"), order == P4C, "{name}");
    }
    Ok(())
}
