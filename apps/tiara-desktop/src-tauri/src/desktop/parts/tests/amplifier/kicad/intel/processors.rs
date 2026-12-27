use tiara_parts::Component;

pub(super) fn check(part: &Component, name: &str, style: u16) {
    let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), 40);
    assert_eq!(part.field("Footprint"), "Package_DIP:DIP-40_W15.24mm");
    let pin = |n: u8| {
        let number = n.to_string();
        pins.iter()
            .copied()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} lost pad {n}"))
    };
    let verify = |n, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert_eq!(
            p.hidden,
            role == "no_connect" || role == "passive",
            "{name} pad {n}"
        );
    };
    if matches!(name, "8080" | "8080A") {
        assert_eq!(pin(15).shape, "clock");
        assert_eq!(pin(22).shape, "clock");
        check_8080(verify);
        return;
    }
    let narrow = name.starts_with("8088");
    let coprocessor = name == "8087";
    verify(1, "GND", "power_in");
    verify(20, "GND", if narrow { "passive" } else { "power_in" });
    verify(40, "VCC", "power_in");
    verify(19, "CLK", "input");
    assert_eq!(pin(19).shape, "clock");
    verify(21, "RESET", "input");
    verify(22, "READY", "input");
    for i in 0..16 {
        let n = if i == 15 { 39 } else { 16 - i };
        if narrow && i >= 8 {
            verify(n, &format!("A{i}"), "tri_state");
        } else {
            verify(n, &format!("AD{i}"), "bidirectional");
        }
    }
    let direction = if coprocessor {
        "bidirectional"
    } else {
        "tri_state"
    };
    for i in 0..4 {
        verify(38 - i, &format!("A{}/S{}", 16 + i, 3 + i), direction);
    }
    if !narrow {
        verify(34, "~{BHE}/S7", direction);
    }
    if coprocessor {
        assert!(part.field("Description").contains("CERDIP-40"));
        for n in [17, 18, 29, 30] {
            verify(n, "NC", "no_connect");
        }
        verify(23, "BUSY", "output");
        verify(24, "QS1", "input");
        verify(25, "QS0", "input");
        for i in 0..3 {
            verify(26 + i, &format!("~{{S{i}}}"), "bidirectional");
        }
        verify(31, "~{RQ}/~{GT0}", "bidirectional");
        verify(32, "INT", "output");
        verify(33, "~{RQ}/~{GT1}", "bidirectional");
    } else {
        check_bus_mode(name, narrow, verify);
    }
}

// Figure 2 of Intel 231455 and 231456 shows the maximum-mode grant order.
fn check_bus_mode(name: &str, narrow: bool, check: impl Fn(u8, &str, &str)) {
    check(17, "NMI", "input");
    check(18, "INTR", "input");
    check(23, "~{TEST}", "input");
    check(32, "~{RD}", "tri_state");
    check(33, "MN/~{MX}", "input");
    if name.ends_with("_Max_Mode") {
        check(24, "QS1", "output");
        check(25, "QS0", "output");
        for i in 0..3 {
            check(26 + i, &format!("~{{S{i}}}"), "tri_state");
        }
        check(29, "~{LOCK}", "tri_state");
        check(30, "~{RQ}/~{GT1}", "bidirectional");
        check(31, "~{RQ}/~{GT0}", "bidirectional");
        if narrow {
            check(34, "HIGH", "output");
        }
    } else {
        check(24, "~{INTA}", "output");
        check(25, "ALE", "output");
        check(26, "~{DEN}", "tri_state");
        check(27, "DT/~{R}", "tri_state");
        check(28, if narrow { "IO/~{M}" } else { "M/~{IO}" }, "tri_state");
        check(29, "~{WR}", "tri_state");
        check(30, "HLDA", "output");
        check(31, "HOLD", "input");
        if narrow {
            check(34, "~{SS0}", "output");
        }
    }
}

fn check_8080(check: impl Fn(u8, &str, &str)) {
    for (n, label) in [(2, "GND"), (11, "-5V"), (20, "+5V"), (28, "+12V")] {
        check(n, label, "power_in");
    }
    for (n, label) in [
        (12, "RESET"),
        (13, "HOLD"),
        (14, "INT"),
        (15, "ϕ2"),
        (22, "ϕ1"),
        (23, "READY"),
    ] {
        check(n, label, "input");
    }
    for (n, label) in [
        (16, "INTE"),
        (17, "DBIN"),
        (18, "~{WR}"),
        (19, "SYNC"),
        (21, "HLDA"),
        (24, "WAIT"),
    ] {
        check(n, label, "output");
    }
    for (i, n) in [
        25, 26, 27, 29, 30, 31, 32, 33, 34, 35, 1, 40, 37, 38, 39, 36,
    ]
    .into_iter()
    .enumerate()
    {
        check(n, &format!("A{i}"), "tri_state");
    }
    for (i, n) in [10, 9, 8, 7, 3, 4, 5, 6].into_iter().enumerate() {
        check(n, &format!("D{i}"), "bidirectional");
    }
}

#[test]
fn kicad_intel_status_and_address_phases_survive_wired_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "8080",
                &[
                    ("10", "INTA", "tri_state"),
                    ("9", "~{WO}", "tri_state"),
                    ("8", "STACK", "tri_state"),
                    ("7", "HLTA", "tri_state"),
                ],
            ),
            (
                "8080A",
                &[
                    ("3", "OUT", "tri_state"),
                    ("4", "M1", "tri_state"),
                    ("5", "INP", "tri_state"),
                    ("6", "MEMR", "tri_state"),
                ],
            ),
            (
                "8086_Min_Mode",
                &[
                    ("33", "MIN_HI", "input"),
                    ("34", "~{BHE}", "tri_state"),
                    ("35", "A19", "tri_state"),
                ],
            ),
            (
                "8086_Max_Mode",
                &[
                    ("33", "MAX_LO", "input"),
                    ("34", "S7", "tri_state"),
                    ("38", "S3", "tri_state"),
                ],
            ),
            (
                "8087",
                &[
                    ("8", "A8", "bidirectional"),
                    ("39", "A15", "bidirectional"),
                    ("34", "~{BHE}", "bidirectional"),
                    ("38", "A16", "bidirectional"),
                ],
            ),
            (
                "8088",
                &[("33", "MIN_HI", "input"), ("34", "~{SSO}", "output")],
            ),
            (
                "8088_Min_Mode",
                &[("37", "A17", "tri_state"), ("36", "A18", "tri_state")],
            ),
            (
                "8088_Max_Mode",
                &[
                    ("33", "MAX_LO", "input"),
                    ("37", "S4", "tri_state"),
                    ("36", "S5", "tri_state"),
                ],
            ),
        ],
    )
}
