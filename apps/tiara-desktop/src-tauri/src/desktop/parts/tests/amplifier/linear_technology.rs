use super::packages::{PinCheck, check_packages};

// ADI LT6230 p2, LTC1152 p2, LTC6081 p2, LTC6228/6229 Rev B
// pp2 and 16, LTC6269 p2, and LTC6362 pp2 and 9.
#[test]
fn linear_technology_amplifier_packages_keep_bias_and_shutdown_routes() -> Result<(), String> {
    check_packages(
        &[
            ("LT6230xS6", "3 4 1 5 2 6", ""),
            ("LTC1152", "3 2 6 1 5 8 4 7", ""),
            (
                "LTC6081xDD LTC6229xDD LTC6269xDD",
                "3 2 1 5|7 8 9 6|4,11 10",
                "",
            ),
            ("LTC6228xS8", "3 2 6,1 8 4,5 7", ""),
            ("LTC6362xDD", "8 1 4 5 2 7 3 6,9", ""),
            ("LTC6362xMS8", "8 1 4 5 2 7 3 6", ""),
        ],
        special_pins,
    )
}

fn special_pins(name: &str) -> &'static [PinCheck] {
    match name {
        "LT6230xS6" => &[("1", "", "tri_state"), ("5", "~{ENABLE}", "input")],
        "LTC1152" => &[
            ("1", "~{SHDN}", "input"),
            ("5", "COMP", "passive"),
            ("6", "", "tri_state"),
            ("8", "CP", "output"),
        ],
        "LTC6081xDD" | "LTC6229xDD" | "LTC6269xDD" => &[
            ("1", "", "tri_state"),
            ("9", "", "tri_state"),
            ("5", "~{SD_A}", "input"),
            ("6", "~{SD_B}", "input"),
            ("4", "V-", "power_in"),
            ("11", "V-", "passive"),
        ],
        "LTC6228xS8" => &[
            ("1", "FB", "bidirectional"),
            ("6", "", "tri_state"),
            ("8", "~{SHDN}", "input"),
        ],
        "LTC6362xDD" | "LTC6362xMS8" => &[
            ("1", "-", "input"),
            ("8", "+", "input"),
            ("2", "VOCM", "input"),
            ("7", "~{SHDN}", "input"),
            ("4", "OUT+", "output"),
            ("5", "OUT-", "output"),
        ],
        _ => panic!("missing amplifier {name}"),
    }
}

// A lone wire on FB must still see the tri-state driver.
#[test]
fn ltc_amplifier_packages_keep_the_feedback_driver_and_exposed_pad_size() -> Result<(), String> {
    use super::{Asset, Fixture, Path, Point, files, placement};
    use tiara_circuit::netlist;
    use tiara_core::{electrical_rules::PinElectricalType, macro_file, rules_check};

    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Amplifier_Operational.kicad_sym");
    let items = files::load(&path, None)?;
    let find = |name: &str| {
        items
            .iter()
            .find(|it| it.name == name)
            .ok_or_else(|| name.to_owned())
    };
    let Asset::Symbol(dual) = &find("LTC6081xDD")?.asset else {
        return Err("Missing dual".into());
    };
    for key in ["Footprint", "ki_fp_filters"] {
        assert!(
            dual.fields
                .iter()
                .any(|f| f.name == key && f.value.contains("EP1.65x2.38mm"))
        );
    }
    let item = find("LTC6228xS8")?;
    let saved = fixture.0.join("tap.tsm");
    for style in [1, 2] {
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&placement(item, 1, style)?, Point::new(40, 40))?;
        let part = &state.parts[0];
        let pins = part.pin_places();
        let at = |n: &str| {
            pins.iter()
                .find(|(num, _)| *num == n)
                .map(|p| p.1)
                .ok_or("lost pad")
        };
        let from = at("1")?;
        let out = at("6")?;
        assert_ne!(from, out);
        editor.edit(crate::Edit::Wire {
            from,
            to: Point::new(from.x + 3, from.y),
        })?;
        editor.save(&saved)?;
        let doc = macro_file::read(&saved)
            .map_err(|why| why.to_string())?
            .circuit;
        let net = netlist::net_at(&doc, from).ok_or("lost feedback")?;
        assert!(net.holds(out));
        assert_eq!(net.pins.len(), 2);
        for n in ["6", "1"] {
            assert!(net.pins.contains(&(part.id, n.into())));
        }
        let nodes = rules_check::schematic_of(&doc).connectivity_source;
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].pins.len(), 1);
        assert_eq!(
            nodes[0].pins[0].electrical_type,
            PinElectricalType::ThreeState
        );
    }
    Ok(())
}
