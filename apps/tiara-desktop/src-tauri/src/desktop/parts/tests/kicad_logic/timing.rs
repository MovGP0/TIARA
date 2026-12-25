use super::{Drawing, Geometry};

pub(super) fn check(body: &Drawing, lib: &str, name: &str, unit: u16) {
    let iec = body.style_name == "IEC 60617";
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{name} unit {unit} pin {n}"))
    };
    let label = |v: &str| {
        body.artwork
            .graphics
            .iter()
            .any(|g| matches!(&g.geometry, Geometry::Text { label } if label.value == v))
    };
    match name {
        "4017" | "4022" => {
            assert_eq!(pin("13").name, "INH");
            assert_eq!(pin("13").shape == "inverted", iec);
            assert_eq!(pin("14").shape, "clock");
            assert_eq!(pin("15").shape, "line");
            if iec {
                assert!(
                    label("EN")
                        && label(if name == "4017" {
                            "CTR DIV10"
                        } else {
                            "CTR DIV8"
                        })
                );
            }
        }
        "4047" => {
            for pad in ["1", "2", "3"] {
                assert_eq!(pin(pad).electrical, "passive");
            }
            assert_eq!(pin("6").shape, "inverted_clock");
            assert_eq!(pin("8").shape, "clock");
            assert_eq!(pin("12").shape, "clock");
        }
        "74AHC1G4210" => {
            assert_eq!(pin("1").electrical, "input");
            assert_eq!(pin("2").electrical, "output");
            assert!(!iec || label("CTR DIV1024"));
        }
        "74LVC1G373" | "74LVC1G374" => {
            assert_eq!(pin("1").shape == "clock", name == "74LVC1G374");
            assert_eq!(pin("4").electrical, "tri_state");
            assert_eq!(pin("6").shape == "inverted", iec);
            assert!(!iec || (label("1D") && label("C1") && label("EN")));
        }
        "4098" | "4538" | "4528" | "14528" | "14538" if unit <= 2 => {
            let [cx, rc, clear, rising, falling, inverted] = if unit == 1 {
                ["1", "2", "3", "4", "5", "7"]
            } else {
                ["15", "14", "13", "12", "11", "9"]
            };
            // MC14528B and MC14538B tie the capacitor return to VSS.
            if name == "14528" || (lib == "4xxx_IEEE" && matches!(name, "4528" | "4538")) {
                assert_eq!(pin(cx).name, "VSS");
                assert_eq!(pin(cx).electrical, "power_in");
            } else {
                assert_eq!(pin(cx).electrical, "passive");
            }
            assert_eq!(pin(rc).electrical, "passive");
            assert_eq!(pin(rising).shape, "clock");
            assert_eq!(pin(falling).shape, "inverted_clock");
            if iec {
                assert_eq!(pin(clear).shape, "inverted");
                assert_eq!(pin(inverted).shape, "inverted");
            }
        }
        "74LS122" => {
            for pad in ["9", "11", "13"] {
                assert_eq!(pin(pad).electrical, "passive");
            }
        }
        "74LVC1G123" if unit == 1 => {
            assert_eq!(pin("5").name, "Q");
            assert_eq!(pin("6").electrical, "passive");
            assert_eq!(pin("7").electrical, "passive");
        }
        "74LS123" | "74AHCT123" | "74HC123" | "74HCT123" | "74LS221" if unit <= 2 => {
            let [a, b, clear, cx, rc] = if unit == 1 {
                ["1", "2", "3", "14", "15"]
            } else {
                ["9", "10", "11", "6", "7"]
            };
            assert_eq!(pin(cx).electrical, "passive");
            assert_eq!(pin(rc).electrical, "passive");
            if iec {
                assert_eq!(pin(a).shape, "inverted");
                assert_eq!(pin(b).shape, "line");
                assert_eq!(pin(clear).shape, "inverted");
                assert_eq!(label("1"), name == "74LS221");
            }
        }
        _ => {}
    }
}
