use super::{Drawing, Geometry};

pub(super) fn check(body: &Drawing, name: &str, unit: u16) {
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
        "4020" | "4040" => {
            assert_eq!(pin("10").shape, "inverted_clock");
            assert_eq!(pin("9").name, "Q1");
            assert_eq!(pin("7").name, if name == "4020" { "Q4" } else { "Q2" });
            assert_eq!(pin("3").name, if name == "4020" { "Q14" } else { "Q5" });
        }
        "4029" | "4510" => {
            assert_eq!(pin("15").shape, "clock");
            assert_eq!(pin("5").shape, "inverted");
            assert_eq!(pin("7").shape, "inverted");
            assert_eq!(pin("1").shape, "line");
            assert!(!iec || label("C1"));
        }
        "4518" | "4520" if unit <= 2 => {
            let (clock, enable) = if unit == 1 { ("1", "2") } else { ("9", "10") };
            assert_eq!(pin(clock).shape, "clock");
            assert_eq!(pin(enable).shape, "inverted_clock");
            assert!(!iec || label(if name == "4518" { "CTR DIV10" } else { "CTR4" }));
        }
        "4060" | "74HC4060" => {
            for n in ["9", "10"] {
                assert_eq!(pin(n).electrical, "output");
                assert_eq!(pin(n).shape == "inverted", n == "10");
            }
            assert_eq!(pin("11").electrical, "input");
            assert_eq!(pin("11").shape, "inverted_clock");
        }
        "74HC4024" => assert_eq!(pin("1").shape, "inverted_clock"),
        "7490" | "7492" | "7493" | "74293" | "74LS90" | "74LS92" | "74LS93" | "74LS290"
        | "74LS293" | "74LS390" | "74LS393"
            if unit <= 2 =>
        {
            check_ripple(body, name, unit);
        }
        "74LVC1G99" | "74AUP1G99" => {
            assert_eq!(pin("7").electrical, "tri_state");
            assert_eq!(pin("6").name, "D");
            assert_eq!(pin("6").electrical, "input");
            assert_eq!(pin("1").shape == "inverted", iec);
            if iec {
                assert!(label_at(body, "EN", "1") && label("MUX") && label("=1"));
                check_selector(body, ["2", "3", "5", "7"], *b"LHLHLLHH");
            }
        }
        "74LVC1G57" | "74AUP1G57" if iec => {
            check_selector(body, ["3", "1", "6", "4"], *b"HLHLLLHH");
        }
        "74LVC1G58" | "74AUP1G58" if iec => {
            check_selector(body, ["3", "1", "6", "4"], *b"LHLHHHLL");
        }
        "74LVC1G97" | "74AUP1G97" if iec => {
            check_selector(body, ["3", "1", "6", "4"], *b"LLHHLHLH");
        }
        "74LVC1G98" | "74AUP1G98" if iec => {
            check_selector(body, ["3", "1", "6", "4"], *b"HHLLHLHL");
        }
        _ => {}
    }
}

fn label_at(body: &Drawing, text: &str, pad: &str) -> bool {
    let Some(pin) = body.terminal(pad) else {
        return false;
    };
    body.artwork.graphics.iter().any(|g| match &g.geometry {
        Geometry::Text { label } => label.value == text && label.at[1] == pin.position_nm[1],
        _ => false,
    })
}

// Read the two selector rows from the saved artwork. Rows in the manufacturer's
// table count up in C,B,A order. For the 1G99 this checks the path with D low.
fn check_selector(body: &Drawing, [a, b, c, y]: [&str; 4], expected: [u8; 8]) {
    let inverted = |pad: &str| body.terminal(pad).is_some_and(|p| p.shape == "inverted");
    assert!(label_at(body, "G0/1", c));
    for (row, &level) in expected.iter().enumerate() {
        let selection = if row & 4 == 0 { "0" } else { "1" };
        let use_a = label_at(body, selection, a);
        assert_ne!(use_a, label_at(body, selection, b));
        let (pad, mask) = if use_a { (a, 1) } else { (b, 2) };
        let high = (row & mask != 0) ^ inverted(pad) ^ inverted(y);
        assert_eq!(high, level == b'H', "input {row:03b}");
    }
}

fn check_ripple(body: &Drawing, name: &str, unit: u16) {
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{name} unit {unit} pin {n}"))
    };
    let (a, b, qa) = match (name, unit) {
        ("74293" | "74LS290" | "74LS293", _) => ("10", "11", "9"),
        ("74LS390", 1) => ("1", "4", "3"),
        ("74LS390", _) => ("15", "12", "13"),
        ("74LS393", 1) => ("1", "", "3"),
        ("74LS393", _) => ("13", "", "11"),
        _ => ("14", "1", "12"),
    };
    if matches!(name, "74293" | "74LS290" | "74LS293") {
        for (pad, signal, role) in [
            ("7", "GND", "power_in"),
            ("8", "QD", "output"),
            ("14", "VCC", "power_in"),
        ] {
            assert_eq!(pin(pad).name, signal);
            assert_eq!(pin(pad).electrical, role);
            assert_eq!(body.pins.iter().filter(|p| p.number == pad).count(), 1);
        }
        assert!(body.terminal("16").is_none());
    }
    assert_eq!(pin(a).name, "CKA");
    assert_eq!(pin(a).shape, "inverted_clock");
    assert_eq!(pin(qa).name, "QA");
    if name == "74LS393" {
        assert_eq!(body.pins.len(), 6);
        return;
    }
    assert_eq!(pin(b).name, "CKB");
    assert_eq!(pin(b).shape, "inverted_clock");
    if body.style_name == "IEC 60617" {
        let divisor = match name {
            "7492" | "74LS92" => "DIV6",
            "7493" | "74293" | "74LS93" | "74LS293" => "DIV8",
            _ => "DIV5",
        };
        assert!(label_at(body, "DIV2", a) && label_at(body, divisor, b));
    }
}

// TI labels the first binary stage Q1, while its IEC weight index is zero.
// The 4020 omits stages 2 and 3. The 4040 exposes twelve consecutive stages.
pub(super) fn check_cmos(body: &Drawing, name: &str) {
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("{name} pin {pad}"))
    };
    let iec = body.style_name == "IEC 60617";
    let stages: &[&str] = match name {
        "4017" | "4022" => {
            assert_eq!(pin("14").electrical, "input");
            assert_eq!(pin("14").shape, "clock");
            assert_eq!(pin("13").name, "INH");
            assert!(!iec || label_at(body, "EN", "13"));
            assert_eq!(pin("12").electrical, "output");
            let decoded: &[&str] = if name == "4017" {
                &["3", "2", "4", "7", "10", "1", "5", "6", "9", "11"]
            } else {
                &["2", "1", "3", "7", "11", "4", "5", "10"]
            };
            for (count, &pad) in decoded.iter().enumerate() {
                assert_eq!(pin(pad).name, format!("Q{count}"));
                assert!(!iec || label_at(body, &count.to_string(), pad));
            }
            return;
        }
        "4018" => {
            assert_eq!(pin("14").shape, "clock");
            for (index, pad) in ["5", "4", "6", "11", "13"].iter().enumerate() {
                assert_eq!(pin(pad).name, format!("Q{}", index + 1));
                assert_eq!(pin(pad).shape, "inverted");
                assert!(!iec || label_at(body, &index.to_string(), pad));
            }
            return;
        }
        "4020" => &[
            "9", "", "", "7", "5", "4", "6", "13", "12", "14", "15", "1", "2", "3",
        ],
        "4024" => &["12", "11", "9", "6", "5", "4", "3"],
        "4040" => &[
            "9", "7", "6", "5", "3", "2", "4", "13", "12", "14", "15", "1",
        ],
        "4060" => &[
            "", "", "", "7", "5", "4", "6", "14", "13", "15", "", "1", "2", "3",
        ],
        _ => return,
    };
    let clock = match name {
        "4024" => "1",
        "4060" => "11",
        _ => "10",
    };
    assert_eq!(pin(clock).shape, "inverted_clock");
    for (index, &pad) in stages.iter().enumerate() {
        if !pad.is_empty() {
            assert_eq!(pin(pad).electrical, "output");
            assert_eq!(pin(pad).name, format!("Q{}", index + 1));
            assert!(!iec || label_at(body, &index.to_string(), pad));
        }
    }
}

pub(super) fn check_presettable(body: &Drawing, name: &str) {
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("{name} pin {pad}"))
    };
    let iec = body.style_name == "IEC 60617";
    let qualifier = |mark: &str| {
        assert!(
            !iec || body.artwork.graphics.iter().any(|g| {
                matches!(&g.geometry, Geometry::Text { label } if label.value == mark)
            }),
            "{name} missing {mark}"
        );
    };
    match name {
        "74LS160" | "74LS161" | "74LS162" | "74LS163" | "40160" | "40161" | "40162" | "40163"
        | "4160" | "4161" | "4162" | "4163" => {
            assert_eq!(pin("2").shape, "clock");
            assert_eq!(pin("1").shape, "inverted");
            assert_eq!(pin("9").shape, "inverted");
            assert_eq!(pin("15").shape, "line");
            let clear = if matches!(
                name,
                "74LS162" | "74LS163" | "40162" | "40163" | "4162" | "4163"
            ) {
                "SR"
            } else {
                "R"
            };
            assert!(!iec || label_at(body, clear, "1"));
        }
        "74LS168" | "74LS169" | "74LS668" | "74LS669" => {
            let (parallel, trickle) = if matches!(name, "74LS168" | "74LS169") {
                ("CEP", "CET")
            } else {
                ("ENP", "ENT")
            };
            assert_eq!(pin("7").name, parallel);
            assert_eq!(pin("10").name, trickle);
            assert_eq!(pin("2").shape, "clock");
            for pad in ["7", "9", "10", "15"] {
                assert_eq!(pin(pad).shape, "inverted");
            }
        }
        "74LS190" | "74LS191" => {
            assert_eq!(pin("5").name, "D/~{U}");
            assert_eq!(pin("12").shape, "line");
            assert_eq!(pin("13").shape, "inverted");
            assert_eq!(pin("14").shape, "clock");
        }
        "40192" | "40193" | "74LS192" | "74LS193" | "74HC192" | "74HC193" | "74HCT193" => {
            for (pad, direction) in [("4", "−"), ("5", "+")] {
                assert_eq!(pin(pad).shape, "clock");
                assert!(!iec || label_at(body, direction, pad));
            }
            for pad in ["11", "12", "13"] {
                assert_eq!(pin(pad).shape, "inverted");
            }
            assert_eq!(pin("14").shape, "line");
        }
        "74176" | "74196" | "74LS196" | "74LS197" => {
            assert_eq!(pin("1").shape, "inverted");
            assert_eq!(pin("13").shape, "inverted");
            assert_eq!(pin("5").name, "Q0");
            for pad in ["6", "8"] {
                assert_eq!(pin(pad).shape, "inverted_clock");
            }
            let divisor = if name == "74LS197" { "DIV8" } else { "DIV5" };
            assert!(!iec || label_at(body, "DIV2", "8") && label_at(body, divisor, "6"));
            return;
        }
        "74469" | "74LV8154" => {
            check_wide_counter(body, name);
            return;
        }
        "74HC590" | "74HC590A" | "74LS590" | "74LS591" => {
            check_registered_outputs(body, name);
            qualifier("CTR8");
            qualifier("REG");
            return;
        }
        _ => return,
    }
    let decimal = matches!(
        name,
        "74LS160"
            | "74LS162"
            | "74LS168"
            | "74LS668"
            | "74LS190"
            | "74LS192"
            | "74HC192"
            | "40192"
            | "40160"
            | "40162"
            | "4160"
            | "4162"
    );
    qualifier(if decimal { "CTR DIV10" } else { "CTR4" });
}

fn check_registered_outputs(body: &Drawing, name: &str) {
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("{name} pin {pad}"))
    };
    for pad in ["11", "13"] {
        assert_eq!(pin(pad).shape, "clock");
    }
    for pad in ["9", "10", "12", "14"] {
        assert_eq!(pin(pad).shape, "inverted");
    }
    let output = if name == "74LS591" {
        "open_collector"
    } else {
        "tri_state"
    };
    for pad in ["15", "1", "2", "3", "4", "5", "6", "7"] {
        assert_eq!(pin(pad).electrical, output);
    }
    assert_eq!(pin("9").electrical, "output");
}

fn check_wide_counter(body: &Drawing, name: &str) {
    let pin = |pad: &str| {
        body.terminal(pad)
            .unwrap_or_else(|| panic!("{name} pin {pad}"))
    };
    let dual = name == "74LV8154";
    let clocks: &[&str] = if dual { &["1", "2", "7"] } else { &["1"] };
    let low: &[&str] = if dual {
        &["3", "4", "5", "6", "8", "9", "11"]
    } else {
        &["2", "13", "14", "23"]
    };
    for pad in clocks {
        assert_eq!(pin(pad).shape, "clock");
    }
    for pad in low {
        assert_eq!(pin(pad).shape, "inverted");
    }
    if dual {
        assert_eq!(pin("1").name, "CLKA");
        assert_eq!(pin("8").electrical, "output");
    } else {
        assert_eq!(pin("11").name, "D/~{U}");
        assert_eq!(pin("14").electrical, "output");
    }
    let (first, prefix) = if dual { (19, "Y") } else { (22, "Q") };
    for bit in 0..8 {
        let pad = (first - bit).to_string();
        assert_eq!(pin(&pad).name, format!("{prefix}{bit}"));
        assert_eq!(pin(&pad).electrical, "tri_state");
        assert!(body.style_name != "IEC 60617" || label_at(body, &bit.to_string(), &pad));
    }
}
