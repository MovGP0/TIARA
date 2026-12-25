use super::Drawing;

// Check the saved symbol against the package pinout. The IEEE and compact
// libraries often place equivalent terminals at different coordinates.
pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
    match name {
        "40104" => {
            verify(body, &["1"], "input", "line");
            verify(body, &["11"], "input", "clock");
            verify(body, &["12", "13", "14", "15"], "tri_state", "line");
        }
        "4042" => {
            // Transparent while CLK equals POL. Neither pin clocks an edge.
            verify(body, &["5"], "input", "line");
            level_control(body, "6");
            complementary(body, &[("2", "3"), ("10", "9"), ("11", "12"), ("1", "15")]);
        }
        "4043" | "4044" => check_sr(body, name),
        "4099" => {
            verify(body, &["2", "3"], "input", "line");
            level_control(body, "4");
            for (index, pad) in ["9", "10", "11", "12", "13", "14", "15", "1"]
                .iter()
                .enumerate()
            {
                let output = pin(body, pad);
                assert_eq!(output.name, format!("Q{index}"));
                assert_eq!(output.electrical, "output");
            }
            // Keep the existing Q7 wire in place when adding the missing Q6.
            assert_eq!(pin(body, "1").position_nm, [12_700_000, -15_240_000]);
            assert_eq!(pin(body, "15").position_nm, [12_700_000, -17_780_000]);
        }
        "4508" => {
            let (reset, strobe, disable, outputs) = if unit == 1 {
                ("1", "2", "3", ["5", "7", "9", "11"])
            } else {
                ("13", "14", "15", ["17", "19", "21", "23"])
            };
            verify(body, &[reset, strobe], "input", "line");
            level_control(body, disable);
            verify(body, &outputs, "tri_state", "line");
        }
        "74LS170" | "74LS670" => {
            verify(body, &["11", "12"], "input", "inverted");
            for (n, title) in [("14", "WA"), ("13", "WB"), ("5", "RA"), ("4", "RB")] {
                assert_eq!(pin(body, n).name, title);
            }
            let drive = if name == "74LS170" {
                "open_collector"
            } else {
                "tri_state"
            };
            verify(body, &["10", "9", "7", "6"], drive, "line");
        }
        "74LS256" | "74LS259" => {
            verify(body, &["14", "15"], "input", "inverted");
            verify(
                body,
                &["4", "5", "6", "7", "9", "10", "11", "12"],
                "output",
                "line",
            );
            assert_eq!(
                pin(body, "3").name,
                if name == "74LS256" { "Da" } else { "S2" }
            );
        }
        "74LS279" if unit <= 4 => {
            let (reset, set, output): (&str, &[&str], &str) = match unit {
                1 => ("1", &["2", "3"], "4"),
                2 => ("5", &["6"], "7"),
                3 => ("10", &["11", "12"], "9"),
                _ => ("14", &["15"], "13"),
            };
            verify(body, &[reset], "input", "inverted");
            verify(body, set, "input", "inverted");
            verify(body, &[output], "output", "line");
        }
        _ => check_register(body, name),
    }
}

fn pin<'a>(body: &'a Drawing, pad: &str) -> &'a tiara_parts::Terminal {
    body.terminal(pad)
        .unwrap_or_else(|| panic!("missing pad {pad}"))
}

fn verify(body: &Drawing, pads: &[&str], electrical: &str, shape: &str) {
    for pad in pads {
        let p = pin(body, pad);
        assert_eq!(p.electrical, electrical, "pad {pad}");
        assert_eq!(p.shape, shape, "pad {pad}");
    }
}

fn level_control(body: &Drawing, pad: &str) {
    let shape = if body.style_name == "IEC 60617" {
        "inverted"
    } else {
        "line"
    };
    verify(body, &[pad], "input", shape);
}

fn check_sr(body: &Drawing, name: &str) {
    let (outputs, sets, resets, shape) = if name == "4043" {
        (
            ["2", "9", "10", "1"],
            ["4", "6", "12", "14"],
            ["3", "7", "11", "15"],
            "line",
        )
    } else {
        (
            ["13", "9", "10", "1"],
            ["3", "7", "11", "15"],
            ["4", "6", "12", "14"],
            "inverted",
        )
    };
    verify(body, &["5"], "input", "line");
    verify(body, &outputs, "tri_state", "line");
    for (pads, prefix) in [(sets, "S"), (resets, "R")] {
        verify(body, &pads, "input", shape);
        for (i, pad) in pads.iter().enumerate() {
            assert_eq!(pin(body, pad).name, format!("{prefix}{}", i + 1));
        }
    }
}

fn complementary(body: &Drawing, pairs: &[(&str, &str)]) {
    let shape = if body.style_name == "IEC 60617" {
        "inverted"
    } else {
        "line"
    };
    for &(q, inv) in pairs {
        verify(body, &[q], "output", "line");
        verify(body, &[inv], "output", shape);
        assert_eq!(pin(body, inv).name, format!("~{{{}}}", pin(body, q).name));
    }
}

fn check_register(body: &Drawing, name: &str) {
    match name {
        "4174" | "4175" | "74LS377" | "74LS378" | "74LS379" => {
            verify(body, &["1"], "input", "inverted");
            assert_eq!(
                pin(body, "1").name,
                if name.starts_with('4') { "CLR" } else { "G" }
            );
            let clk = if name == "74LS377" { "11" } else { "9" };
            verify(body, &[clk], "input", "clock");
            if matches!(name, "4175" | "74LS379") {
                complementary(body, &[("2", "3"), ("7", "6"), ("10", "11"), ("15", "14")]);
            }
        }
        "74173" => {
            verify(body, &["1", "2", "9", "10"], "input", "inverted");
            verify(body, &["15"], "input", "line");
            verify(body, &["7"], "input", "clock");
            verify(body, &["3", "4", "5", "6"], "tri_state", "line");
        }
        "74LS75" | "74LS77" | "74LS375" => {
            let (vcc, gnd, enables) = match name {
                "74LS75" => ("5", "12", ["13", "4"]),
                "74LS77" => ("4", "11", ["12", "3"]),
                _ => ("16", "8", ["4", "12"]),
            };
            assert_eq!(pin(body, vcc).name, "VCC");
            assert_eq!(pin(body, gnd).name, "GND");
            verify(body, &[vcc, gnd], "power_in", "line");
            verify(body, &enables, "input", "line");
            match name {
                "74LS75" => {
                    complementary(body, &[("16", "1"), ("15", "14"), ("10", "11"), ("9", "8")]);
                }
                "74LS375" => {
                    complementary(body, &[("3", "2"), ("5", "6"), ("11", "10"), ("13", "14")]);
                }
                _ => verify(body, &["14", "13", "9", "8"], "output", "line"),
            }
        }
        "74LS298" => {
            verify(body, &["11"], "input", "inverted_clock");
            verify(body, &["15", "14", "13", "12"], "output", "line");
        }
        "74LS395" => {
            verify(body, &["1", "9"], "input", "inverted");
            verify(body, &["10"], "input", "inverted_clock");
            // OE releases the four parallel outputs but leaves Q3 driving.
            verify(body, &["11"], "output", "line");
            verify(body, &["12", "13", "14", "15"], "tri_state", "line");
        }
        "74LS398" => {
            verify(body, &["11"], "input", "clock");
            complementary(body, &[("2", "3"), ("9", "8"), ("12", "13"), ("19", "18")]);
        }
        "74LS399" => {
            verify(body, &["9"], "input", "clock");
            verify(body, &["2", "7", "10", "15"], "output", "line");
        }
        _ => {}
    }
}
