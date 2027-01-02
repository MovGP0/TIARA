use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// ISSI Rev A p. 2, the B2 and T2 top views with error flags. A slash denotes active low.
// Page 4 gives high impedance for both status outputs on writes and output disable.
const BGA: &str = "/LB /OE A0 A1 A2 NC IO8 /UB A3 A4 /CS IO0 IO9 IO10 A5 A6 IO1 IO2 VSS IO11 A17 A7 IO3 VDD \
    VDD IO12 ERR1 A16 IO4 VSS IO14 IO13 A14 A15 IO5 IO6 IO15 ERR2 A12 A13 /WE IO7 A18 A8 A9 A10 A11 NC";
const TSOP: &str = "A0 A1 A2 A3 A4 ERR1 /CS IO0 IO1 IO2 IO3 VDD VSS IO4 IO5 IO6 IO7 /WE ERR2 A5 A6 A7 A8 A9 \
    A10 A11 A12 A13 A14 A18 NC IO8 IO9 IO10 IO11 VDD VSS IO12 IO13 IO14 IO15 /LB /UB /OE NC A15 A16 A17";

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
            "VDD" | "VSS" => "power_in",
            "ERR1" | "ERR2" => "tri_state",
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
fn cern_issi_ecc_preserves_tristate_error_flags_and_nc_positions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("issi-ecc.tsm");
    for (name, order, package) in [
        ("IS61WV51216EEBLL-8B2LI", BGA, "mini BGA 6 x 8 mm"),
        ("IS61WV51216EEBLL-8T2LI", TSOP, "TSOP I"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let description = symbol.field("Description");
        assert!(
            description.contains(name) && description.contains(package),
            "{name}"
        );
        assert!(
            description.contains("8 ns, 2.4 to 3.6 V") && description.contains("ERR1/ERR2 outputs"),
            "{name}"
        );
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        verify_package(&standard, order)?;
        verify_package(&iec, order)?;
        let marks = labels(&iec);
        for mark in [
            "RAM ECC 512k × 16",
            "512k−1",
            "G3",
            "A,1D",
            "3C1/G2",
            "~{2},3EN",
            "IO8–15",
            "IO0–7",
        ] {
            assert!(marks.contains(&mark), "{name} {mark}");
        }
    }
    Ok(())
}
