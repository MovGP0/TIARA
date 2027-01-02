use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending pad order from the manufacturer top views. A slash denotes
// the complementary lead, including the passive termination returns.
const EP29: &str = "D0 /D0 VBB CLK0 /CLK0 CLK1 /CLK1 D1 /D1 VCC VEE R1 S1 /Q1 Q1 /Q0 Q0 S0 R0 VCC";
const LV29: &str = "D0 /D0 CLK0 /CLK0 VBB D1 /D1 CLK1 /CLK1 R1 VEE /Q1 Q1 VCC S1 S0 /Q0 Q0 VCC R0";
const LV30: &str = "S012 D0 CLK0 R0 D1 CLK1 R1 D2 CLK2 R2 VEE /Q2 Q2 VCC /Q1 Q1 VCC /Q0 Q0 VCC";
const EP51: &str = "R D CLK /CLK VEE /Q Q VCC";
const CML: &str = "VTD D /D /VTD VTCLK CLK /CLK /VTCLK VEE /Q Q VCC VTR R /R /VTR EP_(VEE)";
const DIV: &str = "/VTCLK /CLK CLK VTCLK /VTD /D D VTD VCC Q /Q VEE OLS SEL R VCC EP";

fn present(signal: &str, unit: u16) -> bool {
    match signal {
        "VBB" => unit == 1,
        "S012" => true,
        _ if signal.ends_with('0') => unit == 1,
        _ if signal.ends_with('1') => unit == 2,
        _ if signal.ends_with('2') => unit == 3,
        _ => true,
    }
}

fn contacts(body: &Drawing, unit: u16, part: &str, order: &str) -> Result<(), String> {
    let mut count = 0;
    for (i, entry) in order.split_ascii_whitespace().enumerate() {
        let sig = entry.trim_start_matches('/');
        if !present(sig, unit) {
            continue;
        }
        let role = match sig {
            "VCC" | "VEE" | "EP_(VEE)" => "power_in",
            "EP" | "VTD" | "VTCLK" | "VTR" => "passive",
            _ if sig.starts_with('Q') && order != CML => "open_emitter",
            "VBB" | "Q" => "output",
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
        let pin = body.terminal(&pad).ok_or("lost register lead")?;
        let shape = if neg && role != "passive" {
            "inverted"
        } else if sig.starts_with("CLK") {
            "clock"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{part} {pad}");
        let implicit = matches!(
            part,
            "100EP29D" | "100LVEL29" | "100LVEL30" | "100EP31" | "100EP51"
        );
        assert_eq!(pin.hidden, implicit && role == "power_in");
        assert_eq!(pin.length_nm, 5_080_000);
        count += 1;
    }
    assert_eq!(body.pins.len() + body.supplies.len(), count);
    Ok(())
}

#[test]
fn cern_ecl_registers_keep_clocks_bias_and_shared_controls_on_reload() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("register.tsm");
    for (name, order, units) in [
        ("100EP29D", EP29, 2),
        ("100LVEL29", LV29, 2),
        ("100LVEL30", LV30, 3),
        ("100EP31", "S D CLK R VEE /Q Q VCC", 1),
        ("100EP51", EP51, 1),
        ("100EP52", "D /D CLK /CLK VEE /Q Q VCC", 1),
        ("10EP51", EP51, 1),
        ("NB7V52M", CML, 1),
        ("NBSG53AMN", DIV, 1),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CF"), "{name}");
        for unit in 1..=units {
            let (wires, standard) = probe_groups(item, unit, 1, &[], &saved, &[])?;
            let (connections, iec) = probe_groups(item, unit, 2, &[], &saved, &[])?;
            assert_eq!(wires, connections, "{name} unit {unit}");
            for body in [&standard, &iec] {
                contacts(body, unit, name, order)?;
            }
            let texts = labels(&iec);
            for m in ["1D", "C1"] {
                assert!(texts.contains(&m), "{name} {m}");
            }
            if order == DIV {
                for m in ["G2", "MUX", "2", "~{2}", "1T", "÷2", "R", "OLS"] {
                    assert!(texts.contains(&m), "{name} {m}");
                }
            }
        }
    }
    Ok(())
}
