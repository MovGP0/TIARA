//! CERN differential buses. Entries are in physical pad order, including thermal lands.
use super::{super::wiring::probe_unit, Drawing, Fixture, Geometry, Path, check_iec, files};

const TI: &str = "R:t ~{RE}:i DE:i D:i GND:w A:b B:b VCC:w";
const HALF: &str = "RO:t ~{RE}:i DE:i DI:i GND:w A:b B:b VCC:w";
const FULL: &str = "VCC:w RO:o DI:i GND:w Y:o Z:o B:i A:i";
const AUTO: &str = "R:t ~{RE}:i ~{SHDN}:i D:i GND:w A:b B:b VCC:w";
const CASES: &[(&str, &str)] = &[
    ("SN65HVD10", TI),
    ("SN65HVD11", TI),
    ("SN65HVD20", TI),
    ("SN65HVD3088E", TI),
    ("SN65LVDM176", TI),
    ("SN75LBC184", TI),
    ("SN65HVD78", TI),
    (
        "SN65HVD78DRB",
        "R:t ~{RE}:i DE:i D:i GND:w A:b B:b VCC:w EP:p",
    ),
    ("THVD1406", AUTO),
    ("THVD1426", AUTO),
    (
        "SN65HVD01",
        "VL:w R:t DE:i ~{RE}:i D:i GND:w SLR:i A:b B:b VCC:w EP:p",
    ),
    (
        "THVD2452D",
        "VIO:w R:t ~{RE}:i DE:i D:i GND:w NC:n SLR:i Y:t Z:t B:i A:i NC:n VCC:w",
    ),
    ("ADM1485", HALF),
    (
        "ADM2486",
        "VDD1:w GND1:w RxD:t ~{RE}:i RTS:i TxD:i PV:i GND1:w GND2:w DE:o NC:n A:b B:b NC:n GND2:w VDD2:w",
    ),
    (
        "ADM2491E",
        "VDD1:w GND1:w RxD:t ~{RE}:i DE:i TxD:i NC:n GND1:w GND2:w NC:n Y:t Z:t B:i A:i GND2:w VDD2:w",
    ),
    (
        "ADM3066EBCP",
        "VIO:w RO:t DE:i ~{RE}:i DI:i GND:w NIC:n A:b B:b VCC:w EPAD:w",
    ),
    (
        "ADM3066ETRM",
        "VIO:w RO:t DE:i ~{RE}:i DI:i GND:w NIC:n A:b B:b VCC:w",
    ),
    ("ADM3488ARZ", FULL),
    ("ADM3490ARZ", FULL),
    // The MAX1343xE data sheet permits grounding the unused NC pads.
    (
        "MAX13430EETB",
        "VL:w RO:t DE:i ~{RE}:i DI:i GND:w NC:p A:b B:b VCC:w EP:w",
    ),
    (
        "MAX13433E",
        "VL:w RO:t DE:i ~{RE}:i DI:i GND:w NC:p GND:w Y:t Z:t B:i A:i NC:p VCC:w EP:w",
    ),
    ("MAX3430", HALF),
    (
        "MAX3461",
        "SHDN:i RO:t ~{RE}:i DE:i DI:i GND:w GND:w TXP:i Y:t Z:t B:i A:i RXP:i VCC:w",
    ),
    ("MAX3488", FULL),
    ("MAX481CSA", HALF),
    ("MAX3485E", HALF),
    ("MAX490ESA", FULL),
    (
        "SP3076",
        "NC:n RO:t ~{RE}:i DE:i DI:i GND:w GND:w NC:n Y:t Z:t B:i A:i NC:n VCC:w",
    ),
    ("SP3078", HALF),
    ("ST485EC", HALF),
    ("ISL3280EFHZ", "VCC:w GND:w RO:o A:i B:i"),
];

pub(super) fn includes(model: &str) -> bool {
    CASES.iter().any(|&(name, _)| name == model)
}

fn check_map(model: &str, body: &Drawing, map: &str) -> Result<(), String> {
    assert_eq!(body.pins.len(), map.split_whitespace().count(), "{model}");
    for (number, entry) in (1_u8..).zip(map.split_whitespace()) {
        let (name, code) = entry.split_once(':').ok_or(entry)?;
        let role = match code {
            "i" => "input",
            "o" => "output",
            "t" => "tri_state",
            "b" => "bidirectional",
            "w" => "power_in",
            "p" => "passive",
            "n" => "no_connect",
            _ => return Err(entry.to_owned()),
        };
        let pad = number.to_string();
        let pin = body.pins.iter().find(|p| p.number == pad).ok_or(model)?;
        assert_eq!(pin.name, name, "{model} pad {number}");
        assert_eq!(pin.electrical, role, "{model} pad {number}");
        let shape = if body.style == 2 && name.starts_with("~{") {
            "input_low"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{model} pad {number}");
        if body.style == 2
            && let Some(sign) = match name {
                "A" | "Y" => Some("+"),
                "B" | "Z" => Some("−"),
                _ => None,
            }
        {
            assert!(
                body.artwork.graphics.iter().any(|g| matches!(
                    &g.geometry, Geometry::Text { label }
                    if label.value == sign && label.at[1] == pin.position_nm[1] && label.at[0] > 0
                )),
                "{model} polarity on {number}"
            );
        }
    }
    Ok(())
}

#[test]
fn cern_differential_bus_packages() -> Result<(), String> {
    let dir = Fixture::new()?;
    let saved = dir.0.join("differential.tsm");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Analog & Interface.kicad_sym");
    let items = files::load(&path, None)?;
    // CERN assigns the SOIC and DIP orders to the copy in Logic.
    let logic = files::load(&path.with_file_name("Logic.kicad_sym"), None)?;
    let duplicate = logic
        .iter()
        .find(|p| p.name == "SN75LBC184")
        .ok_or("SN75LBC184")?;
    for &(model, map) in CASES {
        let item = items.iter().find(|p| p.name == model).ok_or(model)?;
        let (pins, standard) = probe_unit(item, 1, 1, &[], &saved)?;
        let (other, iec) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(pins, other, "{model}");
        if model == "SN75LBC184" {
            for (style, drawing) in [(1, &standard), (2, &iec)] {
                let (contacts, copy) = probe_unit(duplicate, 1, style, &[], &saved)?;
                assert_eq!(pins, contacts);
                assert_eq!(drawing.pins, copy.pins);
                assert_eq!(drawing.artwork, copy.artwork);
            }
        }
        check_map(model, &standard, map)?;
        check_map(model, &iec, map)?;
        check_iec(&iec, model, 1);
        if model == "THVD2452D" {
            // The old drawing joined the driver and receiver with two vertical lines.
            for g in &standard.artwork.graphics {
                if let Geometry::Polyline { points } = &g.geometry {
                    assert!(
                        points
                            .windows(2)
                            .all(|p| p[0][0] != p[1][0] || p[0][1].abs_diff(p[1][1]) < 6_000_000),
                        "internal bus short"
                    );
                }
            }
        }
    }
    Ok(())
}
