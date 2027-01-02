use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Supplier top views. Alliance June 2016 p. 4, ISSI Rev B p. 3 and Rev F p. 4,
// Micron Rev V p. 9. A slash at the start of a name means active low.
const BGA: &str = "DQ26 DQ24 VSS VDD DQ23 DQ21 \
    DQ28 VDDQ VSSQ VDDQ VSSQ DQ19 \
    VSSQ DQ27 DQ25 DQ22 DQ20 VDDQ \
    VSSQ DQ29 DQ30 DQ17 DQ18 VDDQ \
    VDDQ DQ31 NC NC DQ16 VSSQ \
    VSS DQM3 A3 A2 DQM2 VDD \
    A4 A5 A6 A10/AP A0 A1 \
    A7 A8 A12 A13 BA1 A11 \
    CK CKE A9 BA0 /CS /RAS \
    DQM1 DNU NC /CAS /WE DQM0 \
    VDDQ DQ8 VSS VDD DQ7 VSSQ \
    VSSQ DQ10 DQ9 DQ6 DQ5 VDDQ \
    VSSQ DQ12 DQ14 DQ1 DQ3 VDDQ \
    DQ11 VDDQ VSSQ VDDQ VSSQ DQ4 \
    DQ13 DQ15 VSS VDD DQ0 DQ2";
const TSOP: &str = "VDD DQ0 VDDQ DQ1 DQ2 VSSQ DQ3 DQ4 VDDQ DQ5 DQ6 VSSQ DQ7 NC VDD \
    DQM0 /WE /CAS /RAS /CS A11 BA0 BA1 A10/AP A0 A1 A2 DQM2 VDD NC \
    DQ16 VSSQ DQ17 DQ18 VDDQ DQ19 DQ20 VSSQ DQ21 DQ22 VDDQ DQ23 VDD \
    VSS DQ24 VSSQ DQ25 DQ26 VDDQ DQ27 DQ28 VSSQ DQ29 DQ30 VDDQ DQ31 \
    NC VSS DQM3 A3 A4 A5 A6 A7 A8 A9 CKE CLK NC NC DQM1 VSS NC \
    DQ8 VDDQ DQ9 DQ10 VSSQ DQ11 DQ12 VDDQ DQ13 DQ14 VSSQ DQ15 VSS";

fn verify_package(body: &Drawing, name: &str) -> Result<(), String> {
    let bga = name == "AS4C16M32MS";
    let order = if bga { BGA } else { TSOP };
    assert_eq!(body.pins.len(), order.split_ascii_whitespace().count());
    for (i, entry) in order.split_ascii_whitespace().enumerate() {
        let pad = if bga {
            format!(
                "{}{}",
                char::from(b"ABCDEFGHJKLMNPR"[i / 6]),
                [1, 2, 3, 7, 8, 9][i % 6]
            )
        } else {
            (i + 1).to_string()
        };
        let signal = match (name, i + 1) {
            ("IS42S32160F-7TL", 69) => "A12",
            ("MT48LC4M32B2TG-6", 70) => "NU",
            _ => entry.trim_start_matches('/'),
        };
        let role = match signal {
            "VDD" | "VSS" | "VDDQ" | "VSSQ" => "power_in",
            "NC" | "NU" => "no_connect",
            "DNU" => "passive",
            data if data.starts_with("DQ") && !data.starts_with("DQM") => "bidirectional",
            _ => "input",
        };
        let shape = match signal {
            "CLK" | "CK" => "clock",
            _ if entry.starts_with('/') => "inverted",
            _ => "line",
        };
        check(body, &pad, signal, role)?;
        let pin = body.terminal(&pad).ok_or("lost SDRAM terminal")?;
        assert_eq!(pin.shape, shape, "{name} {pad} {signal}");
        assert_eq!(pin.length_nm, 5_080_000);
        assert!(!pin.hidden);
    }
    Ok(())
}

#[test]
fn cern_sdram_preserves_clocks_masks_and_package_exceptions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("sdram.tsm");
    for (name, depth, speed, obsolete) in [
        ("AS4C16M32MS", "4M", "133 MHz", true),
        ("IS42S32160F-7TL", "4M", "143 MHz", false),
        ("IS42S32800B-7TL", "2M", "143 MHz", false),
        ("MT48LC4M32B2TG-6", "1M", "6 ns", true),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let description = symbol.field("Description");
        assert!(
            description.contains(name) && description.contains(speed),
            "{name}"
        );
        assert_eq!(description.starts_with("Obsolete,"), obsolete);
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        verify_package(&standard, name)?;
        verify_package(&iec, name)?;
        let marks = labels(&iec);
        let title = format!("SDRAM 4 × {depth} × 32");
        let matrix = match name {
            "IS42S32800B-7TL" => "4k × 512",
            "MT48LC4M32B2TG-6" => "4k × 256",
            _ => "8k × 512",
        };
        for mark in [
            title.as_str(),
            matrix,
            "ROW × COL",
            "1A",
            "A,1D",
            "G2",
            "2C1",
            "1CMD",
            "1MASK",
            "1BA",
            "0–3",
            "DQ0–7",
            "DQ8–15",
            "DQ16–23",
            "DQ24–31",
        ] {
            assert!(marks.contains(&mark), "{name} {mark}");
        }
        for special in ["Reduced page", "16k × 256"] {
            assert_eq!(marks.contains(&special), name == "AS4C16M32MS");
        }
    }
    Ok(())
}
