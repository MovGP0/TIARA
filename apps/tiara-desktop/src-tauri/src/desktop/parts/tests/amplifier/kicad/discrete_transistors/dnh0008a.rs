use super::super::{Asset, Path, files};
use tiara_parts::Pad;

const NAME: &str = "TI_DNH0008A_3.3x3.3mm_P0.65mm";
const TOL: f64 = 1e-6;

// Centre and size of a rectangular land or aperture.
type Shape = ([f64; 2], [f64; 2]);

// Rows of the four leads on either side, 0.65 mm apart.
const ROWS: [f64; 4] = [-0.975, -0.325, 0.325, 0.975];
const LEAD_APERTURE: [f64; 2] = [0.6, 0.3];
const TAB_APERTURE: [f64; 2] = [0.705, 1.125];

// Pad 5 joins the thermal tab and all four right-hand leads.
const LANDS: [(&str, &str, Shape); 5] = [
    ("1", "drain", ([-1.55, -0.975], [0.7, 0.4])),
    ("2", "drain", ([-1.55, -0.325], [0.7, 0.4])),
    ("3", "drain", ([-1.55, 0.325], [0.7, 0.4])),
    ("4", "gate", ([-1.55, 0.975], [0.7, 0.4])),
    ("5", "source", ([0.645, 0.0], [2.51, 2.55])),
];

// The parsed pads, and the raw text for corner ratios, the custom mask
// outline and the courtyard.
fn load() -> Result<(Vec<Pad>, String), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{NAME}.kicad_mod"));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing footprint")?.asset else {
        return Err(format!("{NAME} is not a footprint"));
    };
    let text = std::fs::read_to_string(&path).map_err(|error| format!("{NAME}: {error}"))?;
    Ok((model.pads.clone(), text))
}

fn near<const N: usize>(left: [f64; N], right: [f64; N]) -> bool {
    left.iter()
        .zip(right)
        .all(|(left, right)| (left - right).abs() < TOL)
}

// Left, top, right and bottom edges.
const fn edges((position, size): Shape) -> [f64; 4] {
    let [x, y] = position;
    let [width, height] = size;
    [
        x - width / 2.0,
        y - height / 2.0,
        x + width / 2.0,
        y + height / 2.0,
    ]
}

const fn pad_edges(pad: &Pad) -> [f64; 4] {
    edges((pad.position_mm, pad.size_mm))
}

const fn inset([left, top, right, bottom]: [f64; 4], by: f64) -> [f64; 4] {
    [left + by, top + by, right - by, bottom - by]
}

fn inside(inner: [f64; 4], outer: [f64; 4]) -> bool {
    inner[0] >= outer[0] - TOL
        && inner[1] >= outer[1] - TOL
        && inner[2] <= outer[2] + TOL
        && inner[3] <= outer[3] + TOL
}

// The larger axis gap between two rectangles, negative when they overlap.
fn gap(first: [f64; 4], second: [f64; 4]) -> f64 {
    let across = (second[0] - first[2]).max(first[0] - second[2]);
    let down = (second[1] - first[3]).max(first[1] - second[3]);
    across.max(down)
}

fn on_layer(pad: &Pad, layer: &str) -> bool {
    pad.layers.iter().any(|found| found.as_str() == layer)
}

fn exactly_on(pad: &Pad, layers: &[&str]) -> bool {
    pad.layers.len() == layers.len() && layers.iter().all(|layer| on_layer(pad, layer))
}

fn layer_pads<'a>(pads: &'a [Pad], layer: &str) -> Vec<&'a Pad> {
    pads.iter().filter(|pad| on_layer(pad, layer)).collect()
}

fn only<'a>(pads: &'a [Pad], number: &str) -> Result<&'a Pad, String> {
    let mut found = pads.iter().filter(|pad| pad.number == number);
    match (found.next(), found.next()) {
        (Some(pad), None) => Ok(pad),
        _ => Err(format!("pad {number} must occur once")),
    }
}

// Reads the numbers before the next closing parenthesis.
fn values<const N: usize>(text: &str) -> Option<[f64; N]> {
    let (body, _) = text.split_once(')')?;
    body.split_ascii_whitespace()
        .map(|value| value.parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()
}

fn numbers<const N: usize>(block: &str, key: &str) -> Result<[f64; N], String> {
    block
        .split_once(&format!("({key} "))
        .and_then(|(_, rest)| values(rest))
        .ok_or_else(|| format!("missing or invalid {key}"))
}

// The raw text of the only custom pad, which is the source mask opening.
fn source_mask(text: &str) -> Result<&str, String> {
    let mut found = text
        .split("(pad ")
        .skip(1)
        .filter(|block| block.starts_with("\"\" smd custom"));
    match (found.next(), found.next()) {
        (Some(block), None) => Ok(block),
        _ => Err("the source mask must be one custom pad".to_owned()),
    }
}

fn outline(block: &str) -> Result<Vec<[f64; 2]>, String> {
    block
        .split("(xy ")
        .skip(1)
        .map(values::<2>)
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "invalid mask outline".to_owned())
}

fn check_shapes(found: &[&Pad], expected: &[Shape], what: &str) {
    assert_eq!(found.len(), expected.len(), "{what} count");
    for &(position, size) in expected {
        let matches = found
            .iter()
            .filter(|pad| near(pad.position_mm, position) && near(pad.size_mm, size))
            .count();
        assert_eq!(matches, 1, "{what} at {position:?}");
    }
    for pad in found {
        assert_eq!(pad.shape, "roundrect", "{what} shape");
    }
}

#[test]
fn dnh0008a_keeps_five_lands_with_one_common_source() -> Result<(), String> {
    let (pads, text) = load()?;
    // Five lands, four signal openings, one source opening, eight source
    // stencil apertures.
    assert_eq!(pads.len(), 18);
    for pad in &pads {
        assert_eq!(pad.kind, "smd");
        assert!(pad.drill_mm.is_none() && pad.angle.abs() < TOL);
    }
    assert_eq!(layer_pads(&pads, "F.Cu").len(), LANDS.len());
    let numbered = pads.iter().filter(|pad| !pad.number.is_empty()).count();
    assert_eq!(numbered, LANDS.len(), "no separate pads 6 to 8");

    for (number, role, (position, size)) in LANDS {
        let pad = only(&pads, number)?;
        assert!(near(pad.position_mm, position), "{role} {number} position");
        assert!(near(pad.size_mm, size), "{role} {number} size");
        assert!(near(pad.offset_mm, [0.0; 2]), "{role} {number} offset");
        assert_eq!(pad.shape, "roundrect", "{role} {number}");
        // Mask and paste have their own pads.
        assert!(exactly_on(pad, &["F.Cu"]), "{role} {number} layers");
    }

    let source = inset(pad_edges(only(&pads, "5")?), 0.05);
    for row in ROWS {
        assert!(
            inside(edges(([1.55, row], LEAD_APERTURE)), source),
            "source copper must cover the lead at {row}"
        );
    }
    assert!(text.contains("(duplicate_pad_numbers_are_jumpers no)"));
    Ok(())
}

#[test]
fn dnh0008a_mask_defines_every_land() -> Result<(), String> {
    let (pads, text) = load()?;
    let (custom, signals): (Vec<_>, Vec<_>) = layer_pads(&pads, "F.Mask")
        .into_iter()
        .partition(|pad| pad.shape == "custom");
    check_shapes(
        &signals,
        &ROWS.map(|row| ([-1.55, row], LEAD_APERTURE)),
        "signal mask",
    );
    for pad in signals {
        assert!(exactly_on(pad, &["F.Mask", "F.Paste"]), "signal layers");
    }
    for (number, _, _) in LANDS.iter().take(4) {
        let land = only(&pads, number)?;
        let opening = edges((land.position_mm, LEAD_APERTURE));
        assert!(near(opening, inset(pad_edges(land), 0.05)), "pad {number}");
    }

    let [opening] = custom.as_slice() else {
        return Err(format!("{} custom mask openings", custom.len()));
    };
    assert!(opening.number.is_empty() && exactly_on(opening, &["F.Mask"]));
    let block = source_mask(&text)?;
    assert_eq!(
        block.matches("(gr_").count(),
        1,
        "one source mask primitive"
    );
    assert!(block.split_whitespace().any(|token| token == "(gr_poly"));
    // Points are relative to the anchor, which lies inside the outline.
    assert!(near(numbers::<2>(block, "at")?, [0.0; 2]));
    assert!(near(numbers::<2>(block, "size")?, [1.0, 2.0]));
    assert!(block.contains("(anchor rect)") && block.contains("(fill yes)"));
    let [width] = numbers::<1>(block, "width")?;
    assert!((width - 0.1).abs() < TOL, "mask outline width {width}");

    // The tab, with one finger for each lead.
    let mut expected = vec![[-0.51, -1.175], [1.165, -1.175]];
    for row in ROWS {
        expected.extend([
            [1.165, row - 0.1],
            [1.8, row - 0.1],
            [1.8, row + 0.1],
            [1.165, row + 0.1],
        ]);
    }
    expected.extend([[1.165, 1.175], [-0.51, 1.175]]);
    let points = outline(block)?;
    assert_eq!(points.len(), expected.len());
    for (point, wanted) in points.iter().zip(expected) {
        assert!(near(*point, wanted), "mask point {point:?}, not {wanted:?}");
    }

    // Half the line width lies outside the points.
    let start = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    let extent = points
        .iter()
        .fold(start, |[left, top, right, bottom], &[x, y]| {
            [left.min(x), top.min(y), right.max(x), bottom.max(y)]
        });
    let drawn = inset(extent, -width / 2.0);
    let land = pad_edges(only(&pads, "5")?);
    assert!(near(drawn, inset(land, 0.05)), "source mask {drawn:?}");
    Ok(())
}

#[test]
fn dnh0008a_keeps_stencil_apertures_and_gaps() -> Result<(), String> {
    let (pads, _) = load()?;
    let paste = layer_pads(&pads, "F.Paste");
    let mut expected = Vec::new();
    for row in ROWS {
        expected.extend([([-1.55, row], LEAD_APERTURE), ([1.55, row], LEAD_APERTURE)]);
    }
    for x in [-0.2075, 0.6975] {
        expected.extend([([x, -0.6625], TAB_APERTURE), ([x, 0.6625], TAB_APERTURE)]);
    }
    check_shapes(&paste, &expected, "stencil");

    // Source apertures stay within the tab or their own lead's opening.
    let tab = [-0.56, -1.225, 1.215, 1.225];
    for pad in paste.iter().filter(|pad| pad.position_mm[0] > -1.0) {
        assert!(pad.number.is_empty() && exactly_on(pad, &["F.Paste"]));
        let aperture = pad_edges(pad);
        let in_finger = ROWS
            .iter()
            .any(|row| inside(aperture, [1.215, row - 0.15, 1.85, row + 0.15]));
        assert!(
            inside(aperture, tab) || in_finger,
            "paste outside the mask opening at {:?}",
            pad.position_mm
        );
    }

    // 0.2 mm webs split the tab both ways and separate it from the leads.
    let first = edges(([-0.2075, -0.6625], TAB_APERTURE));
    let across = edges(([0.6975, -0.6625], TAB_APERTURE));
    let down = edges(([-0.2075, 0.6625], TAB_APERTURE));
    let lead = edges(([1.55, -0.975], LEAD_APERTURE));
    for (one, other) in [(first, across), (first, down), (across, lead)] {
        assert!((gap(one, other) - 0.2).abs() < TOL, "stencil web");
    }
    for (index, one) in paste.iter().enumerate() {
        for other in paste.iter().skip(index + 1) {
            let web = gap(pad_edges(one), pad_edges(other));
            assert!(web >= 0.2 - TOL, "stencil web {web}");
        }
    }
    Ok(())
}

#[test]
fn dnh0008a_prints_76_percent_of_the_source_opening() -> Result<(), String> {
    let (pads, text) = load()?;
    let block = source_mask(&text)?;
    let points = outline(block)?;
    let [width] = numbers::<1>(block, "width")?;
    let (mut doubled, mut perimeter) = (0.0_f64, 0.0_f64);
    for (from, to) in points.iter().zip(points.iter().cycle().skip(1)) {
        doubled += from[0].mul_add(to[1], -(to[0] * from[1]));
        perimeter += (to[0] - from[0]).hypot(to[1] - from[1]);
    }
    // Moving a right-angled outline out by h adds perimeter * h + 4 * h^2,
    // with h half the line width. Corner rounding is ignored here and in the
    // apertures.
    let grown = (width / 2.0).mul_add(perimeter, doubled.abs() / 2.0);
    let opening = width.mul_add(width, grown);
    // The same area as a 1.775 x 2.45 mm tab and four 0.635 x 0.3 mm fingers.
    let rectangles = 1.775_f64.mul_add(2.45, 4.0 * 0.635 * 0.3);
    assert!((opening - rectangles).abs() < TOL, "mask area {opening}");

    let printed: f64 = layer_pads(&pads, "F.Paste")
        .iter()
        .filter(|pad| pad.position_mm[0] > -1.0)
        .map(|pad| pad.size_mm[0] * pad.size_mm[1])
        .sum();
    let percent = 100.0 * printed / opening;
    assert!((percent - 76.0).abs() < 0.5, "printed coverage {percent}");
    Ok(())
}

#[test]
fn dnh0008a_keeps_corner_radii_and_courtyard() -> Result<(), String> {
    let (pads, text) = load()?;
    assert!(!text.contains("(solder_"), "mask or paste override");
    let mut rounded = 0;
    for block in text.split("(pad ").skip(1) {
        if !block.contains("smd roundrect") {
            continue;
        }
        let [width, height] = numbers::<2>(block, "size")?;
        let [ratio] = numbers::<1>(block, "roundrect_rratio")?;
        let radius = ratio * width.min(height);
        let wanted = if block.contains("\"F.Cu\"") {
            0.1
        } else {
            0.05
        };
        assert!((radius - wanted).abs() < TOL, "corner radius {radius}");
        rounded += 1;
    }
    assert_eq!(rounded, 17);

    let courtyards: Vec<_> = text
        .split("(fp_")
        .skip(1)
        .filter(|block| block.contains("(layer \"F.CrtYd\")"))
        .collect();
    let [block] = courtyards.as_slice() else {
        return Err(format!("{} courtyard graphics", courtyards.len()));
    };
    assert!(block.starts_with("rect"), "courtyard must be a rectangle");
    assert!(near(numbers::<2>(block, "start")?, [-2.15, -2.0]));
    assert!(near(numbers::<2>(block, "end")?, [2.15, 2.0]));

    // At least 0.25 mm around the copper and the 3.3 mm square package.
    let clear = inset([-2.15, -2.0, 2.15, 2.0], 0.25);
    assert!(inside([-1.65, -1.65, 1.65, 1.65], clear), "body courtyard");
    for pad in layer_pads(&pads, "F.Cu") {
        assert!(
            inside(pad_edges(pad), clear),
            "pad {} courtyard",
            pad.number
        );
    }
    Ok(())
}
