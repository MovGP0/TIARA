//! Differential transceivers in the UART symbol library.
use super::{Case, Drawing, Geometry, check_library};

pub(super) fn is_bus_transceiver(model: &str) -> bool {
    CASES.iter().any(|case| case.model == model)
}

pub(super) fn check_direction(body: &Drawing, model: &str) {
    if !is_bus_transceiver(model) {
        return;
    }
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
    let half = model.starts_with("SN");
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
];
#[test]
fn kicad_uart_bus_packages() -> Result<(), String> {
    check_library("kicad", "Interface_UART", CASES, false)
}
