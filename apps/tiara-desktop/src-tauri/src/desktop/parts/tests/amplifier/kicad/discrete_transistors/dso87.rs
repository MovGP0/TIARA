use super::super::{Asset, Path, files};
use super::powerpak::close;
use tiara_parts::Pad;

const NAME: &str = "Infineon_PG-DSO-20-87_CW";
const SYMBOL: &str = "IGOT60R070D1";
const LAYERS: [&str; 3] = ["F.Cu", "F.Mask", "F.Paste"];
const PITCH: f64 = 1.27;
const COLUMN_X: f64 = 6.865;
const LAND: [f64; 2] = [1.83, 0.68];
// Half the width and height of the 11 x 15.9 mm body.
const BODY: [f64; 2] = [5.5, 7.95];

// The loaded pads and the raw text with its whitespace collapsed.
fn load() -> Result<(Vec<Pad>, String), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{NAME}.kicad_mod"));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing footprint")?.asset else {
        return Err(format!("{NAME} is not a footprint"));
    };
    let text = std::fs::read_to_string(&path).map_err(|error| format!("{NAME}: {error}"))?;
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok((model.pads.clone(), compact))
}

fn find<'a>(pads: &'a [Pad], number: &str) -> Result<&'a Pad, String> {
    pads.iter()
        .find(|pad| pad.number == number)
        .ok_or_else(|| format!("missing pad {number}"))
}

// Pads 1 to 20 by number, whatever their order in the file.
fn in_pin_order(pads: &[Pad]) -> Result<Vec<&Pad>, String> {
    (1_u8..=20)
        .map(|pin| find(pads, &pin.to_string()))
        .collect()
}

fn near(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-6
}

// Pins 1-10 run down the right column and 11-20 up the left. Y grows downwards.
fn expected_position(pin: u8) -> [f64; 2] {
    let number = f64::from(pin);
    if pin <= 10 {
        [COLUMN_X, (number - 5.5) * PITCH]
    } else {
        [-COLUMN_X, (15.5 - number) * PITCH]
    }
}

fn distance(pad: &Pad, point: [f64; 2]) -> f64 {
    (pad.position_mm[0] - point[0]).hypot(pad.position_mm[1] - point[1])
}

// Every parenthesised form that starts with `head`, up to its closing bracket.
fn forms<'a>(text: &'a str, head: &str) -> Vec<&'a str> {
    text.match_indices(head)
        .filter_map(|(start, _)| {
            let rest = &text[start..];
            let mut depth = 0_i32;
            rest.char_indices().find_map(|(index, letter)| {
                match letter {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                (depth == 0).then(|| &rest[..=index])
            })
        })
        .collect()
}

// The coordinates of every `head` form, such as "(xy 1 2)".
fn points(text: &str, head: &str) -> Result<Vec<[f64; 2]>, String> {
    let mut found = Vec::new();
    for form in forms(text, head) {
        let numbers = form
            .trim_start_matches(head)
            .trim_end_matches(')')
            .split_whitespace()
            .map(str::parse::<f64>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("{form}: {error}"))?;
        let [x, y] = numbers[..] else {
            return Err(format!("{form} is not a point"));
        };
        found.push([x, y]);
    }
    Ok(found)
}

#[test]
fn dso87_keeps_the_specified_lands() -> Result<(), String> {
    let (pads, _) = load()?;
    assert_eq!(pads.len(), 20);
    for pin in 1_u8..=20 {
        let pad = find(&pads, &pin.to_string())?;
        assert!(
            close(pad.position_mm, expected_position(pin)),
            "pad {pin} position"
        );
        assert!(close(pad.size_mm, LAND), "pad {pin} size");
        assert!(pad.kind == "smd" && pad.shape == "rect", "pad {pin} type");
        assert!(!pad.has_shape_overrides, "pad {pin} shape override");
        // A quarter turn would swap the land's length and width.
        assert!(
            pad.angle.abs() < 1e-6 && close(pad.offset_mm, [0.0; 2]),
            "pad {pin} orientation"
        );
    }
    Ok(())
}

#[test]
fn dso87_keeps_pitch_gaps_and_row_alignment() -> Result<(), String> {
    let (pads, _) = load()?;
    let ordered = in_pin_order(&pads)?;
    let (right, left) = ordered.split_at(10);

    for (column, step) in [(right, PITCH), (left, -PITCH)] {
        for (here, next) in column.iter().zip(column.iter().skip(1)) {
            let label = format!("pins {}-{}", here.number, next.number);
            let across = next.position_mm[0] - here.position_mm[0];
            let along = next.position_mm[1] - here.position_mm[1];
            assert!(near(across, 0.0), "{label} column");
            assert!(near(along, step), "{label} pitch {along}");

            // Copper gap: 1.27 - 0.68.
            let gap = along.abs() - f64::midpoint(here.size_mm[1], next.size_mm[1]);
            assert!(near(gap, 0.59), "{label} gap {gap}");
        }
    }

    // Pins n and 21 - n face each other across the body.
    for (one, other) in right.iter().zip(left.iter().rev()) {
        let label = format!("pins {} and {}", one.number, other.number);
        let span = one.position_mm[0] - other.position_mm[0];
        assert!(
            near(one.position_mm[1], other.position_mm[1]),
            "{label} row"
        );
        assert!(near(span, 13.73), "{label} span {span}");
    }
    Ok(())
}

#[test]
fn dso87_numbers_pins_clockwise_from_the_top_right() -> Result<(), String> {
    let (pads, _) = load()?;
    let ring = in_pin_order(&pads)?
        .iter()
        .map(|pad| pad.position_mm)
        .collect::<Vec<_>>();

    // With Y downwards, a positive cross product is a clockwise step as seen
    // from above. A mirrored or counterclockwise footprint gives negative ones.
    let mut doubled_area = 0.0;
    for (here, next) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let cross = here[0].mul_add(next[1], -(here[1] * next[0]));
        assert!(cross > 0.0, "{here:?} to {next:?} is not clockwise");
        doubled_area += cross;
    }

    // One turn round the pad centres encloses their rectangle exactly once.
    let width = 2.0 * COLUMN_X;
    let height = 9.0 * PITCH;
    assert!(
        near(doubled_area, 2.0 * width * height),
        "doubled area {doubled_area}"
    );

    // The direction alone would also allow a half-turned footprint.
    let one = find(&pads, "1")?.position_mm;
    assert!(one[0] > 0.0 && one[1] < 0.0, "pin 1 is top right");
    Ok(())
}

#[test]
fn dso87_has_front_copper_mask_and_paste_on_every_lead() -> Result<(), String> {
    let (pads, text) = load()?;
    for pad in &pads {
        let mut layers = pad.layers.iter().map(String::as_str).collect::<Vec<_>>();
        layers.sort_unstable();
        assert_eq!(layers, LAYERS, "pad {} layers", pad.number);
    }
    // Mask and paste follow the copper unless the board sets its own margins.
    assert!(!text.contains("(solder_"), "mask or paste override");
    Ok(())
}

#[test]
fn dso87_has_no_paddle_under_the_body() -> Result<(), String> {
    let (pads, text) = load()?;
    // The heatslug is on top of the package, so no land reaches the body.
    for pad in &pads {
        let half = pad.size_mm[0] / 2.0;
        let inner = pad.position_mm[0].abs() - half;
        assert!(inner > BODY[0], "pad {} is under the body", pad.number);
        assert!(near(inner, 5.95), "pad {} inner edge", pad.number);
    }

    // The raw file has no further pads, copper graphics or paste apertures.
    assert_eq!(text.matches("(pad ").count(), 20, "pad count");
    for layer in LAYERS {
        // The footprint's own layer entry is one more use of F.Cu.
        let expected = if layer == "F.Cu" { 21 } else { 20 };
        let quoted = format!("\"{layer}\"");
        assert_eq!(text.matches(&quoted).count(), expected, "{layer} uses");
    }
    for absent in ["\"B.", "\"*.", "\"F&B.", "(zone "] {
        assert!(!text.contains(absent), "unexpected {absent}");
    }
    Ok(())
}

#[test]
fn dso87_silkscreen_arrow_points_at_pin_1() -> Result<(), String> {
    let (pads, text) = load()?;
    let arrows = forms(&text, "(fp_poly ")
        .into_iter()
        .filter(|form| form.contains("(layer \"F.SilkS\")"))
        .collect::<Vec<_>>();
    assert_eq!(arrows.len(), 1, "silkscreen arrows");
    let arrow = arrows.first().ok_or("missing silkscreen arrow")?;
    assert!(arrow.contains("(fill yes)"), "arrow is not filled");

    // The tip is the lowest vertex, between the ends of the base.
    let vertices = points(arrow, "(xy ")?;
    let tip = vertices
        .iter()
        .copied()
        .max_by(|one, other| one[1].total_cmp(&other[1]))
        .ok_or("arrow has no vertices")?;
    assert!(
        vertices
            .iter()
            .all(|vertex| vertex[1] < tip[1] - 0.1 || close(*vertex, tip)),
        "arrow has no single tip"
    );
    assert!(
        vertices.iter().any(|vertex| vertex[0] < tip[0])
            && vertices.iter().any(|vertex| vertex[0] > tip[0]),
        "arrow has no base"
    );

    let nearest = pads
        .iter()
        .min_by(|one, other| distance(one, tip).total_cmp(&distance(other, tip)))
        .ok_or("no pads")?;
    assert_eq!(nearest.number, "1", "pad nearest the arrow");

    // The arrow stands above the land, within its length, and clears it.
    let half = [nearest.size_mm[0] / 2.0, nearest.size_mm[1] / 2.0];
    let top = nearest.position_mm[1] - half[1];
    assert!(top - tip[1] > 0.2, "arrow is too close to pad 1");
    assert!(
        vertices
            .iter()
            .all(|vertex| (vertex[0] - nearest.position_mm[0]).abs() < half[0]),
        "arrow is not above pad 1"
    );
    Ok(())
}

#[test]
fn dso87_fabrication_outline_is_chamfered_only_at_pin_1() -> Result<(), String> {
    let (_, text) = load()?;
    let mut ends = Vec::new();
    let mut chamfers = Vec::new();
    for line in forms(&text, "(fp_line ") {
        if !line.contains("(layer \"F.Fab\")") {
            continue;
        }
        let start = *points(line, "(start ")?.first().ok_or("missing start")?;
        let end = *points(line, "(end ")?.first().ok_or("missing end")?;
        if !near(start[0], end[0]) && !near(start[1], end[1]) {
            chamfers.push([start, end]);
        }
        ends.extend([start, end]);
    }

    // Three corners of the body are square. The one by pin 1 is cut off.
    let [x, y] = BODY;
    for (corner, square) in [
        ([x, -y], false),
        ([x, y], true),
        ([-x, y], true),
        ([-x, -y], true),
    ] {
        let present = ends.iter().any(|end| close(*end, corner));
        assert_eq!(present, square, "corner {corner:?}");
    }

    // The cut takes 1 mm off both edges, whichever way the line is drawn.
    assert_eq!(chamfers.len(), 1, "chamfer count");
    let chamfer = chamfers.first().ok_or("missing chamfer")?;
    for expected in [[x - 1.0, -y], [x, 1.0 - y]] {
        assert!(
            chamfer.iter().any(|end| close(*end, expected)),
            "chamfer end {expected:?}"
        );
    }
    Ok(())
}

#[test]
fn dso87_is_assigned_only_to_igot60r070d1() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let footprint = format!("TIARA:{NAME}");

    let mut symbols = items.iter().filter_map(|item| match &item.asset {
        Asset::Symbol(symbol) if item.name == SYMBOL => Some(symbol),
        _ => None,
    });
    let component = symbols
        .next()
        .ok_or_else(|| format!("{SYMBOL} is missing"))?;
    assert!(symbols.next().is_none(), "{SYMBOL} appears twice");
    assert_eq!(component.field("Value"), SYMBOL);
    assert_eq!(component.field("Footprint"), footprint.as_str());
    assert_eq!(
        component.field("ki_fp_filters"),
        "Infineon*DSO*20*87*CW*",
        "{SYMBOL} footprint filter"
    );

    // On any other part the clockwise numbering would swap the two columns.
    let users = items
        .iter()
        .filter(|item| match &item.asset {
            Asset::Symbol(symbol) => symbol.field("Footprint") == footprint.as_str(),
            _ => false,
        })
        .map(|item| item.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(users, [SYMBOL], "symbols using {footprint}");
    Ok(())
}
