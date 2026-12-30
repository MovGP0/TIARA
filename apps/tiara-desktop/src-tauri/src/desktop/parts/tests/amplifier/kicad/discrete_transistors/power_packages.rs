use super::super::{Asset, Path, files};

const TOL: f64 = 1e-6;
// Allow the finished hole to be 0.1 mm below nominal for lead insertion.
const HOLE_UNDERSIZE: f64 = 0.1;
// Smallest nominal copper ring.
const MIN_RING: f64 = 0.2;
// Smallest courtyard margin around the worst-case body.
const COURTYARD_MARGIN: f64 = 0.25;

// All dimensions are in mm, with pad 1 at the origin, the tab side at
// negative y and the marked face at positive y.
struct Package {
    name: &'static str,
    pitch: f64,
    drill: f64,
    pad_size: [f64; 2],
    copper_gap: f64,
    // Maximum lead cross-sections from the supplier drawings.
    leads: &'static [[f64; 2]],
    position_tolerance: f64,
    // The stock KiCad hole, which is too small for the largest lead.
    stock_drill: f64,
    // Body width, tab face and marked face drawn on F.Fab.
    fab: [f64; 3],
    // The same dimensions at their worst case, without the side allowance.
    worst: [f64; 3],
    // Mould flash and lead position including extra travel at minimum width.
    side_allowance: f64,
}

const PACKAGES: &[Package] = &[
    Package {
        name: "Infineon_TO-247-3_P5.46mm_Vertical",
        pitch: 5.46,
        drill: 2.1,
        pad_size: [3.1, 4.5],
        copper_gap: 2.36,
        leads: &[[1.41, 0.89], [1.40, 0.89]],
        position_tolerance: 0.25,
        stock_drill: 1.5,
        fab: [15.87, 2.72, 2.59],
        worst: [15.87, 3.035, 2.91],
        side_allowance: 0.127 + (0.25 + 1.41 - 0.99) / 2.0,
    },
    Package {
        name: "Infineon_TO-220_FullPak-3_P2.54mm_Vertical",
        pitch: 2.54,
        drill: 1.6,
        pad_size: [2.0, 2.6],
        copper_gap: 0.54,
        leads: &[[0.94, 0.63]],
        position_tolerance: 0.36,
        stock_drill: 1.2,
        fab: [10.185, 2.955, 1.745],
        worst: [10.74, 3.235, 2.635],
        // Lead position references the mounting hole at maximum material.
        // Allow both pattern shift and the full datum size variation.
        side_allowance: 0.127 + (0.36 + 0.94 - 0.61) / 2.0 + (3.45 - 3.05) / 2.0,
    },
];

#[derive(Clone, Copy)]
struct Bounds {
    min: [f64; 2],
    max: [f64; 2],
}

impl Bounds {
    // The body is centred on pad 2, one pitch from the origin.
    const fn body(pitch: f64, [width, rear, front]: [f64; 3]) -> Self {
        Self {
            min: [pitch - width / 2.0, -rear],
            max: [pitch + width / 2.0, front],
        }
    }

    const fn grow(self, [x, y]: [f64; 2]) -> Self {
        Self {
            min: [self.min[0] - x, self.min[1] - y],
            max: [self.max[0] + x, self.max[1] + y],
        }
    }

    // Smallest distance to the inner bounds, negative if they protrude.
    fn margin(self, inner: Self) -> f64 {
        [
            inner.min[0] - self.min[0],
            inner.min[1] - self.min[1],
            self.max[0] - inner.max[0],
            self.max[1] - inner.max[1],
        ]
        .into_iter()
        .fold(f64::INFINITY, f64::min)
    }
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < TOL
}

// A rectangular lead must pass on its diagonal, with the whole position
// tolerance added to it.
fn fits(drill: f64, lead: [f64; 2], position_tolerance: f64) -> bool {
    lead[0].hypot(lead[1]) + position_tolerance <= drill - HOLE_UNDERSIZE + TOL
}

fn numbers<const N: usize>(block: &str, key: &str) -> Option<[f64; N]> {
    let (_, rest) = block.split_once(&format!("({key} "))?;
    let (body, _) = rest.split_once(')')?;
    let values = body
        .split_ascii_whitespace()
        .map(|value| value.parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()?;
    values.try_into().ok()
}

// Returns the centre line and pen width of the only rectangle on a layer.
fn rectangle(text: &str, layer: &str) -> Result<(Bounds, f64), String> {
    let blocks: Vec<_> = text
        .split("(fp_rect")
        .skip(1)
        .filter(|block| {
            block
                .split_once("(layer \"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .is_some_and(|(found, _)| found == layer)
        })
        .collect();
    let [block] = blocks.as_slice() else {
        return Err(format!("{} rectangles on {layer}", blocks.len()));
    };
    let invalid = || format!("invalid rectangle on {layer}");
    let min = numbers::<2>(block, "start").ok_or_else(invalid)?;
    let max = numbers::<2>(block, "end").ok_or_else(invalid)?;
    let [pen] = numbers::<1>(block, "width").ok_or_else(invalid)?;
    Ok((Bounds { min, max }, pen))
}

fn check_holes(package: &Package, pads: &[tiara_parts::Pad]) {
    let name = package.name;
    assert_eq!(pads.len(), 3, "{name} pad count");
    // Sorting by position makes this a check of the physical lead order.
    let mut order: Vec<_> = pads.iter().collect();
    order.sort_by(|a, b| a.position_mm[0].total_cmp(&b.position_mm[0]));
    for (step, pad) in (0_u8..).zip(&order) {
        let number = (step + 1).to_string();
        assert_eq!(pad.number, number, "{name} pad order");
        let expected = [f64::from(step) * package.pitch, 0.0];
        assert!(
            near(pad.position_mm, expected),
            "{name} pad {number} position"
        );
        assert!(near(pad.offset_mm, [0.0; 2]), "{name} pad {number} offset");
        assert!(
            near(pad.size_mm, package.pad_size),
            "{name} pad {number} size"
        );
        assert!(
            pad.drill_mm
                .is_some_and(|drill| near(drill, [package.drill; 2])),
            "{name} pad {number} drill"
        );
        assert_eq!(pad.kind, "thru_hole", "{name} pad {number}");
        let shape = if step == 0 { "rect" } else { "oval" };
        assert_eq!(pad.shape, shape, "{name} pad {number}");
        let on = |layer: &str| pad.layers.iter().any(|l| l == layer);
        assert!(
            on("*.Cu") || (on("F.Cu") && on("B.Cu")),
            "{name} pad {number} copper"
        );
        assert!(
            on("*.Mask") || (on("F.Mask") && on("B.Mask")),
            "{name} pad {number} mask"
        );
        assert!(
            !pad.layers.iter().any(|l| l.ends_with("Paste")),
            "{name} pad {number} paste"
        );
    }
    for pair in order.windows(2) {
        if let [left, right] = pair {
            let distance = right.position_mm[0] - left.position_mm[0];
            let gap = distance - left.size_mm[0] / 2.0 - right.size_mm[0] / 2.0;
            assert!(
                (gap - package.copper_gap).abs() < TOL,
                "{name} copper gap {gap}"
            );
        }
    }
}

fn check_lead_fit(package: &Package, pads: &[tiara_parts::Pad]) -> Result<(), String> {
    let name = package.name;
    for pad in pads {
        let [width, height] = pad
            .drill_mm
            .ok_or_else(|| format!("{name} pad {} has no hole", pad.number))?;
        let drill = width.min(height);
        for &lead in package.leads {
            assert!(
                fits(drill, lead, package.position_tolerance),
                "{name} pad {} is too tight for {lead:?}",
                pad.number
            );
        }
        for size in pad.size_mm {
            assert!(
                (size - drill) / 2.0 >= MIN_RING - TOL,
                "{name} pad {} ring",
                pad.number
            );
        }
    }
    // Guards against a return to the stock hole.
    assert!(
        package.leads.iter().any(|&lead| !fits(
            package.stock_drill,
            lead,
            package.position_tolerance
        )),
        "{name} would fit the stock hole"
    );
    Ok(())
}

#[test]
fn power_packages_keep_pad_order_pitch_and_lead_fit() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/TIARA.pretty");
    for package in PACKAGES {
        let name = package.name;
        let items = files::load(&dir.join(format!("{name}.kicad_mod")), None)?;
        let Asset::Footprint(model) = &items.first().ok_or("missing footprint")?.asset else {
            return Err(format!("{name} is not a footprint"));
        };
        check_holes(package, &model.pads);
        check_lead_fit(package, &model.pads)?;
    }
    Ok(())
}

#[test]
fn power_package_outlines_clear_the_largest_body() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/TIARA.pretty");
    for package in PACKAGES {
        let name = package.name;
        let text = std::fs::read_to_string(dir.join(format!("{name}.kicad_mod")))
            .map_err(|error| format!("{name}: {error}"))?;
        let (fab, _) = rectangle(&text, "F.Fab")?;
        let (silk, pen) = rectangle(&text, "F.SilkS")?;
        let (courtyard, _) = rectangle(&text, "F.CrtYd")?;

        let drawn = Bounds::body(package.pitch, package.fab);
        assert!(
            near(fab.min, drawn.min) && near(fab.max, drawn.max),
            "{name} fabrication outline"
        );

        let worst = Bounds::body(package.pitch, package.worst).grow([package.side_allowance, 0.0]);
        // The body must clear the inner edge of the silkscreen stroke.
        let inside = silk.grow([-pen / 2.0; 2]);
        assert!(inside.margin(worst) >= -TOL, "{name} body touches silk");
        let outside = silk.grow([pen / 2.0; 2]);
        assert!(
            courtyard.margin(outside) >= -TOL,
            "{name} silk leaves the courtyard"
        );
        assert!(
            courtyard.margin(worst) >= COURTYARD_MARGIN - TOL,
            "{name} courtyard margin"
        );

        let half = package.pad_size.map(|size| size / 2.0);
        let pads = Bounds {
            min: [0.0; 2],
            max: [package.pitch + package.pitch, 0.0],
        }
        .grow(half);
        assert!(
            courtyard.margin(pads) >= -TOL,
            "{name} pads leave the courtyard"
        );
    }
    Ok(())
}
