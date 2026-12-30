use super::{Fixture, find, library, verify_bonded_styles};
use tiara_parts::drawing::Drawing;

fn terminals(body: &Drawing, name: &str, expected: &[(&str, &str)]) {
    let mut actual = Vec::new();
    for pin in &body.pins {
        let role = match (name, pin.number.as_str(), pin.name.as_str()) {
            (_, _, "NC" | "DNC" | "SS") => "no_connect",
            ("ZXGD3006E6", _, "VCC" | "VEE") | ("FDC6331L", _, "VIN,R1") => "power_in",
            ("ZXGD3006E6", _, "IN") | ("FDC6331L", _, "ON/OFF") => "input",
            ("ZXGD3006E6", _, "SOURCE" | "SINK") => "open_emitter",
            ("FDC6331L", "2", "VOUT,C1") => "power_out",
            _ => "passive",
        };
        assert_eq!(pin.electrical, role, "{name} pin {}", pin.number);
        assert_eq!(pin.shape, "line", "{name} pin {}", pin.number);
        actual.push((pin.number.as_str(), pin.name.as_str()));
    }
    actual.sort_unstable();
    let mut wanted = expected.to_vec();
    wanted.sort_unstable();
    assert_eq!(actual, wanted, "{name}");
}

fn consecutive(body: &Drawing, name: &str, labels: &[&str]) {
    let numbers: Vec<_> = (1..=labels.len()).map(|n| n.to_string()).collect();
    let expected: Vec<_> = numbers
        .iter()
        .zip(labels)
        .map(|(n, v)| (n.as_str(), *v))
        .collect();
    terminals(body, name, &expected);
}

#[test]
fn isolated_arrays_keep_transistor_order_and_unbonded_package_pads() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("arrays.tsm");
    let items = library("Transistors")?;
    // Base, emitter, collector from each package drawing, in CERN unit order.
    for (name, triples, extra) in [
        (
            "HFA3096BZ",
            [
                ("1", "2", "3"),
                ("5", "4", "6"),
                ("8", "7", "9"),
                ("11", "10", "12"),
                ("14", "13", "15"),
            ],
            &[("16", "NC")][..],
        ),
        (
            "HFA3127RZ",
            [
                ("13", "14", "15"),
                ("2", "1", "16"),
                ("6", "5", "4"),
                ("7", "8", "9"),
                ("12", "11", "10"),
            ],
            &[("3", "NC"), ("17", "EP")],
        ),
    ] {
        for (unit, (base, emitter, collector)) in (1..=5).zip(triples) {
            let body = verify_bonded_styles(find(&items, name)?, unit, &path, &[])?;
            let mut expected = vec![(base, "B"), (emitter, "E"), (collector, "C")];
            if unit == 1 {
                expected.extend_from_slice(extra);
            }
            terminals(&body, name, &expected);
        }
    }
    for (unit, c, b, e) in [(1, "1", "2", "3"), (2, "7", "6", "5")] {
        let body = verify_bonded_styles(find(&items, "MAT03")?, unit, &path, &[])?;
        terminals(&body, "MAT03", &[(c, "C"), (b, "B"), (e, "E")]);
    }
    Ok(())
}

#[test]
fn separate_substrates_gates_and_driver_outputs_survive_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("signals.tsm");
    let items = library("Transistors")?;
    for (name, labels) in [
        (
            "LSK389A_SOIC_8L",
            &["S1", "D1", "SS", "G1", "S2", "D2", "SS", "G2"][..],
        ),
        ("SST213", &["BODY", "S", "D", "G"]),
        ("BSS83", &["SUB", "S", "D", "G"]),
        ("BF998", &["S", "D", "G2", "G1"]),
        ("3N163", &["D", "G", "SUB/CASE", "S"]),
        ("3N163 [alt]", &["D", "G", "SUB/CASE", "S"]),
        ("2N3810", &["C1", "B1", "E1", "E2", "B2", "C2"]),
        ("MJD117", &["B", "E", "C"]),
        ("BU941P", &["B", "C", "E"]),
        ("ZXGD3006E6", &["VCC", "IN", "VEE", "SINK", "DNC", "SOURCE"]),
        ("DMP3007SPS", &["S", "G", "D"]),
        ("RUM001L02", &["G", "S", "D"]),
    ] {
        let body = verify_bonded_styles(find(&items, name)?, 1, &path, &[])?;
        consecutive(&body, name, labels);
    }
    Ok(())
}

#[test]
fn only_common_copper_and_device_bonds_join_numbered_lands() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("power.tsm");
    let items = library("Transistors")?;
    let drains: &[&[&str]] = &[&["1", "2", "5", "6"]];
    for (name, labels, bonds) in [
        ("IRLTS2242", &["D", "D", "G", "S", "D", "D"][..], drains),
        (
            "AON2409",
            &["D", "D", "G", "S", "D", "D", "S", "D"],
            &[&["1", "2", "5", "6", "8"], &["4", "7"]],
        ),
        // The PowerFLAT switch node is independent of both copper islands.
        (
            "STL60N32N3LL",
            &["G1", "D1", "D1", "D1", "S2", "S2", "S2", "G2", "S1D2"],
            &[&["2", "3", "4"], &["5", "6", "7"]],
        ),
        (
            "FDC6331L",
            &["R2", "VOUT,C1", "VOUT,C1", "VIN,R1", "ON/OFF", "R1,C1"],
            &[&["2", "3"]],
        ),
    ] {
        let body = verify_bonded_styles(find(&items, name)?, 1, &path, bonds)?;
        consecutive(&body, name, labels);
    }
    Ok(())
}
