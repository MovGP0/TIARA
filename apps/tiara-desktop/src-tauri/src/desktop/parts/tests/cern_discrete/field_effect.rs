use super::{Fixture, Geometry, check, find, library, verify_bonded_styles};
use tiara_parts::drawing::Drawing;

#[test]
fn field_effect_devices_keep_cern_pad_numbers_and_separate_kelvin_returns() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("fet.tsm");
    let items = library("Transistors")?;
    // The compact two-lead packages use land 3 for the tab, irrespective
    // of which terminal number the manufacturer assigns to that tab.
    let gsd = &["G", "S", "D"][..];
    let gds = &["G", "D", "S"][..];
    let kelvin = &["D", "S", "KS", "G"][..];
    for (name, roles, channel_x) in [
        ("C2M0080170P_v", kelvin, 5_080_000),
        ("C3M0075120K_v", kelvin, 5_080_000),
        ("IMW120R020M1H_h", &["G", "D", "S", "MTG"], 3_810_000),
        ("UF3SC120016K4S_v", kelvin, 6_858_000),
        ("UJ4SC075006K4S_v", kelvin, 6_858_000),
        ("IPA80R280P7", gds, 5_080_000),
        ("IPN80R4K5P7", gsd, 5_080_000),
        ("IPN95R2K0P7", gsd, 5_080_000),
        ("STD7N80K5", gsd, 5_080_000),
        ("STW6N120K3", gds, 5_080_000),
        ("2SK4177", gsd, 5_080_000),
        (
            "N-SIPMOS-D DM 1G 2D 3S 4D",
            &["G", "D", "S", "D"],
            3_810_000,
        ),
        ("N-SIPMOS-D DM 1G 2S 3D", gsd, 3_810_000),
        ("CPC3981Z", gsd, 2_540_000),
        ("BSS308PE", gsd, 5_080_000),
        ("BSS84", gsd, 5_080_000),
        ("2N7002CK", gsd, 5_080_000),
        ("FDV301N", gsd, 5_080_000),
        ("DMN2005K", gsd, 5_080_000),
        ("DMN2020LSN-7", gsd, 5_080_000),
        ("RD3P130SP", gsd, 5_080_000),
        ("RSJ250P10FRA", gsd, 5_080_000),
        ("SFT1443-TL-H", gsd, 5_080_000),
    ] {
        let bonds: &[&[&str]] = if roles.get(3) == Some(&"D") {
            &[&["2", "4"]]
        } else {
            &[]
        };
        let body = verify_bonded_styles(find(&items, name)?, 1, &path, bonds)?;
        assert_eq!(body.pins.len(), roles.len(), "{name}");
        for (i, &role) in roles.iter().enumerate() {
            check(&body, &(i + 1).to_string(), role, "passive")?;
        }
        check_channel(&body, name, channel_x);
        check_protection(&body, name)?;
    }
    Ok(())
}

fn p_channel(name: &str) -> bool {
    matches!(name, "BSS308PE" | "BSS84" | "RD3P130SP" | "RSJ250P10FRA")
}

fn lines(body: &Drawing) -> impl Iterator<Item = &[[i32; 2]]> {
    body.artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } => Some(points.as_slice()),
            _ => None,
        })
}

fn check_channel(body: &Drawing, name: &str, x: i32) {
    let depletion = name.starts_with("N-SIPMOS") || name == "CPC3981Z";
    let segments = lines(body)
        .filter(|line| matches!(line,[a,b] if a[0]==x && b[0]==x))
        .count();
    assert_eq!(segments, if depletion { 1 } else { 3 }, "{name} channel");
    let cascode = matches!(name, "UF3SC120016K4S_v" | "UJ4SC075006K4S_v");
    let mut arrows = 0;
    for line in lines(body) {
        if let [a, tip, b] = line
            && a[0] == b[0]
            && tip[0] != a[0]
            && a[1] + b[1] == 2 * tip[1]
        {
            assert_eq!(tip[0] > a[0], p_channel(name), "{name} polarity");
            arrows += 1;
        }
    }
    assert_eq!(arrows, if cascode { 2 } else { 1 }, "{name} stages");
    if cascode {
        // Mirrored 05-05-09. The JFET gate and source must be in line.
        let y = lines(body).find_map(|line| match line {
            [a, tip, b] if a[0] == b[0] && tip[0] == 8_255_000 => Some(tip[1]),
            _ => None,
        });
        assert!(lines(body).any(|line|matches!(line,[a,b,..]if a[0]==7_620_000 && b[0]<x && Some(a[1])==y && a[1]==b[1])),"{name} intermediate node");
    }
}

fn check_protection(body: &Drawing, name: &str) -> Result<(), String> {
    let y = |role: &str| {
        body.pins
            .iter()
            .find(|p| p.name == role)
            .map(|p| p.position_nm[1])
            .ok_or_else(|| format!("{name} missing {role}"))
    };
    let up = (y("D")? - y("S")?).signum();
    let drain = body
        .pins
        .iter()
        .find(|p| p.name == "D")
        .ok_or("missing D")?
        .position_nm[0];
    let mut rectifiers = 0;
    let mut clamp = Vec::new();
    for line in lines(body) {
        let [a, b, c, end] = line else { continue };
        if a != end {
            continue;
        }
        // The vertex opposite the base points towards the cathode.
        let (tip, base) = if a[0] == b[0] || a[1] == b[1] {
            (c, a)
        } else if b[0] == c[0] || b[1] == c[1] {
            (a, b)
        } else {
            (b, c)
        };
        // Only the internal MOSFET has a diode in a cascode. Its
        // drain lies 0.762 mm to the left of the external drain.
        if tip[0] == drain || (drain == 10_160_000 && tip[0] == drain - 762_000) {
            assert_eq!(
                (tip[1] - base[1]).signum() * up,
                if p_channel(name) { -1 } else { 1 },
                "{name} reverse diode"
            );
            rectifiers += 1;
        } else {
            // The cascode clamp runs vertically. All other gates are on the left.
            clamp.push(if tip[0] == 3_810_000 {
                (base[1] * up, tip[1] * up)
            } else {
                (base[0], tip[0])
            });
        }
    }
    assert_eq!(rectifiers, 1, "{name} intrinsic diode");
    clamp.sort_unstable();
    let directions: Vec<_> = clamp
        .iter()
        .map(|(base, tip)| (tip - base).signum())
        .collect();
    let expected: &[i32] = match name {
        "C2M0080170P_v"
        | "C3M0075120K_v"
        | "IMW120R020M1H_h"
        | "CPC3981Z"
        | "N-SIPMOS-D DM 1G 2D 3S 4D"
        | "N-SIPMOS-D DM 1G 2S 3D" => &[],
        "FDV301N" => &[-1],
        "BSS84" | "IPA80R280P7" | "IPN80R4K5P7" | "IPN95R2K0P7" | "STD7N80K5" | "STW6N120K3"
        | "UF3SC120016K4S_v" | "UJ4SC075006K4S_v" => &[-1, 1],
        _ => &[1, -1],
    };
    assert_eq!(directions, expected, "{name} gate clamp");
    Ok(())
}
