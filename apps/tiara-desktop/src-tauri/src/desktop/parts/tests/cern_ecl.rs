use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Manufacturer top views, ascending physical pad order. A slash denotes
// the complementary terminal. On the 23 the second pair is reversed.
const TX: &str = "NC Q /Q NC GND NC D VCC";
const RX: &str = "NC D /D VBB GND NC Q VCC";
const TWO_TX: &str = "Q0 /Q0 Q1 /Q1 GND D1 D0 VCC";
const TWO_RX: &str = "D0 /D0 /D1 D1 GND Q1 Q0 VCC";

fn contacts(body: &Drawing, unit: u16, units: u16, order: &str) -> Result<(), String> {
    let mut count = 0;
    for (i, entry) in order.split_ascii_whitespace().enumerate() {
        let sig = entry.trim_start_matches('/');
        if units == 2 && (sig.ends_with('0') && unit != 1 || sig.ends_with('1') && unit != 2) {
            continue;
        }
        let role = match sig {
            "VCC" | "VEE" | "GND" => "power_in",
            "NC" => "no_connect",
            "VBB" => "output",
            _ if sig.starts_with('Q')
                && matches!(order, TX | TWO_TX | "VEE D NC NC GND /Q Q VCC") =>
            {
                "open_emitter"
            }
            _ if sig.starts_with('Q') => "output",
            _ => "input",
        };
        let neg = entry.starts_with('/');
        let name = if neg {
            format!("~{{{sig}}}")
        } else {
            sig.to_owned()
        };
        let pad = (i + 1).to_string();
        check(body, &pad, &name, role)?;
        let pin = body.terminal(&pad).ok_or("lost terminal")?;
        assert_eq!(
            pin.shape,
            if neg && body.style == 2 {
                "inverted"
            } else {
                "line"
            },
            "{name}"
        );
        assert_eq!(pin.length_nm, 5_080_000);
        assert!(!pin.hidden);
        count += 1;
    }
    assert_eq!(body.pins.len(), count);
    Ok(())
}

#[test]
fn cern_ecl_translators_keep_polarity_channels_and_bias_outputs() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("ecl.tsm");
    for (name, order, units, levels) in [
        ("100ELT20", TX, 1, "TTL/PECL"),
        ("100ELT21", "NC D0 /D0 VBB GND NC Q0 VCC", 1, "PECL/TTL"),
        ("100ELT22", TWO_TX, 2, "TTL/PECL"),
        ("100ELT23", TWO_RX, 2, "PECL/TTL"),
        ("100ELT24", "VEE D NC NC GND /Q Q VCC", 1, "TTL/ECL"),
        ("100EPT21D", RX, 1, "LVPECL/LVTTL"),
        ("SY100EPT21L", RX, 1, "LVPECL/LVTTL"),
        ("100EPT23D", TWO_RX, 2, "LVPECL/LVTTL"),
        ("100EPT23D_a", TWO_RX, 2, "LVPECL/LVTTL"),
        ("100LVELT22", TWO_TX, 2, "LVTTL/LVPECL"),
        ("100LVELT23", TWO_RX, 2, "LVPECL/LVTTL"),
        ("10ELT25", "VEE D /D VBB GND NC Q VCC", 1, "ECL/TTL"),
        ("10EPT20D", TX, 1, "LVTTL/LVPECL"),
        ("SN65ELT21", RX, 1, "PECL/TTL"),
        ("SN65EPT23", TWO_RX, 1, "LVPECL/LVTTL"),
        ("SN65LVELT23", TWO_RX, 1, "LVPECL/LVTTL"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("TFC"), "{name}");
        for unit in 1..=units {
            let (original, standard) = probe_groups(item, unit, 1, &[], &saved, &[])?;
            let (wires, iec) = probe_groups(item, unit, 2, &[], &saved, &[])?;
            assert_eq!(original, wires, "{name} unit {unit}");
            for body in [&standard, &iec] {
                contacts(body, unit, units, order)?;
            }
            let channels = if order == TWO_RX && units == 1 { 2 } else { 1 };
            let marks = labels(&iec);
            assert_eq!(
                marks.iter().filter(|&&m| m == levels).count(),
                channels,
                "{name}"
            );
            if name == "100EPT23D_a" {
                let texts = labels(&standard);
                assert!(texts.contains(&"LVPECL") && texts.contains(&"LVTTL"));
                assert!(
                    !texts
                        .iter()
                        .any(|s| s.contains("LVDS") || s.contains("LVCMOS"))
                );
            }
        }
    }
    Ok(())
}
