use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending package numbers in DS026 table 1 and DS123 tables 12 and 13.
// Slash marks a dedicated active-low terminal. OE/RESET has fixed dual use.
const PC20: &str =
    "D0 D2 CLK TDI TMS TCK D4 OE/~{RESET} D6 /CE GND D7 /CEO D5 D3 D1 TDO VCCINT VCCO VCCINT";
const VQ44: &str = "NC NC TDI NC TMS GND TCK VCCO D4 /CF NC
 NC OE/~{RESET} D6 /CE VCCO VCCINT GND D7 NC /CEO NC
 NC NC D5 VCCO D3 GND D1 NC TDO NC NC
 NC VCCINT VCCO NC VCCINT NC D0 GND D2 CLK NC";
const VO20: &str =
    "D0 DNC CLK TDI TMS TCK /CF OE/~{RESET} DNC /CE GND DNC /CEO DNC DNC DNC TDO VCCINT VCCO VCCJ";
const VO48: &str = "DNC GND DNC VCCINT BUSY /CF GND VCCO CLKOUT /CEO OE/~{RESET} CLK
 /CE DNC VCCINT DNC GND DNC TDI TCK TMS TDO GND VCCJ
 /EN_EXT_SEL REV_SEL0 REV_SEL1 D0 D1 VCCO GND D2 D3 VCCINT DNC GND
 DNC VCCO DNC DNC DNC DNC D4 D5 VCCO GND D6 D7";

fn contacts(body: &Drawing, map: &str, functions: &[(String, u16)]) -> Result<(), String> {
    assert_eq!(body.pins.len(), map.split_ascii_whitespace().count());
    for (index, default) in map.split_ascii_whitespace().enumerate() {
        let pad = (index + 1).to_string();
        let entry = if functions.iter().any(|(s, _)| s == &pad) {
            match (map, index + 1) {
                (PC20, 7) => "/CF",
                (PC20, 20) | (VQ44, 38) => "NC",
                _ => return Err(format!("invalid PROM selection {pad}")),
            }
        } else {
            default
        };
        let sig = entry.trim_start_matches('/');
        let role = match sig {
            "VCCINT" | "VCCO" | "VCCJ" | "GND" => "power_in",
            "NC" | "DNC" => "no_connect",
            "D0" | "D1" | "D2" | "D3" | "D4" | "D5" | "D6" | "D7" | "CLKOUT" | "TDO" => "tri_state",
            "CF" if map != VO48 => "open_collector",
            "CF" | "OE/~{RESET}" => "bidirectional",
            "CEO" => "output",
            _ => "input",
        };
        check(body, &pad, sig, role)?;
        let pin = body.terminal(&pad).ok_or("lost PROM lead")?;
        let shape = if entry.starts_with('/') {
            "inverted"
        } else if matches!(sig, "TCK" | "CLK") {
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
fn cern_xilinx_prom_tracks_idcode_and_programmed_cf_roles() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("xilinx-prom.tsm");
    for (name, map, size) in [
        ("XC18V01PCG20C", PC20, "1 Mbit"),
        ("XC18V04VQG44C", VQ44, "4 Mbit"),
        ("XCF04SVO20C", VO20, "4 Mbit"),
        ("XCF08PVO48C", VO48, "8 Mbit"),
        ("XCF08PVOG48C", VO48, "8 Mbit"),
        ("XCF16PVOG48C", VO48, "16 Mbit"),
        ("XCF32PVOG48C", VO48, "32 Mbit"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let description = symbol.field("Description");
        assert!(
            description.contains("Obsolete") && description.contains(name),
            "{name}"
        );
        let cases: &[&[&str]] = match map {
            PC20 => &[&[], &["7"], &["20"], &["7", "20"]],
            VQ44 => &[&[], &["38"]],
            _ => &[&[]],
        };
        for selected in cases {
            let functions: Vec<_> = selected.iter().map(|pad| ((*pad).to_owned(), 1)).collect();
            let (wires, standard) = probe_groups(item, 1, 1, &functions, &saved, &[])?;
            let (connections, iec) = probe_groups(item, 1, 2, &functions, &saved, &[])?;
            assert_eq!(wires, connections, "{name}");
            for body in [&standard, &iec] {
                contacts(body, map, &functions)?;
            }
            let texts = labels(&iec);
            let mode = if map == VO20 {
                "SERIAL"
            } else {
                "SERIAL / PARALLEL"
            };
            for m in ["CONFIG PROM", mode, size] {
                assert!(texts.contains(&m), "{name} {m}");
            }
        }
    }
    Ok(())
}
