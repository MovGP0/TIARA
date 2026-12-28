//! Physical lead tables for the Murata `BAC05SxxDC` and Hahn HS 400xx
//! footprints. Each table copies its manufacturer's bottom view (leads
//! towards the viewer, x right, y down). The expected top-view centres are
//! derived from that view by reflection.

use std::path::Path;

use super::*;

const TOLERANCE: f64 = 1e-6;

/// Pad number, bottom-view centre in millimetres, `KiCad` pad shape and copper width.
type Lead = (&'static str, [f64; 2], &'static str, f64);

struct Module {
    stem: &'static str,
    name: &'static str,
    top_view: fn([f64; 2]) -> [f64; 2],
    drill: f64,
    leads: &'static [Lead],
}

const MURATA_BAC05: Module = Module {
    stem: "Converter_ACDC_Murata_BAC05SxxDC_THT_Rev2",
    name: "Murata BAC05SxxDC",
    // The label-side view reverses the vertical axis about pad 1.
    top_view: |[x, y]| [x, -y],
    // C01 p9: holes 1.00 mm.
    drill: 1.0,
    // C01 p9 underside: 1 lower left, 2 5.08 above it. The right row is
    // 20.32 across with 3 uppermost and 4 and 5 each 10.16 lower, so 5 is
    // level with 1 over the 20.32 board layout span.
    leads: &[
        ("1", [0.0, 0.0], "roundrect", 1.6),
        ("2", [0.0, -5.08], "circle", 1.6),
        ("3", [20.32, -20.32], "circle", 2.0),
        ("4", [20.32, -10.16], "circle", 2.0),
        ("5", [20.32, 0.0], "circle", 2.0),
    ],
};

const HAHN_HS400: Module = Module {
    stem: "Converter_ACDC_Hahn_HS-400xx_THT_Rev2",
    name: "Hahn HS 400xx",
    // With the label upright, pad 5 is at the origin and pad 1 to its right.
    top_view: |[x, y]| [y, x],
    // Retain the KiCad drill for the 0.64 mm square pins.
    drill: 1.1,
    // HS ErP sheet, pins facing the viewer, x right, y down.
    leads: &[
        ("1", [0.0, 20.0], "rect", 2.5),
        ("5", [0.0, 0.0], "circle", 2.5),
        ("7", [20.0, 5.0], "circle", 2.5),
        ("9", [20.0, 15.0], "circle", 2.5),
    ],
};

fn check_module(module: &Module) -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{}.kicad_mod", module.stem));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items
        .first()
        .ok_or_else(|| format!("missing {}", module.name))?
        .asset
    else {
        return Err(format!("expected {} footprint", module.name));
    };
    let pads: Vec<_> = model
        .pads
        .iter()
        .filter(|pad| !pad.number.trim().is_empty())
        .collect();
    if pads.len() != module.leads.len() {
        return Err(format!(
            "{}: expected {} numbered pads, found {}",
            module.name,
            module.leads.len(),
            pads.len()
        ));
    }

    for &(number, bottom, shape, width) in module.leads {
        let mut found = pads.iter().filter(|pad| pad.number == number);
        let pad = found
            .next()
            .ok_or_else(|| format!("{}: missing pad {number}", module.name))?;
        if found.next().is_some() {
            return Err(format!("{}: pad {number} appears twice", module.name));
        }
        let drill = pad
            .drill_mm
            .ok_or_else(|| format!("{}: pad {number} missing drill", module.name))?;
        if !drill.iter().all(|d| (d - module.drill).abs() < TOLERANCE) {
            return Err(format!("{}: pad {number} has the wrong hole", module.name));
        }
        assert!(
            pad.size_mm.iter().all(|d| (d - width).abs() < TOLERANCE),
            "{} pad {number}",
            module.name
        );
        if pad.kind != "thru_hole" || pad.shape != shape {
            return Err(format!("{}: pad {number} has the wrong shape", module.name));
        }
        if !pad.layers.iter().any(|layer| layer == "*.Cu")
            || !pad.layers.iter().any(|layer| layer == "*.Mask")
            || !pad
                .layers
                .iter()
                .all(|layer| layer == "*.Cu" || layer == "*.Mask")
        {
            return Err(format!(
                "{}: pad {number} has unexpected layers",
                module.name
            ));
        }
        let expected = (module.top_view)(bottom);
        let actual = [pad.position_mm[0], pad.position_mm[1]];
        if (actual[0] - expected[0]).abs() > TOLERANCE
            || (actual[1] - expected[1]).abs() > TOLERANCE
        {
            return Err(format!(
                "{}: pad {number} at [{:.3}, {:.3}], expected [{:.3}, {:.3}]",
                module.name, actual[0], actual[1], expected[0], expected[1]
            ));
        }
    }
    Ok(())
}

#[test]
fn murata_bac05_leads_match_mirrored_bottom_view() -> Result<(), String> {
    check_module(&MURATA_BAC05)
}

#[test]
fn hahn_hs400_leads_match_mirrored_bottom_view() -> Result<(), String> {
    check_module(&HAHN_HS400)
}
