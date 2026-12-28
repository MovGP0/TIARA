//! Differential transceivers in the UART symbol library.
use super::{Case, Drawing, Geometry, check_library};

pub(super) fn is_bus_transceiver(model: &str) -> bool {
    CASES.iter().any(|case| case.model == model)
}

pub(super) fn check_package(model: &str, symbol: &tiara_parts::Component) {
    let expected = match model {
        "THVD1450D" | "THVD1450DR" | "ADM1485xRZ" => "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm",
        "THVD1450DRB" => "Package_SON:VSON-8-1EP_3x3mm_P0.65mm_EP1.6x2.4mm",
        _ => return,
    };
    assert_eq!(symbol.field("Footprint"), expected, "{model}");
}
pub(super) fn check_direction(body: &Drawing, model: &str) {
    let Some(case) = CASES.iter().find(|case| case.model == model) else {
        return;
    };
    let mut arrows = Vec::new();
    let mut enables = Vec::new();
    for g in &body.artwork.graphics {
        match &g.geometry {
            Geometry::Polyline { points } => {
                if let [a, b, c, d] = points.as_slice()
                    && a == d
                    && a[0] == c[0]
                    && a[1] > c[1]
                {
                    arrows.push((b[0] > a[0], b[1]));
                }
            }
            Geometry::Text { label } if label.value == "EN" => enables.push(label.at[1]),
            _ => {}
        }
    }
    let half = !case.tri_state.is_empty();
    let mut controls = Vec::new();
    let mut expected = Vec::new();
    for pin in &body.pins {
        match pin.name.as_str() {
            "D" | "DI" => expected.push((true, pin.position_nm[1])),
            "R" | "RO" => expected.push((false, pin.position_nm[1])),
            "DE" | "~{RE}" => controls.push(pin.position_nm[1]),
            _ => {}
        }
    }
    assert_eq!(expected.len(), 2);
    assert_eq!(controls.len(), if half { 2 } else { 0 });
    expected.sort_unstable();
    arrows.sort_unstable();
    controls.sort_unstable();
    enables.sort_unstable();
    assert_eq!(arrows, expected, "{model} data direction");
    assert_eq!(enables, controls, "{model} enables");
}
const SN65HVD11HD_PINS: &str = "1:R:o 2:~{RE}:i 3:DE:i 4:D:i 5:GND:w 6:A:b 7:B:b 8:VCC:w";
const THVD1451D_PINS: &str = "1:VCC:w 2:R:o 3:D:i 4:GND:w 5:Y:o 6:Z:o 7:B:i 8:A:i";
const ADM3488EXR_PINS: &str = "1:VCC:w 2:RO:o 3:DI:i 4:GND:w 5:Y:o 6:Z:o 7:B:i 8:A:i";
const HALF_DUPLEX_PINS: &str = "1:RO:o 2:~{RE}:i 3:DE:i 4:DI:i 5:GND:w 6:A:b 7:B:b 8:VCC:w";
const THVD1450DRB_PINS: &str = "1:RO:o 2:~{RE}:i 3:DE:i 4:DI:i 5:GND:w 6:A:b 7:B:b 8:VCC:w 9:EP:p";

/// A half-duplex transceiver in the common eight-pin arrangement.
const fn half_duplex(model: &'static str) -> Case {
    Case {
        model,
        pins: &[HALF_DUPLEX_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    }
}

const CASES: &[Case] = &[
    Case {
        model: "SN65HVD11HD",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65HVD1780",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65HVD1781",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65HVD1782",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65LBC176D",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65LBC176P",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65LBC176QD",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65LBC176QDR",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN75LBC176D",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN75LBC176P",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SNJ55LBC176JG",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN75176AD",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN75176AP",
        pins: &[SN65HVD11HD_PINS],
        inverted: "2 7",
        tri_state: "1",
        nc: "",
        units: &[],
    },
    Case {
        model: "THVD1451D",
        pins: &[THVD1451D_PINS],
        inverted: "6 7",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "ADM3488ExR",
        pins: &[ADM3488EXR_PINS],
        inverted: "6 7",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "ADM3490ExR",
        pins: &[ADM3488EXR_PINS],
        inverted: "6 7",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "MAX3488xPA",
        pins: &[ADM3488EXR_PINS],
        inverted: "6 7",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "MAX3488xSA",
        pins: &[ADM3488EXR_PINS],
        inverted: "6 7",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "MAX3490xPA",
        pins: &[ADM3488EXR_PINS],
        inverted: "6 7",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "MAX3490xSA",
        pins: &[ADM3488EXR_PINS],
        inverted: "6 7",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "MAX488E",
        pins: &[ADM3488EXR_PINS],
        inverted: "6 7",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "MAX490E",
        pins: &[ADM3488EXR_PINS],
        inverted: "6 7",
        tri_state: "",
        nc: "",
        units: &[],
    },
    half_duplex("ADM1485xRZ"),
    half_duplex("ADM3485xR"),
    half_duplex("ISL3172E"),
    half_duplex("ISL3175E"),
    half_duplex("ISL3178E"),
    half_duplex("LT1785AxN8"),
    half_duplex("LT1785AxS8"),
    half_duplex("LT1785xN8"),
    half_duplex("LT1785xS8"),
    half_duplex("LTC2850xMS8"),
    half_duplex("LTC2850xS8"),
    half_duplex("LTC2856xMS8-1"),
    half_duplex("LTC2856xMS8-2"),
    half_duplex("MAX1487E"),
    half_duplex("MAX3072E"),
    half_duplex("MAX3075E"),
    half_duplex("MAX3078E"),
    half_duplex("MAX3483"),
    half_duplex("MAX3485"),
    half_duplex("MAX3486"),
    half_duplex("MAX481E"),
    half_duplex("MAX483E"),
    half_duplex("MAX485E"),
    half_duplex("MAX487E"),
    half_duplex("SP3481CN"),
    half_duplex("SP3481CP"),
    half_duplex("SP3481EN"),
    half_duplex("SP3481EP"),
    half_duplex("SP3485CN"),
    half_duplex("SP3485CP"),
    half_duplex("SP3485EN"),
    half_duplex("SP3485EP"),
    half_duplex("SSP3085"),
    half_duplex("ST485E"),
    half_duplex("THVD1400D"),
    half_duplex("THVD1420D"),
    half_duplex("THVD1450D"),
    half_duplex("THVD1450DR"),
    half_duplex("THVD1500"),
    Case {
        pins: &[THVD1450DRB_PINS],
        ..half_duplex("THVD1450DRB")
    },
];
#[test]
fn kicad_uart_bus_packages() -> Result<(), String> {
    check_library("kicad", "Interface_UART", CASES, false)
}
