use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// ISSI top views in lead order, or A1..H6 for the 9 x 11 mm BGA.
// IS61LV25616AL Rev F, IS61LV51216 Rev C and IS61LV5128AL Rev C p. 2,
// IS61WV102416BLL Rev G pp. 2-3, IS61WV204816BLL Rev A3 p. 2 and
// IS61WV51216BLL Rev F p. 3. A leading slash marks a low-active signal.
const SMALL: &str = "A0 A1 A2 A3 A4 /CE IO0 IO1 IO2 IO3 VDD GND IO4 IO5 IO6 IO7 /WE A5 A6 A7 A8 A9 \
    A10 A11 A12 A13 A14 NC IO8 IO9 IO10 IO11 VDD GND IO12 IO13 IO14 IO15 /LB /UB /OE A15 A16 A17";
const LARGE: &str = "A0 A1 A2 A3 A4 /CE IO0 IO1 IO2 IO3 VDD GND IO4 IO5 IO6 IO7 /WE A5 A6 A7 A8 A9 \
    A10 A11 A12 A13 A14 A18 IO8 IO9 IO10 IO11 VDD GND IO12 IO13 IO14 IO15 /LB /UB /OE A15 A16 A17";
const BYTE: &str = "NC NC A0 A1 A2 A3 A4 /CE IO0 IO1 VDD GND IO2 IO3 /WE A5 A6 A7 A8 A9 NC NC \
    NC NC NC A10 A11 A12 A13 A14 IO4 IO5 VDD GND IO6 IO7 /OE A15 A16 A17 A18 NC NC NC";
const BGA: &str = "/LB /OE A0 A1 A2 NC IO8 /UB A3 A4 /CE IO0 IO9 IO10 A5 A6 IO1 IO2 GND IO11 A17 A7 IO3 VDD \
    VDD IO12 NC A16 IO4 GND IO14 IO13 A14 A15 IO5 IO6 IO15 A19 A12 A13 /WE IO7 A18 A8 A9 A10 A11 NC";
const ONE_M: &str = "A4 A3 A2 A1 A0 NC /CE IO0 IO1 IO2 IO3 VDD GND IO4 IO5 IO6 IO7 /WE NC A19 A18 A17 A16 A15 \
    A14 A13 A12 A11 A10 A9 NC IO8 IO9 IO10 IO11 VDD GND IO12 IO13 IO14 IO15 /LB /UB /OE A8 A7 A6 A5";
const TWO_M: &str = "A4 A3 A2 A1 A0 NC /CS IO0 IO1 IO2 IO3 VDD VSS IO4 IO5 IO6 IO7 /WE NC A19 A18 A17 A16 A15 \
    A14 A13 A12 A11 A10 A9 A20 IO8 IO9 IO10 IO11 VDD VSS IO12 IO13 IO14 IO15 /LB /UB /OE A8 A7 A6 A5";

fn verify_package(body: &Drawing, order: &str) -> Result<(), String> {
    let signals = order.split_ascii_whitespace().collect::<Vec<_>>();
    assert_eq!(body.pins.len(), signals.len());
    for (i, entry) in signals.iter().enumerate() {
        let pad = if order == BGA {
            format!("{}{}", char::from(b"ABCDEFGH"[i / 6]), i % 6 + 1)
        } else {
            (i + 1).to_string()
        };
        let name = entry.trim_start_matches('/');
        let role = match name {
            "VDD" | "VSS" | "GND" => "power_in",
            "NC" => "no_connect",
            data if data.starts_with("IO") => "bidirectional",
            _ => "input",
        };
        check(body, &pad, name, role)?;
        let pin = body.terminal(&pad).ok_or("lost SRAM terminal")?;
        assert_eq!(
            pin.shape,
            if entry.starts_with('/') {
                "inverted"
            } else {
                "line"
            },
            "{pad} {name}"
        );
        assert_eq!(pin.length_nm, 5_080_000);
        assert!(!pin.hidden);
    }
    Ok(())
}

#[test]
fn cern_issi_sram_distinguishes_nc_and_address_pins_by_package() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("issi-sram.tsm");
    for (name, mpn, order, words) in [
        ("IS61LV25616-xxT", "IS61LV25616AL-10TL", SMALL, "256k"),
        ("IS61LV51216-xxT", "IS61LV51216-10TLI", LARGE, "512k"),
        ("IS61LV5128AL-xxT", "IS61LV5128AL-10TLI", BYTE, "512k"),
        ("IS61WV102416BLL-xxM", "IS61WV102416BLL-10MLI", BGA, "1M"),
        ("IS61WV102416BLL-xxT", "IS61WV102416BLL-10TLI", ONE_M, "1M"),
        ("IS61WV204816BLL", "IS61WV204816BLL-10TLI", TWO_M, "2M"),
        ("IS61WV51216BLL-xxT", "IS61WV51216BLL-10TLI", LARGE, "512k"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let description = symbol.field("Description");
        assert!(description.contains(mpn), "{name}");
        let supply = if mpn.starts_with("IS61LV") {
            "3.3 V +10%/-5%"
        } else {
            "2.4 to 3.6 V"
        };
        assert!(
            description.contains(supply) && !description.contains("1.8"),
            "{name}"
        );
        if order == BGA {
            assert!(description.contains("9 x 11 mm"));
        }
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        verify_package(&standard, order)?;
        verify_package(&iec, order)?;
        let marks = labels(&iec);
        let width = if order == BYTE { 8 } else { 16 };
        let title = format!("RAM {words} × {width}");
        let limit = format!("{words}−1");
        for mark in [
            title.as_str(),
            limit.as_str(),
            "G3",
            "3C1/G2",
            "~{2},3EN",
            "A,1D",
        ] {
            assert!(marks.contains(&mark), "{name} {mark}");
        }
        assert!(!marks.contains(&"&"));
        for mark in ["G4", "G5", "IO0–7", "IO8–15"] {
            assert_eq!(marks.contains(&mark), width == 16, "{name} {mark}");
        }
    }
    Ok(())
}
