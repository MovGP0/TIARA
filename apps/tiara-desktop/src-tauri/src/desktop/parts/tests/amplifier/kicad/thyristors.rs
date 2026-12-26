use tiara_parts::Component;

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    (name.starts_with("Z01") || name.starts_with("X0202")).then_some(&[&["2", "4"]])
}

#[test]
fn kicad_thyristors_keep_gate_orientation_and_tab_nets() -> Result<(), String> {
    super::check_libraries([("Triac_Thyristor", 52)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let labels = match name {
        "Generic_Triac_A1GA2" => ["A1", "G", "A2"],
        "Generic_Triac_A2A1G" => ["A2", "A1", "G"],
        "Generic_Triac_A2GA1" => ["A2", "G", "A1"],
        "Generic_Triac_GA1A2" => ["G", "A1", "A2"],
        "Generic_Triac_GA2A1" => ["G", "A2", "A1"],
        "BT169B" | "BT169D" | "BT169G" => ["A", "G", "K"],
        "TIC106" | "TIC116" | "TIC126" | "X0202MN" | "X0202NN" => ["K", "A", "G"],
        _ => ["A1", "A2", "G"],
    };
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let pin = |n: &str| {
        pins.iter()
            .find(|p| p.number == n)
            .unwrap_or_else(|| panic!("{name} pad {n}"))
    };
    assert_eq!(pins.iter().filter(|p| !p.hidden).count(), 3, "{name}");
    for (n, label) in ["1", "2", "3"].into_iter().zip(labels) {
        let pad = pin(n);
        let (angle, role) = match label {
            "G" => (0, "input"),
            "A1" | "K" => (90, "passive"),
            "A2" | "A" => (270, "passive"),
            _ => unreachable!(),
        };
        assert!(!pad.hidden);
        assert_eq!(pad.name, label, "{name} pad {n}");
        assert_eq!(pad.angle, angle, "{name} pad {n}");
        assert_eq!(pad.electrical, role, "{name} pad {n}");
    }
    if bonds(name).is_some() {
        assert_eq!(pins.len(), 4);
        let tab = pin("4");
        assert!(tab.hidden);
        assert_eq!(tab.name, labels[1]);
        assert_eq!(tab.electrical, "passive");
        assert_eq!(tab.position_nm, pin("2").position_nm);
        assert_eq!(component.field("Footprint"), "Package_TO_SOT_SMD:SOT-223");
    } else {
        assert_eq!(pins.len(), 3);
    }
    check_ratings(component, name);
}

fn check_ratings(component: &Component, name: &str) {
    let description = component.field("Description");
    match name {
        "BT136-500" | "BT136-600" | "BT136-800" => {
            let voltage = &name[6..];
            assert!(description.contains(&format!("{voltage} V repetitive")));
        }
        "BTA16-800C" | "BTB16-800C" => assert!(description.contains("Unverified")),
        "BTA16-600C" | "BTB16-600C" => assert!(description.contains("verify gate trigger current")),
        "BTA16-600CW" => assert!(description.contains("35 mA, insulated")),
        "BTB16-800SW" => assert!(description.contains("10 mA, non-insulated")),
        "CT401T" => {
            assert!(component.field("Footprint").is_empty());
            assert!(component.field("ki_fp_filters").is_empty());
            assert!(description.contains("SOT-223-3LK"));
        }
        "Z0103MN" | "Z0103NN" => {
            assert!(description.contains("3 mA in QI to QIII and 5 mA in QIV"));
        }
        "Z0107MN" | "Z0107NN" => {
            assert!(description.contains("5 mA in QI to QIII and 7 mA in QIV"));
        }
        _ => {}
    }
}
