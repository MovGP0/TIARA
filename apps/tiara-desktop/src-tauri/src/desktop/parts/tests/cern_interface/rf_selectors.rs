//! Datasheet contact order for Mini-Circuits packages and CMOS selectors.
use super::super::Asset;
use super::{Fixture, check_contacts, find, library, probe_groups};

// Numbered from pad 1. Directional RF labels describe the specified test
// arrangement, while passive ports do not introduce a driver during ERC.
const FILTER: &str = "RF_IN:p RF_OUT:p GND:w";
const TRIPLER_OR_QUINTUPLER: &str = "IN:i GND:w GND:w OUT:o GND:w GND:w";
const TWO_WAY: &str = "GND:w GND:w GND:w PORT_2:p PORT_1:p GND:w GND:w SUM:p";
const SINGLE: &str =
    "A0:i EN:i VSS:w S1:p S2:p S3:p S4:p D:p S8:p S7:p S6:p S5:p VDD:w GND:w A2:i A1:i";
const DUAL: &str =
    "A0:i EN:i VSS:w S1A:p S2A:p S3A:p S4A:p DA:p DB:p S4B:p S3B:p S2B:p S1B:p VDD:w GND:w A1:i";
const PARTS: &[(&str, &str)] = &[
    ("BFHK-1272", FILTER),
    ("BFHKI-6751", "RF1:p RF2:p GND:w"),
    (
        "CBP-1953AF",
        "IN:p GND:w GND:w GND:w GND:w GND:w GND:w GND:w GND:w GND:w OUT:p GND:w \
        GND:w GND:w GND:w GND:w GND:w GND:w GND:w GND:w GND:w GND:w GND:w GND:w",
    ),
    ("RDC-20-252-5WX", "IN:p GND:w COUPLED:p TERM:p NIC:p OUT:p"),
    ("RMK-3-662", TRIPLER_OR_QUINTUPLER),
    ("RMK-5-751", TRIPLER_OR_QUINTUPLER),
    ("RMK-5-2251", TRIPLER_OR_QUINTUPLER),
    (
        "SXBP-35N",
        "RF_IN:p GND:w GND:w GND:w GND:w GND:w GND:w RF_OUT:p",
    ),
    (
        "SYPS-3-142W",
        "PORT_1:p GND:w GND:w PORT_2:p PORT_3:p GND:w GND:w SUM:p",
    ),
    ("SYPS-2-22HP+", TWO_WAY),
    ("SYPJ-2-5W-52+", TWO_WAY),
    (
        "ADG1204YRU",
        "A0:i EN:i VSS:w S1:p S2:p D:p NC:n NC:n NC:n S4:p S3:p VDD:w GND:w A1:i",
    ),
    ("ADG1208", SINGLE),
    ("ADG1209", DUAL),
    ("ADG1408YRUZ", SINGLE),
    ("ADG1409YRUZ", DUAL),
    (
        "ADG1406BRU",
        "VDD:w NC:n NC:n S16:p S15:p S14:p S13:p S12:p S11:p S10:p S9:p GND:w NC:n A3:i \
        A2:i A1:i A0:i EN:i S1:p S2:p S3:p S4:p S5:p S6:p S7:p S8:p VSS:w D:p",
    ),
    (
        "ADG1407_LFCSP",
        "S8B:p S7B:p S6B:p S5B:p S4B:p S3B:p S2B:p S1B:p GND:w A2:i NC:n NC:n NC:n A1:i A0:i EN:i \
        S1A:p S2A:p S3A:p S4A:p S5A:p S6A:p S7A:p S8A:p VSS:w NC:n DA:p NC:n VDD:w NC:n DB:p NC:n EPAD:w",
    ),
    (
        "MAX4617",
        "X4:p X6:p X:p X7:p X5:p ~{ENABLE}:il NC:n GND:w C:i B:i A:i X3:p X0:p X1:p X2:p VCC:w",
    ),
    (
        "MAX4638",
        "A0:i EN:i V-:w NO1:p NO2:p NO3:p NO4:p COM:p NO8:p NO7:p NO6:p NO5:p V+:w GND:w A2:i A1:i",
    ),
    (
        "MAX4639",
        "A0:i EN:i V-:w NO1A:p NO2A:p NO3A:p NO4A:p COMA:p COMB:p NO4B:p NO3B:p NO2B:p NO1B:p V+:w GND:w A1:i",
    ),
    (
        "MUX507",
        "VDD:w DB:p NC:n S8B:p S7B:p S6B:p S5B:p S4B:p S3B:p S2B:p S1B:p GND:w NC:n NC:n \
        A2:i A1:i A0:i EN:i S1A:p S2A:p S3A:p S4A:p S5A:p S6A:p S7A:p S8A:p VSS:w DA:p",
    ),
    (
        "TMUX7234PW",
        "SEL1:i S1A:p D1:p S1B:p VSS:w GND:w S2B:p D2:p S2A:p SEL2:i \
        SEL3:i S3A:p D3:p S3B:p ~{EN}:il VDD:w S4B:p D4:p S4A:p SEL4:i",
    ),
];

fn grounds(model: &str) -> &'static [&'static [&'static str]] {
    match model {
        "CBP-1953AF" => &[&[
            "10", "12", "13", "14", "15", "16", "17", "18", "19", "2", "20", "21", "22", "23",
            "24", "3", "4", "5", "6", "7", "8", "9",
        ]],
        "SXBP-35N" => &[&["2", "3", "4", "5", "6", "7"]],
        "RMK-3-662" | "RMK-5-751" | "RMK-5-2251" => &[&["2", "3", "5", "6"]],
        // AH202-1 pad 1 needs an external ground connection.
        "SYPS-3-142W" | "SYPS-2-22HP+" | "SYPJ-2-5W-52+" => &[&["2", "3", "6", "7"]],
        _ => &[],
    }
}

#[test]
fn rf_and_switch_contacts_keep_only_documented_connections() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("selector.tsm");
    let items = library("Analog & Interface")?;
    for &(model, map) in PARTS {
        let item = find(&items, model)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(model.into());
        };
        // CERN uses KiCad 9 unnamed _1_1 and _1_2 views.
        assert_eq!(symbol.body_styles, ["Standard", "Alternate"], "{model}");
        let ltb = matches!(model, "MAX4617" | "MAX4638" | "MAX4639");
        assert_eq!(
            symbol.field("Description").contains("Last Time Buy"),
            ltb,
            "{model}"
        );
        assert_eq!(
            symbol
                .field("ki_keywords")
                .split_whitespace()
                .any(|w| w == "LTB"),
            ltb,
            "{model}"
        );
        let mut baseline = None;
        for style in [1, 2] {
            let (contacts, body) = probe_groups(item, 1, style, &[], &saved, grounds(model))?;
            check_contacts(model, &body, map)?;
            assert_eq!(
                baseline.get_or_insert_with(|| contacts.clone()),
                &contacts,
                "{model}"
            );
        }
    }
    Ok(())
}
