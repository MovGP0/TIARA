use super::Drawing;

pub(super) fn check(body: &Drawing, lib: &str, name: &str) {
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{lib}:{name} pad {n}"))
    };
    let signal = |n: &str, label: &str, role: &str| {
        assert_eq!(pin(n).name, label, "{name} pad {n}");
        assert_eq!(pin(n).electrical, role, "{name} pad {n}");
    };
    match (lib, name) {
        ("Buffer", "CDCV304") => {
            signal("2", "OE", "input");
            for n in ["3", "5", "7", "8"] {
                assert_eq!(pin(n).electrical, "output");
            }
        }
        ("Buffer", "PI6C5946002ZH") => {
            signal("10", "VREF-AC", "power_out");
            signal("11", "VTH", "input");
            for n in ["5", "6", "15", "16"] {
                assert!(body.terminal(n).is_none());
            }
        }
        ("Timer", "ICM7209") => {
            signal("3", "DISABLE", "input");
            assert_eq!(pin("3").shape, "inverted");
            signal("4", "V+", "power_in");
            signal("8", "GND", "power_in");
            assert!(body.terminal("7").is_none());
        }
        ("Timer", "LTC6994xDCB-1" | "LTC6994xDCB-2") => {
            signal("5", "GND", "power_in");
            signal("7", "GND", "passive");
            assert!(pin("7").hidden);
            assert_eq!(pin("7").position_nm, pin("5").position_nm);
        }
        ("Timer", "LTC6994xS6-1" | "LTC6994xS6-2") => {
            signal("2", "GND", "power_in");
            assert!(body.terminal("7").is_none());
        }
        ("Timer", n) if n.starts_with("LTC6993xS6-") => {
            signal("1", "TRIG", "input");
            let falling = n.ends_with(['3', '4']);
            assert_eq!(
                pin("1").shape,
                if falling { "inverted_clock" } else { "clock" }
            );
        }
        ("Timer", "MN3101" | "MN3102") => {
            let (gnd, supply) = if name == "MN3101" {
                ("1", "3")
            } else {
                ("3", "1")
            };
            signal(gnd, "GND", "power_in");
            signal(supply, "VDD", "power_in");
            signal("8", "VGG_OUT", "power_out");
        }
        ("Timer", "DS1023S") => {
            signal("3", "Q/P0", "bidirectional");
            signal("9", "REF/PWM", "output");
        }
        ("Timer", "8253" | "8254" | "82C54" | "82C54_PLCC") => {
            let (first, last, cs) = if name == "82C54_PLCC" {
                ("2", "9", "24")
            } else {
                ("1", "8", "21")
            };
            signal(first, "D7", "bidirectional");
            signal(last, "D0", "bidirectional");
            signal(cs, "CS", "input");
            assert_eq!(pin(cs).shape, "inverted");
        }
        ("Timer", "AD9513" | "AD9514" | "AD9515") => {
            signal("6", "VREF", "power_out");
            signal("32", "RSET", "passive");
            assert_eq!(pin("5").shape, "inverted");
            if name == "AD9515" {
                assert!(body.terminal("28").is_none());
            } else {
                signal("28", "OUT0", "output");
            }
        }
        ("Timer", "SY58031U" | "SY58032U" | "SY58033U") => {
            signal("4", "VT", "passive");
            signal("5", "VREF-AC", "power_out");
            signal("33", "GND", "passive");
            assert_eq!(pin("30").shape, "inverted");
            assert_eq!(pin("31").shape, "line");
        }
        ("Logic_LevelTranslator", _) => translator(body, name),
        _ => {}
    }
}

fn translator(body: &Drawing, name: &str) {
    let pin = |n: &str| body.terminal(n).unwrap_or_else(|| panic!("{name} pad {n}"));
    let count = |role: &str| body.pins.iter().filter(|p| p.electrical == role).count();
    match name {
        "TXS02612RTW" => {
            assert_eq!(count("bidirectional"), 15);
            assert_eq!(pin("9").electrical, "input");
            for n in ["13", "19"] {
                assert_eq!(pin(n).electrical, "output");
            }
            assert_eq!(pin("25").electrical, "passive");
        }
        "TXU0304BQA" | "TXU0304PW" | "TXU0304RUT" => {
            assert_eq!(count("tri_state"), 4);
            assert_eq!(pin("5").name, "A4Y");
            assert_eq!(pin("5").electrical, "tri_state");
            let b4 = if name.ends_with("RUT") { "7" } else { "10" };
            assert_eq!(pin(b4).name, "B4");
            assert_eq!(pin(b4).electrical, "input");
            if name.ends_with("BQA") {
                assert_eq!(pin("15").electrical, "passive");
            }
        }
        "SN74LVC2T45YZP" => {
            assert_eq!(pin("D2").name, "DIR");
            assert_eq!(count("bidirectional"), 4);
        }
        "TCA9517ADGK" | "TCA9517D" => {
            assert_eq!(count("bidirectional"), 4);
            assert_eq!(pin("5").name, "EN");
        }
        n if n.starts_with("TXB") || n.starts_with("TXS") => {
            let channels = match n
                .trim_start_matches("TX")
                .trim_start_matches(['B', 'S', 'N'])
                .get(..4)
            {
                Some("0101") => 1,
                Some("0102") => 2,
                Some("0104" | "0304") => 4,
                Some("0106") => 6,
                Some("0108") => 8,
                _ => return,
            };
            assert_eq!(count("bidirectional"), 2 * channels, "{n}");
            let oe = body
                .pins
                .iter()
                .find(|p| p.name == "OE")
                .unwrap_or_else(|| panic!("{name} missing OE"));
            assert_eq!(
                oe.shape,
                if n == "TXBN0304RUT" {
                    "inverted"
                } else {
                    "line"
                }
            );
            if matches!(n, "TXB0104BQA" | "TXB0104RGY") {
                assert_eq!(pin("15").electrical, "passive");
            }
        }
        _ => {}
    }
}
