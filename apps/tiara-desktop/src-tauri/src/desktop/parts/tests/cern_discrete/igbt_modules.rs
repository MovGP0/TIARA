use super::{Fixture, Geometry, check, find, library, verify_bonded_styles};

fn check_diodes(body: &tiara_parts::drawing::Drawing, count: usize, name: &str) {
    let (upper, lower) = if count == 4 {
        ("G_AH", "E_AH")
    } else {
        ("C1", "E2")
    };
    let y = |pin: &str| {
        body.pins
            .iter()
            .find(|p| p.name == pin)
            .map(|p| p.position_nm[1])
    };
    let toward_collector = y(upper).cmp(&y(lower));
    assert_ne!(toward_collector, std::cmp::Ordering::Equal);
    let mut tips = 0;
    for graphic in &body.artwork.graphics {
        let Geometry::Polyline { points } = &graphic.geometry else {
            continue;
        };
        if let [a, b, c, end] = points.as_slice()
            && a == end
            && a[1] == b[1]
        {
            // The cathode is at the upper end of each antiparallel path.
            assert_eq!(c[1].cmp(&a[1]), toward_collector, "{name} reversed diode");
            assert!(body.artwork.graphics.iter().any(|g|matches!(&g.geometry,Geometry::Polyline{points}
               if matches!(points.as_slice(),[l,r] if l[1]==c[1] && r[1]==c[1] && l[0].min(r[0])<c[0] && l[0].max(r[0])>c[0]))),"{name} missing diode bar");
            tips += 1;
        }
    }
    assert_eq!(tips, count, "{name} diode count");
}

#[test]
fn half_bridges_only_wire_contacts_on_the_selected_board() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("half-bridge.tsm");
    let items = library("Transistors")?;
    for (name, pads) in [
        (
            "2MBI150U4A-120",
            &[("C1", "C1"), ("C2E1", "C2E1"), ("E2", "E2")][..],
        ),
        (
            "APTGT100A120D1G",
            &[("3", "C1"), ("1", "C2E1"), ("2", "E2")],
        ),
        ("FF150R12RT4", &[("3", "C1"), ("1", "E1/C2"), ("2", "E2")]),
        (
            "FF150R12RT4_a",
            &[
                ("3", "C1"),
                ("1", "E1/C2"),
                ("2", "E2"),
                ("4", "G1"),
                ("5", "E1"),
                ("6", "G2"),
                ("7", "E2"),
            ],
        ),
    ] {
        let bonds: &[&[&str]] = if name == "FF150R12RT4_a" {
            &[&["1", "5"], &["2", "7"]]
        } else {
            &[]
        };
        let body = verify_bonded_styles(find(&items, name)?, 1, &path, bonds)?;
        assert_eq!(body.pins.len(), pads.len(), "{name}");
        for &(pad, label) in pads {
            check(
                &body,
                pad,
                label,
                if label.starts_with('G') {
                    "input"
                } else {
                    "passive"
                },
            )?;
        }
        check_diodes(&body, 2, name);
    }
    Ok(())
}

#[test]
fn four_switch_modules_preserve_rail_isolation_and_auxiliary_emitter_returns() -> Result<(), String>
{
    let fixture = Fixture::new()?;
    let path = fixture.0.join("four-switch.tsm");
    let items = library("Transistors")?;
    // Empty labels mark power terminals carried off the gate board.
    let ks4 = &[
        "G_AH", "E_AH", "G_AL", "E_AL", "G_BL", "E_BL", "G_BH", "E_BH", "DC_B-", "DC_B-", "DC_B+",
        "DC_B+", "AC_B", "AC_B", "AC_B", "AC_A", "AC_A", "AC_A", "NTC", "NTC", "DC_A+", "DC_A+",
        "DC_A-", "DC_A-",
    ][..];
    let ms4 = &[
        "E_BL", "G_BL", "E_BH", "G_BH", "DC-", "DC+", "NTC", "NTC", "G_AH", "E_AH", "G_AL", "E_AL",
        "AC_A", "AC_B",
    ][..];
    let gate = &[
        "E_BL", "G_BL", "E_BH", "G_BH", "", "", "NTC", "NTC", "G_AH", "E_AH", "G_AL", "E_AL",
    ][..];
    let isolated: &[&[&str]] = &[
        &["21", "22"],
        &["16", "17", "18", "2"],
        &["23", "24", "4"],
        &["11", "12"],
        &["13", "14", "15", "8"],
        &["10", "6", "9"],
    ];
    let shared: &[&[&str]] = &[&["10", "13"], &["14", "3"], &["1", "12", "5"]];
    let gate_only: &[&[&str]] = &[&["1", "12"]];
    for (name, pads, bonds) in [
        ("F4-75R12KS4", ks4, isolated),
        ("F4-75R12MS4", ms4, shared),
        ("F4-75R12MS4_a", gate, gate_only),
    ] {
        let body = verify_bonded_styles(find(&items, name)?, 1, &path, bonds)?;
        assert_eq!(
            body.pins.len(),
            pads.iter().filter(|s| !s.is_empty()).count(),
            "{name}"
        );
        for (index, &label) in pads.iter().enumerate() {
            if !label.is_empty() {
                check(
                    &body,
                    &(index + 1).to_string(),
                    label,
                    if label.starts_with('G') {
                        "input"
                    } else {
                        "passive"
                    },
                )?;
            }
        }
        check_diodes(&body, 4, name);
    }
    Ok(())
}
