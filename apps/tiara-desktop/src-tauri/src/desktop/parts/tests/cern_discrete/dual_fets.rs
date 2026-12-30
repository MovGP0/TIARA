use super::{Fixture, Geometry, find, library, verify_bonded_styles};
use tiara_parts::drawing::Drawing;

fn check_roles(body: &Drawing, name: &str, expected: &[(&str, &str)]) {
    // Repeated IDs such as D1 still have two separate wire sites.
    let mut actual = Vec::new();
    for pin in &body.pins {
        let kind = if pin.name == "NC" {
            "no_connect"
        } else {
            "passive"
        };
        assert_eq!(pin.electrical, kind, "{name} pad {}", pin.number);
        assert_eq!(pin.shape, "line", "{name} pad {}", pin.number);
        actual.push((pin.number.as_str(), pin.name.as_str()));
    }
    actual.sort_unstable();
    let mut wanted = expected.to_vec();
    wanted.sort_unstable();
    assert_eq!(actual, wanted, "{name}");
}

#[test]
fn separate_fet_units_keep_their_own_gates_and_drain_lands() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("units.tsm");
    let items = library("Transistors")?;
    for name in ["2N7002BKS", "2N7002DW", "FDG6332C"] {
        let item = find(&items, name)?;
        for (unit, g, s, d) in [(1, "G1", "S1", "D1"), (2, "G2", "S2", "D2")] {
            let body = verify_bonded_styles(item, unit, &path, &[])?;
            // The DW numbers its two dice in the opposite order.
            let expected = if (unit == 1) == (name == "2N7002DW") {
                [("4", s), ("5", g), ("3", d)]
            } else {
                [("1", s), ("2", g), ("6", d)]
            };
            check_roles(&body, name, &expected);
        }
    }
    for name in ["SI7232DN", "SI7234DP", "SiSB46DN"] {
        for (unit, source, gate, pad) in [(1, "1", "2", "D1"), (2, "3", "4", "D2")] {
            let body = verify_bonded_styles(find(&items, name)?, unit, &path, &[])?;
            let drain = if name == "SI7234DP" { pad } else { "D" };
            check_roles(
                &body,
                name,
                &[(source, "S"), (gate, "G"), (pad, drain), (pad, drain)],
            );
        }
    }
    for (unit, s, g, ds, labels) in [
        (1, "1", "2", ["6", "7"], ["S1", "G1", "D1"]),
        (2, "4", "5", ["3", "8"], ["S2", "G2", "D2"]),
    ] {
        let body = verify_bonded_styles(find(&items, "SiA906EDJ")?, unit, &path, &[&ds])?;
        check_roles(
            &body,
            "SiA906EDJ",
            &[
                (s, labels[0]),
                (g, labels[1]),
                (ds[0], labels[2]),
                (ds[1], labels[2]),
            ],
        );
    }
    Ok(())
}

#[test]
fn fet_packages_preserve_the_common_electrode_and_gate_pairing() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("shared.tsm");
    let items = library("Transistors")?;
    let none: &[&[&str]] = &[];
    for (name, roles, bonds) in [
        ("FDC6321C", &["G1", "S2", "G2", "D2", "S1", "D1"][..], none),
        ("DMN2008LFU", &["S1", "G1", "G2", "S2", "D1/D2"], none),
        ("CPH6904-TL-E", &["D1", "NC", "D2", "G2", "S", "G1"], none),
        (
            "SI5475",
            &["D", "D", "D", "G", "S", "D", "D", "D"],
            &[&["1", "2", "3", "6", "7", "8"]],
        ),
        (
            "ECH8697R",
            &["S1", "G1", "S2", "G2", "D", "D", "D", "D"],
            &[&["5", "6", "7", "8"]],
        ),
    ] {
        let body = verify_bonded_styles(find(&items, name)?, 1, &path, bonds)?;
        numbered_roles(&body, name, roles);
        if name == "CPH6904-TL-E" {
            // Gate 4 starts beside drain 1 but must cross to the lower
            // transistor. Gate 6 crosses back through a gap in its line.
            assert!(body.artwork.graphics.iter().any(|g| {
                matches!(&g.geometry, Geometry::Polyline { points }
                    if matches!(points.as_slice(), [start, _, a, b, _, end]
                        if start[0] == 0 && start[1].abs() == 2_540_000
                           && a[0] < b[0] && a[1].abs() < b[1].abs()
                           && end[0] == 4_318_000 && end[1].abs() == 10_160_000))
            }));
        }
    }
    Ok(())
}

fn numbered_roles(body: &Drawing, name: &str, roles: &[&str]) {
    let numbers: Vec<_> = (1..=roles.len()).map(|i| i.to_string()).collect();
    let expected: Vec<_> = numbers
        .iter()
        .map(String::as_str)
        .zip(roles.iter().copied())
        .collect();
    check_roles(body, name, &expected);
}

#[test]
fn half_bridges_keep_supply_switch_node_and_driver_returns_distinct() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("bridge.tsm");
    let items = library("Transistors")?;
    let power = ["G1", "D1", "D1", "D1", "S2", "S2", "S2", "G2", "SW", "D1"];
    // The test probe sorts net members lexically, including pad 10.
    let bonded: &[&[&str]] = &[&["10", "2", "3", "4"], &["5", "6", "7"]];
    for (name, roles, bonds) in [
        ("FDMC8200", power, bonded),
        ("FDMS7608S", power, bonded),
        (
            "FDPC8011S",
            [
                "HSG", "SW", "SW", "SW", "GND", "GND", "LSG", "V+", "V+", "GND",
            ],
            &[&["2", "3", "4"], &["10", "5", "6"], &["8", "9"]],
        ),
        (
            "FDPC8014S",
            [
                "HSG", "GR", "V+", "V+", "SW", "SW", "SW", "LSG", "GND", "V+",
            ],
            &[&["10", "3", "4"], &["5", "6", "7"]],
        ),
    ] {
        let body = verify_bonded_styles(find(&items, name)?, 1, &path, bonds)?;
        numbered_roles(&body, name, &roles);
        // Only the three SyncFET variants have the additional low-side
        // Schottky branch. Its cathode has two bent ends (five segments).
        let hooks = body
            .artwork
            .graphics
            .iter()
            .filter(|g| {
                matches!(&g.geometry,Geometry::Polyline {points}
                if matches!(points.as_slice(), [a,b,c,d,e,f]
                    if a[1] == b[1] && b[0] == c[0] && c[1] == d[1]
                        && d[0] == e[0] && e[1] == f[1]))
            })
            .count();
        assert_eq!(hooks, usize::from(name != "FDMC8200"), "{name}");
    }
    Ok(())
}
