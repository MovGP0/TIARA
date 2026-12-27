use super::Drawing;

pub(super) fn check(body: &Drawing, lib: &str, name: &str, unit: u16) {
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{lib}:{name} unit {unit} pad {n}"))
    };
    match (lib, name) {
        ("4xxx", "4007UB") => {
            let gate = ["6", "3", "10"][usize::from(unit) - 1];
            assert_eq!(pin(gate).electrical, "input");
            let terminals: &[(&str, &str)] = match unit {
                1 => &[("13", "DP1"), ("8", "DN1"), ("7", "VSS"), ("14", "VDD")],
                2 => &[("1", "DP2"), ("5", "DN2"), ("2", "SP2"), ("4", "SN2")],
                _ => &[("9", "SN3"), ("11", "SP3"), ("12", "DN/P3")],
            };
            for &(n, signal) in terminals {
                assert_eq!(pin(n).name, signal);
            }
        }
        ("4xxx", "4046") => {
            assert_eq!(pin("3").name, "COMP_IN");
            assert_eq!(pin("14").name, "SIG_IN");
            for n in ["6", "7", "11", "12", "15"] {
                assert_eq!(pin(n).electrical, "passive");
            }
            assert_eq!(pin("13").electrical, "tri_state");
        }
        ("Timer", _) => timer(body, name, unit),
        ("Logic_LevelTranslator", _) => translator(body, name),
        _ => {}
    }
}

fn timer(body: &Drawing, name: &str, unit: u16) {
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{name} unit {unit} pad {n}"))
    };
    let check = |n: &str, role: &str, shape: &str| {
        assert_eq!(pin(n).electrical, role, "{name} pad {n}");
        assert_eq!(pin(n).shape, shape, "{name} pad {n}");
    };
    match name {
        "LTC6909" => {
            // PH2..PH0 = 000 puts all eight clock outputs in high impedance.
            for pad in 5..=12 {
                check(&pad.to_string(), "tri_state", "line");
            }
        }
        "TPL5010" => {
            check("5", "output", "line");
            check("6", "open_collector", "inverted");
        }
        "TPL5110" | "TPL5111" => {
            // DRVn on the 5111 enables the regulator when high.
            check(
                "5",
                "output",
                if name == "TPL5110" {
                    "inverted"
                } else {
                    "line"
                },
            );
            for n in ["3", "4", "6"] {
                check(n, "input", "line");
            }
        }
        "MIC1551YM5" => {
            check("4", "input", "inverted");
            check("5", "input", "line");
            check("3", "output", "line");
        }
        "MIC1553YM5" => {
            check("3", "input", "line");
            check("5", "output", "line");
        }
        "NE567" | "SE567" => {
            check("8", "open_collector", "inverted");
            for n in ["1", "2", "5", "6"] {
                check(n, "passive", "line");
            }
        }
        _ if name.contains("4541") => {
            for n in ["1", "2", "8"] {
                check(n, "output", "line");
            }
            for n in ["3", "6", "9", "10", "12", "13"] {
                check(n, "input", "line");
            }
            check("5", "input", "inverted");
        }
        _ if name.contains("555") || name.contains("556") || name.starts_with("MC1455") => {
            // Order is ground, trigger, output, reset, control, threshold, discharge, supply.
            let [
                ground,
                trigger,
                out,
                reset,
                control,
                threshold,
                discharge,
                supply,
            ] = match name {
                "LMC555xTP" => ["A3", "B3", "C3", "C2", "C1", "B1", "A1", "A2"],
                "TLC555xPW" => ["1", "3", "5", "7", "8", "10", "12", "14"],
                _ if name.contains("556") && unit == 1 => ["7", "6", "5", "4", "3", "2", "1", "14"],
                _ if name.contains("556") => ["7", "8", "9", "10", "11", "12", "13", "14"],
                _ => ["1", "2", "3", "4", "5", "6", "7", "8"],
            };
            check(ground, "power_in", "line");
            check(supply, "power_in", "line");
            assert_eq!(
                pin(supply).name,
                if name.starts_with("ICM") || name.starts_with("TLC") {
                    "VDD"
                } else {
                    "VCC"
                }
            );
            check(trigger, "input", "inverted");
            check(out, "output", "line");
            check(reset, "input", "inverted");
            assert!(pin(control).name.ends_with("CONT"));
            check(threshold, "input", "line");
            check(discharge, "open_collector", "line");
            assert!(pin(discharge).name.ends_with("DISCH"));
        }
        _ => {}
    }
}

fn translator(body: &Drawing, name: &str) {
    let pin = |n: &str| body.terminal(n).unwrap_or_else(|| panic!("{name} pad {n}"));
    let low = |n: &str| {
        assert_eq!(pin(n).shape, "inverted");
        assert_eq!(pin(n).electrical, "input");
    };
    let channels = match name {
        "CD40109BPW" => {
            for n in ["2", "7", "9", "15"] {
                assert_eq!(pin(n).electrical, "input");
                assert_eq!(pin(n).shape, "line");
            }
            for n in ["4", "5", "11", "13"] {
                assert_eq!(pin(n).electrical, "tri_state");
            }
            assert_eq!(pin("1").name, "VCC");
            assert_eq!(pin("16").name, "VDD");
            return;
        }
        "SN74AUP1T34DCK" | "SN74LV1T34DBV" | "SN74LV1T34DCK" => {
            assert_eq!(pin("2").electrical, "input");
            assert_eq!(pin("4").electrical, "output");
            return;
        }
        "SN74LV1T125DCK" | "SN74LV1T125DBV" => {
            low("1");
            assert_eq!(pin("4").electrical, "tri_state");
            return;
        }
        "SN74LVC1T45DBV" | "SN74LVC1T45DCK" | "SN74LVC1T45DRL" => {
            assert_eq!(pin("5").name, "DIR");
            1
        }
        "74LVC2T45DC" | "74LVCH2T45DC" | "SN74LVC2T45DCUR" => {
            assert_eq!(pin("5").name, "DIR");
            assert_eq!(
                pin("7").name,
                if name.starts_with("SN") { "B1" } else { "1B" }
            );
            2
        }
        "SN74AVC4T245PW" => {
            low("14");
            low("15");
            assert_eq!(pin("2").name, "1DIR");
            assert_eq!(pin("3").name, "2DIR");
            4
        }
        "SN74AVC8T245PW" | "SN74LVC8T245" => {
            low("22");
            for n in ["11", "12", "13"] {
                assert_eq!(pin(n).name, "GND");
            }
            for n in ["23", "24"] {
                assert_eq!(pin(n).name, "VCCB");
            }
            assert_eq!(pin("1").name, "VCCA");
            8
        }
        "SN74LVC245APW" => {
            low("19");
            assert_eq!(pin("1").name, "DIR");
            8
        }
        _ => return,
    };
    assert_eq!(
        body.pins
            .iter()
            .filter(|p| p.electrical == "bidirectional")
            .count(),
        2 * channels,
        "{name}"
    );
}
