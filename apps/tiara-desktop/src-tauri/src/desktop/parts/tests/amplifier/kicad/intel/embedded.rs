use super::super::{Asset, Path, files};
use tiara_parts::Component;

const PLCC: &str = "Intel_PLCC-68_24.2x24.2mm_P1.27mm";
const PGA: &str = "Intel_PGA-68_Layout11x11_P2.54mm";

pub(in super::super) fn is_embedded(name: &str) -> bool {
    matches!(
        name,
        "80186"
            | "80188"
            | "80C186XL"
            | "80C188"
            | "80C188XL"
            | "IA186XLPLC68IR2"
            | "IA188XLPLC68IR2"
            | "M80C186"
            | "M80C186XL"
    )
}

pub(super) fn check(part: &Component, name: &str, style: u16) {
    let narrow = name.contains("188");
    let nmos = matches!(name, "80186" | "80188");
    let innovasic = name.starts_with("IA");
    let package = if name.starts_with('M') { PGA } else { PLCC };
    assert_eq!(part.field("Footprint"), format!("TIARA:{package}"));
    let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), 68);
    let verify = |n: u8, label: &str, role: &str| {
        let number = n.to_string();
        let p = pins
            .iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} lost pad {n}"));
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
        assert_eq!(p.hidden, n == 60);
    };
    for (i, n) in (0..).zip([17, 15, 13, 11, 8, 6, 4, 2, 16, 14, 12, 10, 7, 5, 3, 1]) {
        if i >= 8 && narrow {
            verify(n, &format!("A{i}"), "tri_state");
        } else {
            verify(n, &format!("AD{i}"), "bidirectional");
        }
    }
    for i in 0..4 {
        verify(68 - i, &format!("A{}/S{}", 16 + i, 3 + i), "tri_state");
    }
    for n in [9, 43] {
        verify(n, "VCC", "power_in");
    }
    verify(26, "VSS", "power_in");
    verify(60, "VSS", "passive");
    let select = if nmos { "output" } else { "bidirectional" };
    verify(33, "~{LCS}", select);
    verify(34, "~{UCS}", select);
    let math = !nmos && !narrow;
    if math {
        verify(35, "~{MCS3}/~{NPS}", "output");
        verify(37, "~{MCS1}/~{ERROR}", "bidirectional");
        verify(38, "~{MCS0}/PEREQ", "bidirectional");
    } else {
        for i in 0..4 {
            verify(38 - i, &format!("~{{MCS{i}}}"), "output");
        }
    }
    verify(
        41,
        if innovasic {
            "INT3/~{INTA1}"
        } else {
            "INT3/~{INTA1}/IRQ"
        },
        "bidirectional",
    );
    verify(44, "INT1/~{SELECT}", "input");
    let test_io = nmos || matches!(name, "M80C186XL" | "80C188");
    verify(
        47,
        if math { "~{TEST}/BUSY" } else { "~{TEST}" },
        if test_io { "bidirectional" } else { "input" },
    );
    verify(
        48,
        "~{LOCK}",
        if name == "80C188" {
            "output"
        } else {
            "tri_state"
        },
    );
    verify(
        58,
        "X2",
        if innovasic || name == "M80C186" {
            "input"
        } else {
            "output"
        },
    );
    verify(59, "X1", "input");
    verify(61, "ALE/QS0", "output");
    verify(62, "~{RD}/~{QSMD}", "bidirectional");
    verify(63, "~{WR}/QS1", "tri_state");
    let status = match (nmos, narrow) {
        (true, false) => "~{BHE}/S7",
        (true, true) => "S7",
        (false, false) => "~{BHE}",
        (false, true) => "~{RFSH}",
    };
    verify(64, status, "tri_state");
}

#[test]
fn kicad_intel_embedded_bus_modes_survive_reload() -> Result<(), String> {
    super::super::check_functions(
        super::LIB,
        &[
            (
                "80186",
                &[("64", "S7", "tri_state"), ("62", "~{QSMD}", "input")],
            ),
            (
                "80188",
                &[("63", "QS1", "tri_state"), ("61", "QS0", "output")],
            ),
            (
                "80C186XL",
                &[("37", "~{ERROR}", "input"), ("38", "PEREQ", "input")],
            ),
            (
                "80C188",
                &[("41", "IRQ", "output"), ("44", "~{SELECT}", "input")],
            ),
            (
                "80C188XL",
                &[("65", "A19", "tri_state"), ("68", "S3", "tri_state")],
            ),
            (
                "IA186XLPLC68IR2",
                &[("35", "~{NPS}", "output"), ("47", "BUSY", "input")],
            ),
            (
                "IA188XLPLC68IR2",
                &[("31", "A1", "output"), ("32", "A2", "output")],
            ),
            (
                "M80C186",
                &[
                    ("33", "ONCE_LCS", "input"),
                    ("34", "ONCE_UCS", "input"),
                    ("58", "~{CLKIN}", "input"),
                ],
            ),
            (
                "M80C186XL",
                &[("41", "INT3", "input"), ("42", "~{INTA0}", "output")],
            ),
        ],
    )
}

// Top view. Innovasic figures 1–2 and Intel 271276-002, pins facing down.
#[test]
fn kicad_intel_embedded_carrier_and_grid_pad_coordinates() -> Result<(), String> {
    for package in [PLCC, PGA] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../libraries/kicad/TIARA.pretty")
            .join(format!("{package}.kicad_mod"));
        let items = files::load(&path, None)?;
        let Asset::Footprint(model) = &items.first().ok_or("missing package")?.asset else {
            return Err("expected Intel footprint".into());
        };
        assert_eq!(model.pads.len(), 68);
        let verify = |n: i32, x: f64, y: f64| {
            let number = n.to_string();
            let pad = model
                .pads
                .iter()
                .find(|p| p.number == number)
                .unwrap_or_else(|| panic!("missing {package} pad {n}"));
            assert!(
                (pad.position_mm[0] - x).abs() < 1e-6 && (pad.position_mm[1] - y).abs() < 1e-6,
                "{package} pad {n}"
            );
        };
        if package == PLCC {
            for i in 0..17 {
                let along = f64::from(i - 8) * 1.27;
                verify(1 + i, -11.8, along);
                verify(18 + i, along, 11.8);
                verify(35 + i, 11.8, -along);
                verify(52 + i, -along, -11.8);
            }
        } else {
            for i in 0..9 {
                let along = f64::from(i - 4) * 2.54;
                verify(1 + 2 * i, along, 12.7);
                verify(18 + 2 * i, 12.7, -along);
                verify(35 + 2 * i, -along, -12.7);
                verify(52 + 2 * i, -12.7, along);
                if i < 8 {
                    verify(2 + 2 * i, along, 10.16);
                    verify(19 + 2 * i, 10.16, -along);
                    verify(36 + 2 * i, -along, -10.16);
                    verify(53 + 2 * i, -10.16, along);
                }
            }
        }
    }
    Ok(())
}
