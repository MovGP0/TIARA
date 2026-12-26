use tiara_parts::{Component, drawing::Geometry};

#[test]
fn kicad_transistors_keep_switching_polarity_and_tab_bonds() -> Result<(), String> {
    super::check_libraries(
        [
            ("Transistor_Array", 26),
            ("Transistor_FET_Other", 17),
            ("Transistor_IGBT", 2),
        ],
        check,
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|pin| pin.style == style && pin.number == number)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    match name {
        "BSP75N" | "BSP76" | "NCV8402xST" | "BTS4140N" => {
            assert_eq!(component.field("Footprint"), "Package_TO_SOT_SMD:SOT-223");
            let tab = pad("4");
            assert!(tab.hidden);
            let bond = pad(if name == "BSP75N" { "3" } else { "2" });
            assert_eq!(tab.position_nm, bond.position_nm, "{name}");
            assert_eq!(tab.name, bond.name, "{name}");
            if name == "BTS4140N" {
                assert_eq!(pad("1").shape, "inverted");
                assert_eq!(pad("2").electrical, "power_in");
                assert_eq!(pad("3").electrical, "output");
            }
        }
        "SP010N70T8" | "DN2540N5-G" | "DN2540N8-G" | "DN2540N3-G" => {
            let order = if name == "DN2540N3-G" {
                ["S", "G", "D"]
            } else {
                ["G", "D", "S"]
            };
            assert_eq!(["1", "2", "3"].map(|n| pad(n).name.as_str()), order);
            check_channel(component, style, name == "SP010N70T8");
        }
        "IRG4PF50W" | "STGP7NC60HD" => {
            assert_eq!(
                ["1", "2", "3"].map(|n| pad(n).name.as_str()),
                ["G", "C", "E"]
            );
        }
        "VNB35N07xx-E" | "VNP35N07xx-E" | "VNP10N07" => {
            assert_eq!(pad("1").electrical, "bidirectional");
        }
        _ if name.starts_with("Q_NMOS_Depletion_") => {
            let order = ["1", "2", "3"].map(|n| pad(n).name.as_str()).concat();
            assert!(name.ends_with(&order));
            check_channel(component, style, false);
        }
        _ => check_driver(component, name, style),
    }
}

// Find the vertical channel just to the right of the insulated gate.
// A broken channel distinguishes the enhancement part from the DN2540s.
fn check_channel(component: &Component, style: u16, enhancement: bool) {
    let count = component
        .artwork
        .graphics
        .iter()
        .filter(|g| {
            g.style == style
                && matches!(
                    &g.geometry, Geometry::Polyline {points} if matches!(points.as_slice(),
                    [[x1,y1],[x2,y2]] if x1==x2 && *x1>0 && *x1<1_000_000 && y1!=y2)
                )
        })
        .count();
    assert_eq!(count, if enhancement { 3 } else { 1 });
}

fn check_driver(component: &Component, name: &str, style: u16) {
    let source = name == "A2982" || name.starts_with("TBD");
    let channels = if source || name.starts_with("ULN28") {
        8
    } else {
        7
    };
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let role = if source {
        "open_emitter"
    } else {
        "open_collector"
    };
    assert_eq!(
        pins.iter().filter(|pin| pin.electrical == role).count(),
        channels,
        "{name}"
    );
    for pin in &pins {
        let inverted = pin.electrical == "open_collector"
            || (pin.electrical == "input" && name.starts_with("TBD62785"));
        assert_eq!(
            pin.shape == "inverted",
            inverted,
            "{name} pad {}",
            pin.number
        );
    }
    if !source {
        let com = pins
            .iter()
            .find(|p| p.name == "COM")
            .unwrap_or_else(|| panic!("{name} COM"));
        assert_eq!(com.number, (channels + 2).to_string());
        assert_eq!(
            com.electrical,
            if name.starts_with("TPL7407") {
                "power_in"
            } else {
                "passive"
            }
        );
    }
}
