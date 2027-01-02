use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending SOIC lead order. EPCQ-A requires NC leads open, while
// older EPCS and EPCQ permit either supply on their unused leads.
const QA1: &str = "VCC(DATA3) VCC /RESET NC NC NC /CS DATA1 VCC(DATA2) GND NC NC NC NC DATA0 DCLK";
const QA4: &str = "DATA3 VCC /RESET NC NC NC /CS DATA1 DATA2 GND NC NC NC NC DATA0 DCLK";
const Q1: &str = "VCC(DATA3) VCC NC NC NC NC /CS DATA1 VCC(DATA2) GND NC NC NC NC DATA0 DCLK";
const Q4: &str = "DATA3 VCC NC NC NC NC /CS DATA1 DATA2 GND NC NC NC NC DATA0 DCLK";
const S16: &str = "VCC VCC NC NC NC NC /CS DATA VCC GND NC NC NC NC ASDI DCLK";
const S8: &str = "/CS DATA VCC GND ASDI DCLK VCC VCC";

fn contacts(body: &Drawing, map: &str) -> Result<(), String> {
    assert_eq!(body.pins.len(), map.split_ascii_whitespace().count());
    for (index, entry) in map.split_ascii_whitespace().enumerate() {
        let pad = (index + 1).to_string();
        let sig = entry.trim_start_matches('/');
        let role = match sig {
            "VCC" | "VCC(DATA3)" | "VCC(DATA2)" | "GND" => "power_in",
            "NC" if matches!(map, QA1 | QA4) => "no_connect",
            "NC" => "free",
            "DATA0" | "DATA1" | "DATA2" | "DATA3" if matches!(map, QA4 | Q4) => "bidirectional",
            "DATA" | "DATA1" => "tri_state",
            _ => "input",
        };
        check(body, &pad, sig, role)?;
        let pin = body
            .terminal(&pad)
            .ok_or("lost configuration memory contact")?;
        let shape = if entry.starts_with('/') {
            "inverted"
        } else if sig == "DCLK" {
            "clock"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{sig} {pad}");
        assert!(!pin.hidden);
        assert_eq!(pin.length_nm, 5_080_000);
    }
    Ok(())
}

#[test]
fn cern_epc_preserves_serial_straps_quad_data_and_reset_options() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("epc.tsm");
    for (name, map, size, family) in [
        ("EPCQ128ASI16N", QA1, "16M×8", "EPCQ-A"),
        ("EPCQ128ASI16N_a", QA4, "16M×8", "EPCQ-A"),
        ("EPCQ256SI16N", Q1, "32M×8", "EPCQ"),
        ("EPCQ256SI16N_a", Q4, "32M×8", "EPCQ"),
        ("EPCQ64SI16N", Q1, "8M×8", "EPCQ"),
        ("EPCQ64SI16N_a", Q4, "8M×8", "EPCQ"),
        ("EPCS128SI16N", S16, "128 Mbit", "EPCS"),
        ("EPCS16SI16N", S16, "16 Mbit", "EPCS"),
        ("EPCS16SI8", S8, "16 Mbit", "EPCS"),
        ("EPCS1SI8", S8, "1 Mbit", "EPCS"),
        ("EPCS4SI8N", S8, "4 Mbit", "EPCS"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        for body in [&standard, &iec] {
            contacts(body, map)?;
        }
        let texts = labels(&iec);
        let mode = if name.ends_with("_a") {
            "AS ×4"
        } else {
            "AS ×1"
        };
        for m in [family, mode, size] {
            assert!(texts.contains(&m), "{name} {m}");
        }
    }
    Ok(())
}
