use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending terminal order from package top views. A dash reserves a lead
// on another unit of the same package. Slash means active low.
const HC4046: &str = "PCP_OUT PC1_OUT COMP_IN VCO_OUT INH C1A C1B GND VCO_IN DEM_OUT R1 R2 PC2_OUT SIG_IN PC3_OUT VCC";
const HC7046: &str =
    "LD PC1_OUT COMP_IN VCO_OUT INH C1A C1B GND VCO_IN DEM_OUT R1 R2 PC2_OUT SIG_IN C_LD VCC";
const DGG: &str = "/1OEBY 1A 1Y GND 2A 2Y VCC /2OEBY 3A1 GND LE 3A2 3A3 /OE GND 3A4 CLKBA VCC 3A5 3A6 GND 3A7 3A8 DIR VCC 3B8 3B7 GND 3B6 3B5 VCC CLKAB 3B4 GND VCC 3B3 3B2 VCC GND 3B1 2OEAB VCC 2B BIASVCC GND 1B VCC 1OEAB";

fn contacts(body: &Drawing, order: &str) -> Result<(), String> {
    let mut count = 0;
    for (i, entry) in order.split_ascii_whitespace().enumerate() {
        if entry == "-" {
            continue;
        }
        count += 1;
        let sig = entry.trim_start_matches('/');
        let role = match entry {
            "VCC" | "VDD" | "BIASVCC" | "VSS" | "GND" => "power_in",
            "R1" | "R2" | "C1A" | "C1B" | "C_LD" | "1,2D" | "3,4D" => "passive",
            "/1Y" | "/2Y" | "/3Y" | "/4Y" | "OUTL" => "open_collector",
            "PC2_OUT" | "1Y" | "2Y" => "tri_state",
            "OUTH" => "open_emitter",
            "1B" | "2B" | "3A1" | "3A2" | "3A3" | "3A4" | "3A5" | "3A6" | "3A7" | "3A8" | "3B1"
            | "3B2" | "3B3" | "3B4" | "3B5" | "3B6" | "3B7" | "3B8" => "bidirectional",
            _ if sig.ends_with("out") || sig.ends_with("_OUT") || sig == "LD" => "output",
            _ => "input",
        };
        let pad = (i + 1).to_string();
        check(body, &pad, sig, role)?;
        let pin = body.terminal(&pad).ok_or("lost interface lead")?;
        let shape = if entry.starts_with('/') {
            "inverted"
        } else if matches!(sig, "CLKAB" | "CLKBA") {
            "clock"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{sig} {pad}");
        assert!(!pin.hidden);
        assert_eq!(pin.length_nm, 5_080_000);
    }
    assert_eq!(body.pins.len() + body.supplies.len(), count);
    Ok(())
}

#[test]
fn cern_logic_interfaces_preserve_pll_units_bus_paths_and_driver_leads() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("interfaces.tsm");
    for (name, unit, order, prefix, mark, count) in [
        ("744046", 1, HC4046, "GFB", "RS", 1),
        ("747046", 1, HC7046, "GFB", "LOCK", 1),
        (
            "747046_a",
            1,
            "LD PC1_OUT COMP_IN - - - - - - - - - PC2_OUT SIG_IN C_LD -",
            "GFB",
            "LOCK",
            1,
        ),
        (
            "747046_a",
            2,
            "- - - VCO_OUT INH C1A C1B - VCO_IN DEM_OUT R1 R2 - - - -",
            "GFB",
            "U/f",
            1,
        ),
        (
            "747046_a",
            3,
            "- - - - - - - GND - - - - - - - VCC",
            "GFB",
            "PWR",
            1,
        ),
        (
            "4490",
            1,
            "Ain Bout Cin Dout Ein Fout OSCin VSS OSCout Fin Eout Din Cout Bin Aout VDD",
            "KE",
            "4T",
            6,
        ),
        (
            "4504",
            1,
            "VCC Aout Ain Bout Bin Cout Cin VSS Din Dout Ein Eout MODE Fin Fout VDD",
            "TFC",
            "1",
            6,
        ),
        (
            "741071",
            1,
            "D1 D2 GND GND D3 D4 D5 D6 D7 VCC VCC D8 D9 D10",
            "CF",
            "1",
            10,
        ),
        (
            "741073",
            1,
            "D1 D2 D3 D4 GND GND D5 D6 D7 D8 D9 D10 D11 D12 VCC VCC D13 D14 D15 D16",
            "CF",
            "1",
            16,
        ),
        ("74VMEH22501", 1, DGG, "KFC", "7D", 8),
        (
            "75437",
            1,
            "/1Y 1,2D /2Y GND GND /3Y 3,4D /4Y 4A 3A VCC GND GND G 2A 1A",
            "KFC",
            "CLAMP",
            2,
        ),
        ("UCC27531DBV", 1, "EN IN VDD GND OUTL OUTH", "KFC", "&", 1),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some(prefix), "{name}");
        let (wires, standard) = probe_groups(item, unit, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, unit, 2, &[], &saved, &[])?;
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
        if name == "74VMEH22501" {
            assert_eq!(texts.iter().filter(|&&m| m == "8D").count(), 8);
            for m in ["G3", "H 3EN4   L 3EN5", "G6 / C7 / C8", "~{6}C7", "~{6}C8"] {
                assert!(texts.contains(&m), "{name} {m}");
            }
        }
    }
    Ok(())
}
