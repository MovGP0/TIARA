use super::super::{Asset, Path, files};
use super::Point;

const BASE: &str = "Q_NMOS_SSSGD_AvalancheRated";

// The two Infineon drawings have different land dimensions. The TI suffix
// selects the thermal pad and stencil, even for the same nominal body size.
const GROUPS: &[(&str, &str)] = &[
    (
        "Package_SON:Infineon_PG-TDSON-8_6.15x5.15mm",
        "BSC028N06LS3 BSC046N10NS3G BSC047N08NS3G BSC057N08NS3G BSC060N10NS3G BSC070N10NS3G
         BSC079N10NSG BSC082N10LSG BSC100N10NSFG BSC105N10LSFG BSC109N10NS3G BSC118N10NSG
         BSC123N08NS3G BSC123N10LSG BSC159N10LSFG BSC160N10NS3G BSC196N10NSG BSC252N10NSFG
         BSC265N10LSFG BSC340N08NS3G BSC440N10NS3G",
    ),
    (
        "Package_TO_SOT_SMD:TDSON-8-1",
        "BSC026N08NS5 BSC030N08NS5 BSC035N10NS5 BSC037N08NS5 BSC040N08NS5 BSC040N10NS5
         BSC052N08NS5 BSC061N08NS5 BSC070N10NS5 BSC072N08NS5 BSC098N10NS5 BSC117N08NS5",
    ),
    (
        "TIARA:Texas_DNH0008A_P0.65mm",
        "CSD17577Q3A CSD17581Q3A CSD18543Q3A",
    ),
    (
        "TIARA:Texas_DNK0008A_P1.27mm",
        "CSD16570Q5B CSD17556Q5B CSD17570Q5B CSD17573Q5B CSD17576Q5B CSD18502Q5B CSD18509Q5B
         CSD18532NQ5B CSD18532Q5B CSD18540Q5B CSD19502Q5B CSD19532Q5B",
    ),
    ("TIARA:Texas_DQG0008A_P0.65mm", "CSD16327Q3 CSD19537Q3"),
    (
        "TIARA:Texas_DQH0008A_P1.27mm",
        "CSD16321Q5 CSD16322Q5 CSD16325Q5 CSD16401Q5 CSD16407Q5 CSD16408Q5 CSD16414Q5
         CSD16415Q5 CSD17303Q5 CSD17311Q5 CSD17312Q5 CSD17559Q5",
    ),
    (
        "TIARA:Texas_DQJ0008A_P1.27mm",
        "CSD16342Q5A CSD16403Q5A CSD16404Q5A CSD16410Q5A CSD16412Q5A CSD16413Q5A CSD17301Q5A
         CSD17302Q5A CSD17305Q5A CSD17306Q5A CSD17307Q5A CSD17310Q5A CSD17322Q5A CSD17327Q5A
         CSD17501Q5A CSD17505Q5A CSD17506Q5A CSD17507Q5A CSD17510Q5A CSD17522Q5A CSD17527Q5A
         CSD17551Q5A CSD17552Q5A CSD17553Q5A CSD17555Q5A CSD17577Q5A CSD17578Q5A CSD17579Q5A
         CSD18501Q5A CSD18503Q5A CSD18504Q5A CSD18531Q5A CSD18533Q5A CSD18534Q5A CSD18537NQ5A
         CSD18563Q5A CSD19531Q5A CSD19533Q5A CSD19534Q5A",
    ),
    (
        "TIARA:onsemi_PQFN-8_483AG_P1.27mm",
        "FDMS8050 FDMS8050ET30 FDMS8350L FDMS8350LET40 FDMS86150 FDMS86150ET100 FDMS86152
         FDMS86202 FDMS86202ET120 FDMS86255 FDMS86255ET150 FDMS86350 FDMS86350ET80 FDMS86550
         FDMS86550ET60",
    ),
];

pub(in super::super) fn is_avalanche(name: &str) -> bool {
    name == BASE
        || super::lfpak33::contains(name)
        || super::is_powerpak(name)
        || (["BSC", "CSD", "FDMS"].iter().any(|p| name.starts_with(p))
            && GROUPS
                .iter()
                .any(|(_, parts)| parts.split_ascii_whitespace().any(|p| p == name)))
}

// The hook on the drain side distinguishes the avalanche diode from the
// plain cathode bar on the other MOSFETs.
pub(super) fn valid_hook(name: &str, unit: u16, end: Point, rest: &[Point]) -> bool {
    if is_avalanche(name)
        || super::directfet::contains(name)
        || super::vishay::avalanche(name)
        || super::silicon_carbide::avalanche(name)
        || super::small_pmos::avalanche(name)
        || super::power_mosfets::avalanche(name)
        || super::small_switches::avalanche(name)
        || super::so8::avalanche(name, unit)
    {
        matches!(rest, [hook] if hook[0] == end[0] && hook[1].signum() == end[1].signum() && hook[1].abs() < end[1].abs())
    } else {
        rest.is_empty()
    }
}

#[test]
fn avalanche_parts_keep_supplier_package_and_rating_conditions() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad");
    let items = files::load(&dir.join("Transistor_FET.kicad_sym"), None)?;
    let base = items
        .iter()
        .find(|item| item.name == BASE)
        .ok_or("missing avalanche template")?;
    let Asset::Symbol(template) = &base.asset else {
        panic!("{BASE}")
    };
    assert!(
        template.artwork.graphics.iter().any(|g| g.style == 1
            && matches!(&g.geometry, super::Geometry::Polyline { points }
            if matches!(points.as_slice(), [a, b, c, d]
                if a[0] < b[0] && b[0] < c[0] && c[0] < d[0] && b[1] == c[1] &&
                    (a[1] - b[1]).signum() * (d[1] - c[1]).signum() == -1))),
        "Standard avalanche cathode"
    );
    let mut names = std::collections::BTreeSet::new();
    for &(footprint, parts) in GROUPS {
        for name in parts.split_ascii_whitespace() {
            assert!(names.insert(name), "{name}");
            let part = items
                .iter()
                .find(|item| item.name == name)
                .ok_or_else(|| name.to_owned())?;
            let Asset::Symbol(component) = &part.asset else {
                panic!("{name}")
            };
            assert_eq!(component.field("Footprint"), footprint, "{name}");
            assert!(
                component.field("Datasheet").starts_with("https://"),
                "{name}"
            );
            let description = component.field("Description");
            let (_, pattern) = footprint.split_once(':').ok_or("missing library")?;
            assert_eq!(
                component.field("ki_fp_filters"),
                pattern.replace(['-', '_'], "?"),
                "{name}"
            );
            assert!(
                component
                    .field("ki_keywords")
                    .split_ascii_whitespace()
                    .any(|k| k == "avalanche")
            );
            assert!(
                ["Tc=25 C", "Ta=25 C", "package limit"]
                    .iter()
                    .any(|condition| description.contains(condition)),
                "{name}"
            );
            if name == "FDMS8350LET40" {
                assert!(description.contains("219nC Qg max"));
                assert!(
                    description.contains("discontinued")
                        && description.contains("not recommended for new designs")
                );
                assert!(
                    component
                        .field("ki_keywords")
                        .split_ascii_whitespace()
                        .any(|k| k == "NRND")
                );
            }
            assert!(
                description.contains("A Id (") && description.contains("Rds(on) max at Vgs="),
                "{name}"
            );
            assert!(
                description.contains(if name.starts_with("FDMS") {
                    "Qg max at Vgs="
                } else {
                    "Qg typ at Vgs="
                }),
                "{name}"
            );
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
        }
    }
    assert_eq!(names.len(), 116);
    Ok(())
}

struct Pattern {
    name: &'static str,
    pitch: f64,
    source_x: f64,
    lead_size: [f64; 2],
    drain_left: f64,
    drain_right: f64,
    drain_height: f64,
    windows: usize,
}

const PATTERNS: &[Pattern] = &[
    Pattern {
        name: "Texas_DNH0008A_P0.65mm",
        pitch: 0.65,
        source_x: -1.55,
        lead_size: [0.7, 0.4],
        drain_left: -0.61,
        drain_right: 1.9,
        drain_height: 2.55,
        windows: 12,
    },
    Pattern {
        name: "Texas_DNK0008A_P1.27mm",
        pitch: 1.27,
        source_x: -2.82,
        lead_size: [0.76, 0.41],
        drain_left: -1.09,
        drain_right: 3.25,
        drain_height: 5.5,
        windows: 19,
    },
    Pattern {
        name: "Texas_DQG0008A_P0.65mm",
        pitch: 0.65,
        source_x: -1.435,
        lead_size: [0.63, 0.5],
        drain_left: -0.56,
        drain_right: 1.75,
        drain_height: 2.45,
        windows: 10,
    },
    Pattern {
        name: "Texas_DQH0008A_P1.27mm",
        pitch: 1.27,
        source_x: -2.795,
        lead_size: [0.91, 0.51],
        drain_left: -1.68,
        drain_right: 3.25,
        drain_height: 4.52,
        windows: 17,
    },
    Pattern {
        name: "Texas_DQJ0008A_P1.27mm",
        pitch: 1.27,
        source_x: -2.753,
        lead_size: [0.75, 0.675],
        drain_left: -1.823,
        drain_right: 3.127,
        drain_height: 4.485,
        windows: 24,
    },
    Pattern {
        name: "onsemi_PQFN-8_483AG_P1.27mm",
        pitch: 1.27,
        source_x: -2.67,
        lead_size: [1.27, 0.61],
        drain_left: -1.485,
        drain_right: 3.305,
        drain_height: 4.42,
        windows: 14,
    },
];

#[test]
fn avalanche_land_patterns_keep_three_sources_gate_and_common_drain() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/TIARA.pretty");
    for &Pattern {
        name,
        pitch,
        source_x,
        lead_size,
        drain_left,
        drain_right,
        drain_height,
        windows,
    } in PATTERNS
    {
        let items = files::load(&dir.join(format!("{name}.kicad_mod")), None)?;
        let Asset::Footprint(model) = &items.first().ok_or("missing footprint")?.asset else {
            panic!("{name}")
        };
        let mask_defined = name.starts_with("Texas_DQH") || name.starts_with("Texas_DNH");
        let mut leads = [false; 4];
        let mut left = f64::INFINITY;
        let mut right = f64::NEG_INFINITY;
        let mut height = 0.0_f64;
        let mut paste = 0;
        for pad in &model.pads {
            let on = |layer| pad.layers.iter().any(|l| l == layer);
            let [x, y] = pad.position_mm;
            assert_eq!(
                on("F.Paste"),
                pad.number.is_empty() && !on("F.Mask"),
                "{name}"
            );
            if pad.number.is_empty() {
                assert!(!on("F.Cu"), "{name}");
                if on("F.Paste") {
                    paste += 1;
                    for layer in ["F.Cu", "F.Mask"] {
                        assert!(
                            covers_window(&model.pads, pad, layer, mask_defined),
                            "{name} paste outside {layer} at {x},{y}"
                        );
                    }
                }
            } else if pad.number == "5" {
                assert!(on("F.Cu"), "{name}");
                height = height.max(pad.size_mm[1]);
                assert!(
                    y.abs() + pad.size_mm[1] / 2.0 <= drain_height / 2.0 + 1e-6,
                    "{name}"
                );
                left = left.min(x - pad.size_mm[0] / 2.0);
                right = right.max(x + pad.size_mm[0] / 2.0);
            } else {
                let index = pad.number.parse::<u8>().map_err(|e| e.to_string())? - 1;
                assert!(on("F.Cu") && (x - source_x).abs() < 1e-6, "{name}");
                assert!(
                    (f64::from(index) - 1.5).mul_add(-pitch, y).abs() < 1e-6,
                    "{name}"
                );
                assert!(!leads[usize::from(index)], "{name} duplicate lead");
                leads[usize::from(index)] = true;
                for (actual, expected) in pad.size_mm.into_iter().zip(lead_size) {
                    assert!((actual - expected).abs() < 1e-6, "{name}");
                }
            }
        }
        assert_eq!(leads, [true; 4], "{name}");
        assert!(
            (left - drain_left).abs() < 1e-6 && (right - drain_right).abs() < 1e-6,
            "{name}"
        );
        assert!((height - drain_height).abs() < 1e-6, "{name}");
        assert_eq!(paste, windows, "{name}");
    }
    Ok(())
}

// The DQG finger stencil spans the join between two pieces of pad 5.
// Merge the horizontal intervals covering the full height of the window.
// This checks axis-aligned bounds. The KiCad plots show the rounded corners.
pub(super) fn covers_window(
    pads: &[tiara_parts::Pad],
    window: &tiara_parts::Pad,
    layer: &str,
    mask_defined: bool,
) -> bool {
    // TI rounds dimension chains to 0.001 mm in the stencil drawing.
    const TOL: f64 = 0.001;
    let [x, y] = window.position_mm;
    let [width, height] = window.size_mm;
    let mut spans = Vec::new();
    for pad in pads {
        // The domain pad has no mask expansion field. For the two mask-defined
        // packages use TI's required 0.05 mm overlap on each edge of leads 1-4.
        let inset = if mask_defined && layer == "F.Mask" && !pad.number.is_empty() {
            0.05
        } else {
            0.0
        };
        if pad.layers.iter().any(|l| l == layer)
            && (pad.position_mm[1] - y).abs() <= (pad.size_mm[1] - height) / 2.0 - inset + TOL
        {
            let center = pad.position_mm[0];
            let half = pad.size_mm[0] / 2.0 - inset;
            spans.push((center - half, center + half));
        }
    }
    spans.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut edge = x - width / 2.0;
    for (start, end) in spans {
        if start > edge + TOL {
            break;
        }
        edge = edge.max(end);
    }
    edge + TOL >= x + width / 2.0
}

// These templates use a 0.2032 mm pen for all three strokes. The
// arrowhead must clear both the channel and the vertical source tie.
pub(super) fn check_arrow_clearance(lines: &[&[Point]], tip: Point, name: &str) {
    // The gate can also be a centred vertical stroke. The source tie
    // identifies the channel regardless of the order of the polylines.
    let (channel, tie) = lines
        .iter()
        .find_map(|line| match **line {
            [[x, 0], [join, 0], [end, _]] if x < tip[0] && join == end => Some((x, join)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{name} substrate tie"));
    assert!(
        lines.iter().any(|line| matches!(**line,
            [[x, y], [x2, y2]] if x == channel && x == x2 && y != 0 && y == -y2)),
        "{name} centre segment"
    );
    assert!(
        lines.iter().any(|line| {
            matches!(**line, [a, point, b] if point == tip
                && arrow_clears_rails([a[0], tip[0], b[0]], channel, tie))
        }),
        "{name} arrow touches channel or source tie"
    );
}

fn arrow_clears_rails(xs: [i32; 3], channel: i32, tie: i32) -> bool {
    xs.into_iter()
        .all(|x| x - channel > 203_200 && tie - x > 203_200)
}

#[test]
fn either_end_of_the_arrow_must_clear_both_rails() {
    let channel = 1_016_000;
    let tie = 2_159_000;
    for xs in [
        [1_841_000, 1_333_000, 1_841_000],
        [1_333_000, 1_841_000, 1_333_000],
    ] {
        assert!(arrow_clears_rails(xs, channel, tie));
        for index in 0..3 {
            for edge in [channel + 203_200, tie - 203_200] {
                let mut touching = xs;
                touching[index] = edge;
                assert!(!arrow_clears_rails(touching, channel, tie));
            }
        }
    }
}
