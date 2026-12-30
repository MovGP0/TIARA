use super::super::{Asset, Path, files};
use super::powerpak::close;
use tiara_parts::Pad;

const NAME: &str = "ONSemi_CP4_2.9x1.5mm_P1.9mm";
const SYMBOL: &str = "3SK263";
const LAYERS: [&str; 3] = ["F.Cu", "F.Mask", "F.Paste"];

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

fn near(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-6
}

// Lowest and highest Y of a pad; Y grows downwards.
fn span_y(pad: &Pad) -> [f64; 2] {
    let half = pad.size_mm[1] / 2.0;
    [pad.position_mm[1] - half, pad.position_mm[1] + half]
}

#[test]
fn cp4_keeps_pad_positions_sizes_and_shapes() -> Result<(), String> {
    let (pads, _) = load()?;
    assert_eq!(pads.len(), 4);
    for (number, position, size) in [
        ("1", [-1.2, -0.95], [1.0, 0.8]),
        ("2", [-1.2, 0.85], [1.0, 1.2]),
        ("3", [1.2, 0.95], [1.0, 0.8]),
        ("4", [1.2, -0.95], [1.0, 0.8]),
    ] {
        let pad = find(&pads, number)?;
        assert!(close(pad.position_mm, position), "pad {number} position");
        assert!(close(pad.size_mm, size), "pad {number} size");
        assert!(
            pad.kind == "smd" && pad.shape == "rect",
            "pad {number} type"
        );
        assert!(!pad.has_shape_overrides, "pad {number} shape override");
        // A quarter turn would swap the wide lead's width and length.
        assert!(
            pad.angle.abs() < 1e-6 && close(pad.offset_mm, [0.0; 2]),
            "pad {number} orientation"
        );
    }
    Ok(())
}

#[test]
fn cp4_keeps_the_wide_lead_at_pin_2_and_unequal_pitches() -> Result<(), String> {
    let (pads, _) = load()?;
    let wide = pads
        .iter()
        .filter(|pad| pad.size_mm[1] > 1.0)
        .map(|pad| pad.number.as_str())
        .collect::<Vec<_>>();
    assert_eq!(wide, ["2"], "only pin 2 has the wide land");

    let (one, two) = (find(&pads, "1")?, find(&pads, "2")?);
    let (three, four) = (find(&pads, "3")?, find(&pads, "4")?);

    // Seen from above, pin 2 is at the lower left, below pin 1.
    assert!(two.position_mm[0] < 0.0 && two.position_mm[1] > 0.0);
    assert!(near(one.position_mm[0], two.position_mm[0]), "left column");
    assert!(
        near(three.position_mm[0], four.position_mm[0]),
        "right column"
    );

    let left_pitch = two.position_mm[1] - one.position_mm[1];
    let right_pitch = three.position_mm[1] - four.position_mm[1];
    let column_pitch = three.position_mm[0] - two.position_mm[0];
    assert!(near(left_pitch, 1.8), "pins 1-2 pitch {left_pitch}");
    assert!(near(right_pitch, 1.9), "pins 3-4 pitch {right_pitch}");
    assert!(near(column_pitch, 2.4), "column pitch {column_pitch}");

    // The wide land extends 0.1 mm past pin 3 outside and 0.3 mm inside.
    let ([wide_top, wide_bottom], [top, bottom]) = (span_y(two), span_y(three));
    assert!(near(wide_bottom - bottom, 0.1), "wide land outer edge");
    assert!(near(top - wide_top, 0.3), "wide land inner edge");

    // Copper gaps: 1.8 - (0.8 + 1.2) / 2 and 1.9 - 0.8.
    assert!(near(wide_top - span_y(one)[1], 0.8), "pins 1-2 gap");
    assert!(near(top - span_y(four)[1], 1.1), "pins 3-4 gap");
    Ok(())
}

#[test]
fn cp4_has_one_front_copper_and_paste_area_per_lead() -> Result<(), String> {
    let (pads, text) = load()?;
    for layer in LAYERS {
        let mut numbers = pads
            .iter()
            .filter(|pad| pad.layers.iter().any(|found| found == layer))
            .map(|pad| pad.number.as_str())
            .collect::<Vec<_>>();
        numbers.sort_unstable();
        assert_eq!(numbers, ["1", "2", "3", "4"], "{layer} pads");
    }
    for pad in &pads {
        assert_eq!(pad.layers.len(), LAYERS.len(), "pad {} layers", pad.number);
    }

    // The raw file has no further pads, copper graphics or paste apertures.
    assert_eq!(text.matches("(pad ").count(), 4, "pad count");
    for layer in LAYERS {
        // The footprint's own layer entry is one more use of F.Cu.
        let expected = if layer == "F.Cu" { 5 } else { 4 };
        let quoted = format!("\"{layer}\"");
        assert_eq!(text.matches(&quoted).count(), expected, "{layer} uses");
    }
    // Paste matches copper unless the board sets its own margin.
    assert!(!text.contains("(solder_paste_margin"), "paste override");
    Ok(())
}

#[test]
fn cp4_is_assigned_to_3sk263() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut symbols = items.iter().filter_map(|item| match &item.asset {
        Asset::Symbol(symbol) if item.name == SYMBOL => Some(symbol),
        _ => None,
    });
    let component = symbols
        .next()
        .ok_or_else(|| format!("{SYMBOL} is missing"))?;
    assert!(symbols.next().is_none(), "{SYMBOL} appears twice");

    let footprint = format!("TIARA:{NAME}");
    assert_eq!(component.field("Value"), SYMBOL);
    assert_eq!(component.field("Footprint"), footprint.as_str());
    assert_eq!(
        component.field("ki_fp_filters"),
        "ONSemi*CP4*",
        "{SYMBOL} footprint filter"
    );
    Ok(())
}
