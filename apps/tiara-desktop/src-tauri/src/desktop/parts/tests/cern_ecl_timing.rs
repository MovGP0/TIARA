use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending terminal order from the manufacturer top views, including
// the exposed pad after the perimeter pins. A slash denotes inversion.
const TSSOP: &str =
    "D0A /D0A VBB0 D0B /D0B D1A /D1A VBB1 D1B /D1B VEE /Q1 Q1 VCC SEL1 COMSEL SEL0 /Q0 Q0 VCC";
const QFN: &str = "VBB0 D0B /D0B D1A /D1A VBB1 D1B /D1B VEE /Q1 Q1 VCC SEL1 COMSEL SEL0 /Q0 Q0 VCC D0A /D0A EP_(VEE)";
const PFD: &str = "/U U /D D VEE FB R VCC";
const DELAY: &str = "D8 D9 D10 IN /IN VBB VEF VCF VEE LEN SETMIN SETMAX VCC /CASC CASC /EN NC VCC VCC /Q Q VCC D0 VEE D1 D2 D3 VEE D4 D5 D6 D7";
const TEN: &str = "D5 D6 D7 D8 D9 ENTTL ENPECL VEE VCCO Q9 Q8 Q7 VCC Q6 Q5 VCCO VCCO Q4 Q3 VCCO Q2 Q1 Q0 VCCO VCCO D0 D1 VEE D2 D3 D4 VCCO EP";
const FOUR: &str = "BOUT AOUT /BOUT /AOUT AIN STB BIN VEE VCC CIN DIN /COUT /DOUT DOUT COUT GND";

fn contacts(body: &Drawing, order: &str) -> Result<(), String> {
    for (i, entry) in order.split_ascii_whitespace().enumerate() {
        let sig = entry.trim_start_matches('/');
        let role = match sig {
            "VCC" | "VCCO" | "VEE" | "GND" | "EP" | "EP_(VEE)" => "power_in",
            "NC" => "no_connect",
            "VBB0" | "VBB1" | "VBB" | "VEF" => "output",
            _ if sig.starts_with('Q')
                || sig.ends_with("OUT")
                || matches!(sig, "CASC" | "U" | "D") =>
            {
                "open_emitter"
            }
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
        let pin = body.terminal(&pad).ok_or("lost ECL lead")?;
        let shape = if neg || sig == "LEN" {
            "inverted"
        } else if matches!(sig, "R" | "FB") {
            "clock"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{name} {pad}");
        assert!(!pin.hidden);
        assert_eq!(pin.length_nm, 5_080_000);
    }
    assert_eq!(body.pins.len(), order.split_ascii_whitespace().count());
    Ok(())
}

#[test]
fn cern_ecl_timing_keeps_selection_cascade_and_driver_channels_on_reload() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("timing.tsm");
    let delay_ep = format!("{DELAY} EP");
    for (name, order, prefix, mark, count) in [
        ("100EP56", TSSOP, "KE", "MUX", 2),
        ("100EP56MN", QFN, "KE", "MUX", 2),
        ("100EP140", PFD, "KE", "PFD", 1),
        ("MC100EP195BMNG", delay_ep.as_str(), "KFB", "1D", 11),
        ("MC100EP195FA", DELAY, "KFB", "1D", 11),
        ("MC100EPT622", TEN, "TFC", "LVTTL/LVPECL", 10),
        ("MC10H124P", FOUR, "TFC", "TTL/MECL", 4),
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
        let controls: &[&str] = match mark {
            "MUX" => &["3G1", "3G2", "V3", "1", "~{1}", "2", "~{2}"],
            "1D" => &["C1", "G2", "Δt", "CASC", "LSB", "MSB", "D10"],
            "LVTTL/LVPECL" => &["≥1", "G1", "ENPECL", "ENTTL"],
            "TTL/MECL" => &["G1", "STB"],
            _ => &["R", "FB", "U", "D"],
        };
        for m in controls {
            assert!(texts.contains(m), "{name} {m}");
        }
    }
    Ok(())
}
