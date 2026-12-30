use super::{Fixture, Geometry, find, library, netlist, verify_bonded_styles};
use tiara_parts::drawing::Drawing;

#[derive(Clone, Copy)]
enum Cathode {
    Straight,
    Avalanche,
    Schottky,
}

#[test]
fn power_switches_keep_physical_sites_and_three_nets_in_both_styles() -> Result<(), String> {
    use Cathode::{Avalanche, Schottky, Straight};
    let fixture = Fixture::new()?;
    let path = fixture.0.join("power_switch.tsm");
    let items = library("Transistors")?;
    // Drain numbers run left to right on the schematic, independent of pad order.
    let ir = &["5", "6", "7", "8"][..];
    let fds = &["8", "7", "6", "5"][..];
    let exposed = &["9", "8", "7", "6", "5"][..];
    let common = &["D"; 4][..];
    for (name, drains, n_channel, cathode) in [
        ("FDS2582", fds, true, Straight),
        ("FDS86267P", fds, false, Straight),
        ("IRF7413PBF", ir, true, Avalanche),
        ("IRF7424PBF", ir, false, Avalanche),
        ("IRF7425", ir, false, Avalanche),
        ("IRF7451", ir, true, Avalanche),
        ("IRF7452PBF", ir, true, Avalanche),
        ("IRF7458", ir, true, Avalanche),
        ("IRF7820PBF", ir, true, Avalanche),
        ("IRF9310", ir, false, Straight),
        ("IRF9317", ir, false, Straight),
        ("BSC010NE2", common, true, Straight),
        ("BSC026NE2", common, true, Straight),
        ("BSC050N03", common, true, Straight),
        ("BSZ0506NS", common, true, Straight),
        ("IRFH5025", common, true, Straight),
        ("FDMC7696", exposed, true, Straight),
        ("FDMC8878", exposed, true, Straight),
        ("FDMS8018", exposed, true, Straight),
        ("FDMS8558S", exposed, true, Schottky),
        ("FDMS86101DC", exposed, true, Straight),
        ("FDMS86550", exposed, true, Straight),
        ("RQ3E180AJ", exposed, true, Straight),
        ("STL60P4LLF6", exposed, false, Straight),
    ] {
        let sources = ["1", "2", "3"];
        let numbered = ["5", "6", "7", "8", "9"];
        let mut bonds = Vec::new();
        if name != "BSZ0506NS" {
            bonds.push(&sources[..]);
        }
        if drains != common {
            bonds.push(&numbered[..drains.len()]);
        }
        let body = verify_bonded_styles(find(&items, name)?, 1, &path, &bonds)?;
        let doc = tiara_core::macro_file::read(&path)
            .map_err(|why| why.to_string())?
            .circuit;
        assert_eq!(netlist::nets(&doc).len(), 3, "{name}");
        assert!(netlist::loose_pins(&doc).is_empty(), "{name}");
        check_sites(&body, name, drains)?;
        check_rectifier(&body, name, n_channel, cathode)?;
    }
    Ok(())
}

fn check_sites(body: &Drawing, name: &str, drains: &[&str]) -> Result<(), String> {
    let up = body
        .pins
        .iter()
        .find(|p| p.name == "D")
        .ok_or("missing drain")?
        .position_nm[1]
        .signum();
    let letters = name == "BSZ0506NS";
    let mut expected = vec![(if letters { "G" } else { "4" }, "G", -5_080_000, -7_620_000)];
    let pitch = 2_540_000;
    for (pad, i) in drains.iter().zip(1..=5) {
        expected.push((*pad, "D", i * pitch, 5_080_000));
    }
    let first = if matches!(drains[0], "8" | "9") { 2 } else { 1 };
    for (pad, i) in ["1", "2", "3"].iter().zip(first..) {
        expected.push((
            if letters { "S" } else { *pad },
            "S",
            i * pitch,
            -17_780_000,
        ));
    }
    let mut actual = Vec::new();
    for pin in &body.pins {
        assert_eq!(pin.electrical, "passive", "{name}");
        assert_eq!(pin.shape, "line", "{name}");
        let [x, y] = pin.position_nm;
        actual.push((pin.number.as_str(), pin.name.as_str(), x, y * up));
    }
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected, "{name}");
    Ok(())
}

fn check_rectifier(
    body: &Drawing,
    name: &str,
    n_channel: bool,
    cathode: Cathode,
) -> Result<(), String> {
    let up = body
        .pins
        .iter()
        .find(|p| p.name == "D")
        .ok_or("missing drain")?
        .position_nm[1]
        .signum();
    let lines: Vec<Vec<_>> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| {
            let Geometry::Polyline { points } = &g.geometry else {
                return None;
            };
            Some(points.iter().map(|p| [p[0], p[1] * up]).collect())
        })
        .collect();
    let rise = if n_channel { 440_000 } else { -440_000 };
    let y = -6_350_000 + rise;
    let base = y - 2 * rise;
    let (wing, tip) = if n_channel {
        (6_225_000, 5_525_000)
    } else {
        (5_525_000, 6_225_000)
    };
    let bar = match cathode {
        Cathode::Straight => vec![[7_112_000, y], [8_128_000, y]],
        Cathode::Avalanche => vec![
            [6_877_000, y + 255_000],
            [7_112_000, y],
            [8_128_000, y],
            [8_363_000, y - 255_000],
        ],
        Cathode::Schottky => vec![
            [7_170_000, y + 310_000],
            [6_970_000, y + 310_000],
            [6_970_000, y],
            [8_270_000, y],
            [8_270_000, y - 310_000],
            [8_070_000, y - 310_000],
        ],
    };
    for line in [
        vec![[wing, -5_855_000], [tip, -6_350_000], [wing, -6_845_000]],
        vec![
            [7_112_000, base],
            [8_128_000, base],
            [7_620_000, y],
            [7_112_000, base],
        ],
        bar,
    ] {
        assert!(lines.contains(&line), "{name} missing {line:?}");
    }
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.len() == 4 && l.first() == l.last())
            .count(),
        1,
        "{name}"
    );
    Ok(())
}

#[test]
fn supplemental_switches_preserve_gate_labels_and_protection() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("power_supplement.tsm");
    let items = library("Transistors")?;
    let sources = ["1", "2", "3"];
    let drains = ["1", "2", "5", "6"];
    for (name, gate, source, drain, bond) in [
        ("FDC658AP", "3", "4", "1", &drains[..]),
        ("BSC060P03", "4", "1", "D", &sources[..]),
        ("SI7145DP", "4", "1", "D", &sources[..]),
        ("SQJ461EP-T1", "4", "1", "5", &sources[..]),
    ] {
        let item = find(&items, name)?;
        let body = verify_bonded_styles(item, 1, &path, &[bond])?;
        super::check(&body, gate, "G", "passive")?;
        super::check(&body, source, "S", "passive")?;
        super::check(&body, drain, "D", "passive")?;
        let doc = tiara_core::macro_file::read(&path)
            .map_err(|why| why.to_string())?
            .circuit;
        assert_eq!(netlist::nets(&doc).len(), 3, "{name}");
        match name {
            "FDC658AP" => super::verify_power_fet(item, &path, false, &["4"], &drains)?,
            "SI7145DP" => super::verify_power_fet(item, &path, false, &sources, &["D"; 4])?,
            "BSC060P03" => {
                super::check_power_pins(name, &body, &sources, &["D"; 4])?;
                for style in 1..=2 {
                    let (_, view) = super::probe_groups(item, 1, style, &[], &path, &[&sources])?;
                    let triangles=view.artwork.graphics.iter().filter(|g|matches!(&g.geometry,Geometry::Polyline{points} if points.len()==4 && points.first()==points.last())).count();
                    // Two input clamps plus the body diode. Standard also fills the substrate arrow.
                    assert_eq!(
                        triangles,
                        if style == 1 { 4 } else { 3 },
                        "{name} style {style}"
                    );
                }
            }
            _ => check_rectifier(&body, name, false, Cathode::Straight)?,
        }
    }
    Ok(())
}

#[test]
fn dmc2053uvtq_keeps_a_separate_gate_and_return_on_each_channel() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("dmc.tsm");
    let items = library("Transistors")?;
    let item = find(&items, "DMC2053UVTQ")?;
    for (unit, terminals) in [
        (1, [("1", "G1"), ("5", "S1"), ("6", "D1")]),
        (2, [("3", "G2"), ("2", "S2"), ("4", "D2")]),
    ] {
        let body = verify_bonded_styles(item, unit, &path, &[])?;
        assert_eq!(body.pins.len(), 3);
        for (pad, label) in terminals {
            super::check(&body, pad, label, "passive")?;
        }
        let (wing, tip) = if unit == 1 {
            (5_030_000, 4_190_000)
        } else {
            (4_190_000, 5_030_000)
        };
        assert!(
            body.artwork
                .graphics
                .iter()
                .any(|g| matches!(&g.geometry,Geometry::Polyline{points}
          if matches!(points.as_slice(),[a,b,c] if a[0]==wing && b[0]==tip && c[0]==wing)))
        );
    }
    Ok(())
}
