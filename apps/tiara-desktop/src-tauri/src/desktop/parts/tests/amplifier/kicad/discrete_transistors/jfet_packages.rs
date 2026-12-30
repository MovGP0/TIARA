use super::super::{Asset, Path, files};
use super::{Component, Geometry, IEC_STYLE};
use std::collections::BTreeSet;
use std::f64::consts::FRAC_PI_4;

const INNER: i32 = 2_540_000;
const OUTER: i32 = 5_080_000;
const JFE150_SHEET: &str = "https://www.ti.com/lit/ds/symlink/jfe150.pdf";
const JFE150_RATINGS: [&str; 3] = [
    "VDS ±40V",
    "IDSS 24-46mA at 25°C, VDS=10V and VGS=0V",
    "0.8nV/√Hz typ at 1kHz, IDS=5mA and VDS=5V",
];

struct Part {
    name: &'static str,
    maker: &'static str,
    package: &'static str,
    footprint: &'static str,
    filters: &'static str,
    sheet: &'static str,
    // Voltage, IDSS and noise, each with its test conditions.
    ratings: [&'static str; 3],
    // Gate, drain and source pads of each transistor unit.
    jfets: &'static [[&'static str; 3]],
    // Pad and name of each pin in the last unit.
    extra: &'static [(&'static str, &'static str)],
}

impl Part {
    fn clamped(&self) -> bool {
        self.extra.iter().any(|(_, name)| *name == "VCH")
    }
}

const PARTS: &[Part] = &[
    Part {
        name: "JFE150DBV",
        maker: "Texas Instruments",
        package: "SOT-23-5",
        footprint: "Package_TO_SOT_SMD:SOT-23-5",
        filters: "SOT?23?5*",
        sheet: JFE150_SHEET,
        ratings: JFE150_RATINGS,
        jfets: &[["3", "5", "4"]],
        extra: &[("1", "VCH"), ("2", "VCL")],
    },
    Part {
        name: "JFE150DCK",
        maker: "Texas Instruments",
        package: "SC-70-5",
        footprint: "Package_TO_SOT_SMD:SOT-353_SC-70-5",
        filters: "*SC?70?5*",
        sheet: JFE150_SHEET,
        ratings: JFE150_RATINGS,
        jfets: &[["3", "5", "4"]],
        extra: &[("1", "VCH"), ("2", "VCL")],
    },
    Part {
        name: "JFE2140D",
        maker: "Texas Instruments",
        package: "SOIC-8",
        footprint: "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm",
        filters: "SOIC?8*3.9x4.9mm*P1.27mm*",
        sheet: "https://www.ti.com/lit/ds/symlink/jfe2140.pdf",
        ratings: [
            "VDS ±40V",
            "IDSS 12-23mA at 25°C, VDS=10V and VGS=0V",
            "1.1nV/√Hz typ at 1kHz, IDS=2mA and VDS=10V",
        ],
        jfets: &[["4", "2", "1"], ["8", "6", "5"]],
        extra: &[("3", "VCH"), ("7", "VCL")],
    },
    Part {
        name: "IF3602",
        maker: "InterFET IF3602T78",
        package: "TO-78",
        footprint: "TIARA:InterFET_TO-78-7_IF3602T78",
        filters: "InterFET?TO-78-7?IF3602T78",
        sheet: "https://interfet.com/wp-content/uploads/jfet-if3602-interfet.pdf",
        ratings: [
            "reverse gate rating -20V",
            "IDSS 30mA min and 300mA typ at VDS=10V and VGS=0V (pulsed)",
            "0.35nV/√Hz typ at 100Hz, ID=5mA and VDS=3V",
        ],
        jfets: &[["3", "2", "1"], ["7", "6", "5"]],
        extra: &[("4", "CASE")],
    },
];

fn find(name: &str) -> Option<&'static Part> {
    PARTS.iter().find(|part| part.name == name)
}

pub(super) fn contains(name: &str) -> bool {
    find(name).is_some()
}

pub(super) fn check(component: &Component, name: &str) {
    let Some(part) = find(name) else {
        panic!("{name} is not listed")
    };
    for style in [1, IEC_STYLE] {
        check_transistor_pins(component, part, style);
        check_last_unit(component, part, style);
    }
    for (unit, _) in (1_u16..).zip(part.jfets) {
        super::jfet::check_artwork(component, name, unit);
        assert!(
            component.artwork.graphics.iter().any(|g| {
                g.unit == unit
                    && g.style == 1
                    && matches!(&g.geometry, Geometry::Polyline { points }
                        if matches!(points.as_slice(), [tip, a, b, end]
                            if tip == end && a[0] == b[0] && a[0] < tip[0]))
            }),
            "{name} unit {unit} Standard gate arrow points inward"
        );
    }
}

fn check_transistor_pins(component: &Component, part: &Part, style: u16) {
    let name = part.name;
    let visible: Vec<_> = component
        .pins
        .iter()
        .filter(|p| p.style == 0 || p.style == style)
        .collect();
    // Together with the lookups by number, this rejects a lead 8 on IF3602.
    assert_eq!(
        visible.len(),
        part.jfets.len() * 3 + part.extra.len(),
        "{name} style {style} pin count"
    );
    // TI's Standard gate lead reaches the channel without a separate line.
    let gate_length = if part.clamped() && style == 1 {
        5_334_000
    } else {
        INNER
    };
    for (unit, pads) in (1_u16..).zip(part.jfets) {
        for (number, role) in pads.iter().zip(["G", "D", "S"]) {
            let (at, length, angle, kind) = match role {
                "G" => ([-OUTER, 0], gate_length, 0, "input"),
                "D" => ([INNER, OUTER], INNER, 270, "passive"),
                _ => ([INNER, -OUTER], INNER, 90, "passive"),
            };
            let pin = visible
                .iter()
                .find(|p| p.number == *number)
                .unwrap_or_else(|| panic!("{name} missing pad {number}"));
            // The TI symbols leave their transistor pins unnamed.
            let label = if part.clamped() {
                String::new()
            } else {
                format!("{role}{unit}")
            };
            assert_eq!(pin.unit, unit, "{name} pad {number}");
            assert_eq!(pin.name, label, "{name} pad {number}");
            assert_eq!(
                (pin.position_nm, pin.length_nm, pin.angle),
                (at, length, angle),
                "{name} style {style} pad {number}"
            );
            assert_eq!(pin.electrical, kind, "{name} pad {number}");
            assert_eq!(pin.shape, "line", "{name} pad {number}");
            assert!(!pin.hidden, "{name} pad {number} is hidden");
        }
    }
}

// The last unit holds either the two clamp terminals or the metal case.
fn check_last_unit(component: &Component, part: &Part, style: u16) {
    let name = part.name;
    let unit = if part.jfets.len() == 1 { 2 } else { 3 };
    for &(number, role) in part.extra {
        let (at, length, angle) = match role {
            "VCH" => ([0, 10_160_000], OUTER, 270),
            "VCL" => ([0, -10_160_000], OUTER, 90),
            _ => ([-7_620_000, 0], INNER, 0),
        };
        let pin = component
            .pins
            .iter()
            .find(|p| p.number == number && (p.style == 0 || p.style == style))
            .unwrap_or_else(|| panic!("{name} missing pad {number}"));
        assert_eq!(pin.unit, unit, "{name} {role}");
        assert_eq!(pin.name, role, "{name} pad {number}");
        assert_eq!(
            (pin.position_nm, pin.length_nm, pin.angle),
            (at, length, angle),
            "{name} {role}"
        );
        assert_eq!(pin.electrical, "passive", "{name} {role}");
        assert_eq!(pin.shape, "line", "{name} {role}");
        assert!(!pin.hidden, "{name} {role} is hidden");
    }
    let mut labels = Vec::new();
    let mut outlined = false;
    for graphic in &component.artwork.graphics {
        if graphic.unit == unit && graphic.style == style {
            if let Geometry::Text { label } = &graphic.geometry {
                labels.push(label.value.as_str());
            } else {
                outlined = true;
            }
        }
    }
    let expected: &[&str] = if part.clamped() { &[] } else { &["CASE"] };
    assert_eq!(labels, expected, "{name} style {style} labels");
    assert!(outlined, "{name} style {style} unit {unit} outline");
}

#[test]
fn low_noise_jfets_keep_package_ratings_and_status() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for part in PARTS {
        let name = part.name;
        assert!(names.insert(name), "{name} listed twice");
        let item = items
            .iter()
            .find(|item| item.name == name)
            .ok_or_else(|| format!("{name} is missing"))?;
        let Asset::Symbol(component) = &item.asset else {
            return Err(format!("{name} is not a symbol"));
        };
        assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
        for (field, expected) in [
            ("Value", name),
            ("Footprint", part.footprint),
            ("ki_fp_filters", part.filters),
            ("Datasheet", part.sheet),
        ] {
            assert_eq!(component.field(field), expected, "{name} {field}");
        }
        let description = component.field("Description");
        for rating in part.ratings {
            assert!(description.contains(rating), "{name} {rating}");
        }
        assert!(
            description.ends_with(&format!(", {}", part.package)),
            "{name} package"
        );
        let dual = part.jfets.len() == 2;
        assert_eq!(description.starts_with("Dual matched "), dual, "{name}");
        assert_eq!(
            description.contains("clamp diodes"),
            part.clamped(),
            "{name}"
        );
        let keywords = component.field("ki_keywords");
        assert!(
            keywords.starts_with(part.maker) && keywords.contains("N-Channel JFET low noise"),
            "{name} keywords"
        );
        assert_eq!(keywords.contains("dual matched"), dual, "{name}");
        assert_eq!(keywords.contains("clamp diodes"), part.clamped(), "{name}");
        for status in ["obsolete", "discontinued", "nrnd", "not recommended"] {
            assert!(
                !keywords.to_ascii_lowercase().contains(status),
                "{name} is not {status}"
            );
        }
    }
    assert_eq!(names.len(), 4);
    Ok(())
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-5
}

#[test]
fn interfet_to78_keeps_seven_pads_on_the_pitch_circle() -> Result<(), String> {
    const RADIUS: f64 = 5.08 / 2.0;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty/InterFET_TO-78-7_IF3602T78.kicad_mod");
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing footprint")?.asset else {
        return Err("IF3602T78 is not a footprint".to_owned());
    };
    // Position 8, next to the tab, has no lead.
    assert_eq!(model.pads.len(), 7);
    for step in 0_u8..7 {
        let number = (step + 1).to_string();
        let pad = model
            .pads
            .iter()
            .find(|pad| pad.number == number)
            .ok_or_else(|| format!("missing pad {number}"))?;
        // Counterclockwise from pad 1 in top view, where y points down.
        let angle = f64::from(step) * FRAC_PI_4;
        let expected = [RADIUS * (angle.cos() - 1.0), -RADIUS * angle.sin()];
        assert!(near(pad.position_mm, expected), "pad {number} position");
        assert!(near(pad.offset_mm, [0.0; 2]), "pad {number} offset");
        assert!(near(pad.size_mm, [1.4; 2]), "pad {number} size");
        assert!(
            pad.drill_mm.is_some_and(|drill| near(drill, [0.8; 2])),
            "pad {number} drill"
        );
        assert_eq!(pad.kind, "thru_hole", "pad {number}");
        let shape = if step == 0 { "roundrect" } else { "circle" };
        assert_eq!(pad.shape, shape, "pad {number}");
        let on = |layer: &str| pad.layers.iter().any(|l| l == layer);
        assert!(
            on("*.Cu") || (on("F.Cu") && on("B.Cu")),
            "pad {number} copper"
        );
        assert!(
            on("*.Mask") || (on("F.Mask") && on("B.Mask")),
            "pad {number} mask"
        );
        assert!(
            !pad.layers.iter().any(|l| l.ends_with("Paste")),
            "pad {number} paste"
        );
    }
    Ok(())
}
