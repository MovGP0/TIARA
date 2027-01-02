use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending package order. The slash marks active-low inputs. Pad 9 on
// F8 packages is the exposed paddle. The SF orders both use HOLD and
// leave pin 3 unused, including the 256 Mbit device.
const SO8: &str = "/S DQ1 /W VSS DQ0 C /HOLD VCC";
const F8: &str = "/S DQ1 /W VSS DQ0 C /HOLD VCC EP";
const SF: &str = "/HOLD VCC DNU DNU DNU DNU /S DQ1 /W VSS DNU DNU DNU DNU DQ0 C";

fn contacts(body: &Drawing, order: &str) -> Result<(), String> {
    for (i, entry) in order.split_ascii_whitespace().enumerate() {
        let sig = entry.trim_start_matches('/');
        let role = match sig {
            "VCC" | "VSS" | "VPP" => "power_in",
            "DNU" => "no_connect",
            "EP" => "passive",
            "DQ0" | "DQ1" | "DQ2" | "DQ3" => "bidirectional",
            _ => "input",
        };
        let pad = (i + 1).to_string();
        check(body, &pad, sig, role)?;
        let pin = body.terminal(&pad).ok_or("lost N25Q lead")?;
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
    assert_eq!(body.pins.len(), order.split_ascii_whitespace().count());
    Ok(())
}

#[test]
fn cern_n25q_preserves_dnu_and_program_supply_modes() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("n25q.tsm");
    for (name, order, size) in [
        ("N25Q032A11EF840", F8, "4M×8"),
        ("N25Q032A13ESCA0", SO8, "4M×8"),
        ("N25Q128A11ESE40", SO8, "16M×8"),
        ("N25Q128A13EF840", F8, "16M×8"),
        ("N25Q128A13ESE40", SO8, "16M×8"),
        ("N25Q128A13ESF40", SF, "16M×8"),
        ("N25Q256A13ESF40", SF, "32M×8"),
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
            contacts(body, order)?;
        }
        let texts = labels(&iec);
        for m in ["FLASH", "SPI ×1/×2/×4", size] {
            assert!(texts.contains(&m), "{name} {m}");
        }
        let (w, hold) = if order == SF { ("9", "1") } else { ("3", "7") };
        let quad = [(w.to_owned(), 1), (hold.to_owned(), 1)];
        let program = [(w.to_owned(), 2)];
        for style in [1, 2] {
            let (_, body) = probe_groups(item, 1, style, &quad, &saved, &[])?;
            contacts(&body, &order.replace("/W", "DQ2").replace("/HOLD", "DQ3"))?;
            let (_, body) = probe_groups(item, 1, style, &program, &saved, &[])?;
            contacts(&body, &order.replace("/W", "VPP"))?;
        }
    }
    Ok(())
}
