use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::verify_wired_styles;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

fn labels(drawing: &Drawing) -> Vec<&str> {
    drawing
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn te_power_relays_keep_their_coils_and_contact_roles() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("power.tsm");
    let items = library("Relays")?;
    let cases: &[(&str, &[&str])] = &[
        (
            "TYCO-SCHRACK_MSR Form C",
            &["A1:A1 A2:A2", "11:C 12:NC 14:NO"],
        ),
        ("TYCO-SCHRACK_RYII CO", &["A1:A1 A2:A2", "11:C 12:NC 14:NO"]),
        ("TYCO-SCHRACK_SNR Form A", &["A1:A1 A2:A2", "11:C 14:NO"]),
        (
            "TYCO-SCHRACK_SNR Form C",
            &["A1:A1 A2:A2", "11:C 12:NC 14:NO"],
        ),
        ("TYCO_PCH", &["1:COIL1 2:COIL2", "3:C 5:NC 4:NO"]),
        ("TYCO_PE01", &["A1:SET+ A2:SET-", "11:C 12:NC 14:NO"]),
        (
            "TYCO_PT5710xx",
            &[
                "A1:A1 A2:A2",
                "11:C 12:NC 14:NO",
                "21:C 22:NC 24:NO",
                "31:C 32:NC 34:NO",
                "41:C 42:NC 44:NO",
            ],
        ),
        (
            "TYCO_SCHRACK_PT2",
            &["13:A1 14:A2", "9:C 1:NC 5:NO", "12:C 4:NC 8:NO"],
        ),
        (
            "TYCO_SCHRACK_RT21xxxx",
            &["A1:A1 A2:A2", "11:C 12:NC 14:NO"],
        ),
        (
            "TYCO_SCHRACK_RT314FXX",
            &["A1:RESET- A3:COM+ A2:SET-", "11:C 12:NC 14:NO"],
        ),
        (
            "TYCO_SCHRACK_RT31xxxx",
            &["A1:A1 A2:A2", "11:C 12:NC 14:NO"],
        ),
        (
            "TYCO_SCHRACK_RT42xxxx",
            &["A1:A1 A2:A2", "11:C 12:NC 14:NO", "21:C 22:NC 24:NO"],
        ),
        (
            "TYCO_SCHRACK_RT44xxxx",
            &["A1:A1 A2:A2", "11:C 14:NO", "21:C 24:NO"],
        ),
        (
            "TYCO_SCHRACK_RTD1xxxx",
            &["A1:A1 A2:A2", "11:C 12:NC 14:NO"],
        ),
    ];
    for &(suffix, units) in cases {
        let item = find(&items, &format!("REL_{suffix}"))?;
        for (unit, expected) in (1_u16..).zip(units) {
            let drawing = verify_wired_styles(item, unit, &saved)?;
            assert_eq!(
                drawing.pins.len(),
                expected.split_whitespace().count(),
                "{suffix}"
            );
            for role in expected.split_whitespace() {
                let (number, name) = role.split_once(':').ok_or("invalid contact role")?;
                check(&drawing, number, name, "passive")?;
            }
            let graphics = &drawing.artwork.graphics;
            let captions = labels(&drawing);
            let windings = match suffix {
                "TYCO_PE01" => 1,
                "TYCO_SCHRACK_RT314FXX" => 2,
                _ => 0,
            };
            let magnets=graphics.iter().filter(|g|g.fill==Fill::Outline && matches!(&g.geometry,Geometry::Polyline{points} if points.len()==9 && points.first()==points.last())).count();
            assert_eq!(magnets, if unit == 1 { windings } else { 0 });
            assert_eq!(captions.contains(&"SET"), windings > 0 && unit == 1);
            assert_eq!(
                captions.contains(&"RESET"),
                windings == 2 || windings == 1 && unit == 2
            );
            let ac = suffix == "TYCO_SCHRACK_RT21xxxx" && unit == 1;
            assert_eq!(
                graphics
                    .iter()
                    .filter(|g| matches!(&g.geometry, Geometry::Arc { .. }))
                    .count(),
                if ac { 2 } else { 0 }
            );
        }
    }
    Ok(())
}

#[test]
fn mt32_terminal_labels_remain_a_guide_to_the_socket() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("mt32.tsm");
    let items = library("Relays")?;
    let item = find(&items, "REL_TYCO_SCHRACK_MT32")?;
    let super::Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert!(symbol.exclude_from_sim && symbol.on_board && symbol.include_in_bom);
    for (unit, want) in (1_u16..).zip([
        ["2", "10", "LED"],
        ["11", "8", "9"],
        ["6", "5", "7"],
        ["1", "4", "3"],
    ]) {
        let drawing = verify_wired_styles(item, unit, &saved)?;
        assert!(drawing.pins.is_empty());
        assert_eq!(labels(&drawing), want);
    }
    Ok(())
}
