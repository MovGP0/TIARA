use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Onsemi pinout diagrams, top view, in ascending pad order.
// Slash denotes the complementary pin of a differential pair.
const DIFF: &str = "D0 /D0 D1 /D1 VEE /Q Q VCC";
const OR: &str = "D0 D1 D2 D3 VEE /Q Q VCC";
const FAN: &str = "Q0 /Q0 Q1 /Q1 VEE /D D VCC";
const TRIPLE: &str = "VCC D0 /D0 VBB D1 /D1 VBB D2 /D2 VEE VCC /Q2 Q2 GND /Q1 Q1 GND /Q0 Q0 VCC";
const DUAL: &str =
    "/Q0a Q0a VCC CLKa /CLKa CLKb /CLKb VCC /Q0b Q0b VEE /Q1b Q1b /Q2b Q2b VCC /Q2a Q2a /Q1a Q1a";
const SCAN: &str = "Q0 /Q0 Q1 /Q1 Q2 /Q2 Q3 /Q3 Q4 /Q4 VEE SEL VBB /CLK CLK SCLK NC VCC /EN VCC";
const CLOCK: &str =
    "Q0 /Q0 Q1 /Q1 Q2 /Q2 Q3 /Q3 Q4 /Q4 VEE SEL CLK0 /CLK0 VBB CLK1 /CLK1 VCC /EN VCC";

fn contacts(body: &Drawing, order: &str) -> Result<(), String> {
    for (index, entry) in order.split_ascii_whitespace().enumerate() {
        let number = (index + 1).to_string();
        let signal = entry.trim_start_matches('/');
        let negative = entry.starts_with('/');
        let name = if negative {
            format!("~{{{signal}}}")
        } else {
            signal.to_owned()
        };
        let role = match signal {
            "VCC" | "VEE" | "GND" => "power_in",
            "NC" => "no_connect",
            "VBB" => "output",
            _ if signal.starts_with('Q') => "open_emitter",
            _ => "input",
        };
        check(body, &number, &name, role)?;
        let p = body.terminal(&number).ok_or("lost ECL lead")?;
        assert_eq!(p.hidden, order == OR && role == "power_in");
        let inverted = negative && (body.style == 2 || order == OR);
        assert_eq!(
            p.shape,
            if inverted { "inverted" } else { "line" },
            "{name}"
        );
        if body.style == 2 {
            assert_eq!(p.length_nm, 5_080_000);
        }
    }
    assert_eq!(
        body.pins.len() + body.supplies.len(),
        order.split_ascii_whitespace().count()
    );
    Ok(())
}

#[test]
fn cern_ecl_logic_keeps_paired_outputs_and_selected_falling_edge_control() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("ecl-logic.tsm");
    for (name, order, prefix, mark, count) in [
        ("100EL05", DIFF, "KE", "&", 1),
        ("100EP05", DIFF, "KE", "&", 1),
        ("100EP08", DIFF, "KE", "=1", 1),
        ("100EP01", OR, "KE", "≥1", 1),
        ("10EL01", OR, "KE", "≥1", 1),
        ("100EL13", DUAL, "KFC", "1", 2),
        ("100EL14", SCAN, "KFC", "MUX", 1),
        ("100EP11", FAN, "KFC", "1", 1),
        ("100EP14", CLOCK, "KFC", "MUX", 1),
        ("10EP89", FAN, "KFC", "1", 1),
        ("100EL90", TRIPLE, "TFC", "ECL/LVPECL", 3),
        ("100EL91", TRIPLE, "TFC", "LVPECL/ECL", 3),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some(prefix), "{name}");
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        for body in [&standard, &iec] {
            contacts(body, order)?;
        }
        let texts = labels(&iec);
        assert_eq!(
            texts.iter().filter(|&&m| m == mark).count(),
            count,
            "{name}"
        );
        if mark == "MUX" {
            for m in ["G1", "~{1}", "1", "2D", "C2", "&"] {
                assert!(texts.contains(&m), "{name} {m}");
            }
        }
    }
    Ok(())
}
