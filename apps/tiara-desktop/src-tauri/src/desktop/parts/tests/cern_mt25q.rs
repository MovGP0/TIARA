use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending lead order for the 8- and 16-lead parts. The BGA map is the
// manufacturer's top view with balls down. Only A1 is unpopulated.
const SE: &str = "/S DQ1 /W VSS DQ0 C /HOLD VCC";
const W9: &str = "/S DQ1 /W VSS DQ0 C /HOLD VCC EP";
const SF: &str = "/HOLD VCC /RESET DNU DNU DNU /S DQ1 /W VSS DNU DNU DNU DNU DQ0 C";
const BGA: &str = "NC RFU /RESET RFU
 RFU C VSS VCC RFU
 RFU /S RFU /W RFU
 RFU DQ1 DQ0 /HOLD RFU
 RFU RFU RFU RFU RFU";
const BALLS: &str = "A2 A3 A4 A5 B1 B2 B3 B4 B5 C1 C2 C3 C4 C5 D1 D2 D3 D4 D5 E1 E2 E3 E4 E5";

fn contacts(body: &Drawing, order: &str, quad: bool) -> Result<(), String> {
    let pads: Vec<_> = if order == BGA {
        BALLS.split_ascii_whitespace().map(str::to_owned).collect()
    } else {
        (1..=order.split_ascii_whitespace().count())
            .map(|n| n.to_string())
            .collect()
    };
    assert_eq!(body.pins.len(), pads.len());
    for (pad, default) in pads.iter().zip(order.split_ascii_whitespace()) {
        let entry = match (quad, default) {
            (true, "/W") => "DQ2",
            (true, "/HOLD") => "DQ3",
            _ => default,
        };
        let sig = entry.trim_start_matches('/');
        let role = match sig {
            "VCC" | "VSS" => "power_in",
            "DNU" => "no_connect",
            "NC" | "RFU" => "free",
            "EP" => "passive",
            "DQ0" | "DQ1" | "DQ2" | "DQ3" => "bidirectional",
            _ => "input",
        };
        check(body, pad, sig, role)?;
        let pin = body.terminal(pad).ok_or("lost MT25Q contact")?;
        let shape = if entry.starts_with('/') {
            "inverted"
        } else if sig == "C" {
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

// The old BGA alternate used SO16 numbers. Keep the nine functional
// connection points so a wire still meets the same signal after renumbering.
fn bga_anchors(body: &Drawing) -> Result<(), String> {
    for (ball, side, row) in [
        ("B2", -2, 1),
        ("C2", -2, 3),
        ("A4", -2, 5),
        ("B4", -2, 11),
        ("D4", 12, 1),
        ("C4", 12, 2),
        ("D2", 12, 3),
        ("D3", 12, 4),
        ("B3", 12, 11),
    ] {
        let pin = body.terminal(ball).ok_or("missing BGA signal")?;
        assert_eq!(
            pin.position_nm,
            [side * 2_540_000, -row * 2_540_000],
            "{ball}"
        );
    }
    Ok(())
}

#[test]
fn cern_mt25q_preserves_signal_locations_and_quad_functions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("mt25q.tsm");
    for (name, order, size) in [
        ("MT25QxxxxxBA1ESE", SE, "16M×8"),
        ("MT25QxxxxxBA1EW9", W9, "16M×8"),
        ("MT25QxxxxxBB1EW9", W9, "128M×8"),
        ("MT25QxxxxxBA8ESF", SF, "MT25Q"),
        ("MT25QxxxxxBA8ESF [alt]", SF, "MT25Q"),
        ("MT25QxxxxxBB8ESF", SF, "MT25Q"),
        ("MT25QxxxxxBB8ESF [alt]", SF, "MT25Q"),
        ("MT25QxxxxxBx8E12", BGA, "32M×8"),
        ("MT25QxxxxxBx8E12 [alt]", BGA, "32M×8"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let (w, hold) = match order {
            SF => ("9", "1"),
            BGA => ("C4", "D4"),
            _ => ("3", "7"),
        };
        let quad = [(w.to_owned(), 1), (hold.to_owned(), 1)];
        for choices in [&[][..], &quad[..]] {
            let (wires, standard) = probe_groups(item, 1, 1, choices, &saved, &[])?;
            let (connections, iec) = probe_groups(item, 1, 2, choices, &saved, &[])?;
            assert_eq!(wires, connections, "{name}");
            for body in [&standard, &iec] {
                contacts(body, order, !choices.is_empty())?;
                if order == BGA && name.ends_with("[alt]") {
                    bga_anchors(body)?;
                }
            }
            let texts = labels(&iec);
            for m in ["NOR FLASH", "SPI ×1/×2/×4", size] {
                assert!(texts.contains(&m), "{name} {m}");
            }
        }
    }
    Ok(())
}
