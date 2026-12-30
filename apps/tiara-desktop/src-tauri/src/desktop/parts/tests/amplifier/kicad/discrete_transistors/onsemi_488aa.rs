use super::super::{Asset, Path, files};
use super::powerpak::close;
use tiara_parts::Pad;

const NAME: &str = "ONSemi_SO-8FL_488AA";
const DRAIN_CENTRE: [f64; 2] = [0.745, 0.0];
const DRAIN_ANCHOR: [f64; 2] = [4.055, 4.56];

// Drain copper relative to the pad centre, in file order.
const DRAIN_OUTLINE: [[f64; 2]; 12] = [
    [-0.6975, -2.28],
    [2.5025, -2.28],
    [2.5025, -1.53],
    [1.905, -1.53],
    [1.905, 1.53],
    [2.5025, 1.53],
    [2.5025, 2.28],
    [-0.6975, 2.28],
    [-0.6975, 2.775],
    [-1.6025, 2.775],
    [-1.6025, -2.775],
    [-0.6975, -2.775],
];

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

fn drain_block(text: &str) -> Result<&str, String> {
    text.split("(pad ")
        .find(|block| block.starts_with(r#""5" "#))
        .ok_or_else(|| "missing drain pad".to_owned())
}

fn outline(block: &str) -> Result<Vec<[f64; 2]>, String> {
    let points = block.split("(xy ").skip(1).map(|tail| {
        let pair = tail.split_once(')').map_or(tail, |(pair, _)| pair);
        let mut values = pair.split(' ').map(str::parse::<f64>);
        match (values.next(), values.next(), values.next()) {
            (Some(Ok(x)), Some(Ok(y)), None) => Ok([x, y]),
            _ => Err(format!("invalid point {pair}")),
        }
    });
    points.collect()
}

#[test]
fn so_8fl_488aa_keeps_pad_positions_sizes_and_layers() -> Result<(), String> {
    let (pads, _) = load()?;
    assert_eq!(pads.len(), 5);
    for (number, position, size, shape) in [
        ("1", [-2.74725, -1.905], [1.0, 0.75], "roundrect"),
        ("2", [-2.74725, -0.635], [1.0, 0.75], "roundrect"),
        ("3", [-2.74725, 0.635], [1.0, 0.75], "roundrect"),
        ("4", [-2.74725, 1.905], [1.0, 0.75], "roundrect"),
        ("5", DRAIN_CENTRE, DRAIN_ANCHOR, "custom"),
    ] {
        let pad = pads.iter().find(|pad| pad.number == number);
        let pad = pad.ok_or_else(|| format!("missing pad {number}"))?;
        assert!(close(pad.position_mm, position), "pad {number} position");
        assert!(close(pad.size_mm, size), "pad {number} size");
        assert!(pad.kind == "smd" && pad.shape == shape, "pad {number} type");
        assert!(
            !pad.has_shape_overrides,
            "unexpected chamfer or padstack on {number}"
        );
        assert!(
            pad.angle.abs() < 1e-6 && close(pad.offset_mm, [0.0; 2]),
            "pad {number} orientation"
        );
        if shape == "roundrect" {
            assert!(
                matches!(pad.corner_radius_mm, Some(0.1875)),
                "pad {number} radius"
            );
        }
        let layers = ["F.Cu", "F.Mask", "F.Paste"];
        assert!(pad.layers.len() == layers.len(), "pad {number} layers");
        for layer in layers {
            assert!(
                pad.layers.iter().any(|found| found == layer),
                "pad {number} {layer}"
            );
        }
    }
    Ok(())
}

#[test]
fn so_8fl_488aa_keeps_the_drain_polygon_and_inherits_zone_connection() -> Result<(), String> {
    let (_, text) = load()?;
    let block = drain_block(&text)?;
    assert_eq!(block.matches("(gr_").count(), 1, "one drain primitive");
    assert!(block.contains("(gr_poly ") && block.contains("(width 0) (fill yes)"));
    assert!(block.contains("(clearance outline)") && block.contains("(anchor rect)"));
    let points = outline(block)?;
    assert_eq!(points.len(), DRAIN_OUTLINE.len());
    assert!(
        points
            .iter()
            .zip(DRAIN_OUTLINE)
            .all(|(&point, expected)| close(point, expected))
    );

    // Copper is the union of the anchor rectangle and the polygon.
    let half = DRAIN_ANCHOR.map(|side| side / 2.0);
    let (mut low, mut high) = (half.map(|side| -side), half);
    for [x, y] in points {
        low = [low[0].min(x), low[1].min(y)];
        high = [high[0].max(x), high[1].max(y)];
    }
    let place = |[x, y]: [f64; 2]| [x + DRAIN_CENTRE[0], y + DRAIN_CENTRE[1]];
    assert!(close(place(low), [-1.2825, -2.775]), "drain lower extent");
    assert!(close(place(high), [3.2475, 2.775]), "drain upper extent");

    // Neither footprint nor pad overrides the connection chosen by the zone.
    assert!(!text.contains("(zone_connect"), "{NAME} zone override");
    Ok(())
}
