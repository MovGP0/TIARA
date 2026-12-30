use super::super::{Asset, Path, files};
use super::avalanche::covers_window;
use super::powerpak::{DRAIN, LEAD, STENCIL, close, on_layers};
use tiara_parts::Pad;

const TOL: f64 = 1e-6;

fn with_pads(name: &str, check: impl FnOnce(&[Pad])) -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/TIARA.pretty");
    let items = files::load(&dir.join(format!("{name}.kicad_mod")), None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing footprint")?.asset else {
        panic!("{name}")
    };
    for pad in &model.pads {
        // Position and size describe the copper only without these modifiers.
        assert!(
            !pad.has_shape_overrides
                && pad.copper_faces.is_empty()
                && close(pad.offset_mm, [0.0; 2])
                && pad.angle.abs() < TOL,
            "{name} pad {:?} is not a plain pad",
            pad.number
        );
    }
    check(&model.pads);
    Ok(())
}

fn only<'a>(pads: &'a [Pad], number: &str) -> &'a Pad {
    let mut found = pads.iter().filter(|pad| pad.number == number);
    match (found.next(), found.next()) {
        (Some(pad), None) => pad,
        _ => panic!("pad {number} must occur once"),
    }
}

// Edge-to-edge distance along one axis, negative when the spans overlap.
fn gap(a: &Pad, b: &Pad, axis: usize) -> f64 {
    (a.position_mm[axis] - b.position_mm[axis]).abs()
        - f64::midpoint(a.size_mm[axis], b.size_mm[axis])
}

fn both_faces(pad: &Pad, kind: &str) -> bool {
    let has = |side: &str| pad.layers.iter().any(|l| *l == format!("{side}.{kind}"));
    has("*") || (has("F") && has("B"))
}

struct Through {
    name: &'static str,
    max_lead: [f64; 2],
    copper: [f64; 2],
    // Number, role and x. All leads lie on y = 0.
    leads: &'static [(&'static str, &'static str, f64)],
    gaps: &'static [f64],
}

#[test]
fn wolfspeed_through_hole_pads_fit_the_largest_lead() -> Result<(), String> {
    for case in [
        Through {
            name: "Wolfspeed_TO-247-3_Vertical",
            max_lead: [1.33, 0.74],
            copper: [2.5, 4.5],
            leads: &[
                ("1", "gate", 0.0),
                ("2", "drain", 5.44),
                ("3", "source", 10.88),
            ],
            gaps: &[2.94, 2.94],
        },
        Through {
            name: "Wolfspeed_TO-247-4_Vertical",
            max_lead: [1.33, 0.68],
            copper: [2.2, 4.0],
            leads: &[
                ("1", "drain", 0.0),
                ("2", "source", 5.08),
                ("3", "driver source", 7.62),
                ("4", "gate", 10.16),
            ],
            gaps: &[2.88, 0.34, 0.34],
        },
    ] {
        let name = case.name;
        with_pads(name, |pads| {
            assert_eq!(pads.len(), case.leads.len(), "{name}");
            for &(number, role, x) in case.leads {
                let pad = only(pads, number);
                assert!(close(pad.position_mm, [x, 0.0]), "{name} {role}");
                assert!(close(pad.size_mm, case.copper), "{name} {role}");
                assert!(
                    both_faces(pad, "Cu") && both_faces(pad, "Mask"),
                    "{name} {role}"
                );
                assert!(
                    !pad.layers.iter().any(|l| l.ends_with("Paste")),
                    "{name} {role}"
                );
                let drill = pad
                    .drill_mm
                    .unwrap_or_else(|| panic!("{name} {role} drill"));
                assert!(close(drill, [1.8; 2]), "{name} {role}");
                let [width, thickness] = case.max_lead;
                assert!(
                    drill[0] > width.hypot(thickness),
                    "{name} {role} lead diagonal"
                );
                // Pad 1 alone has the square outline.
                assert_eq!(pad.kind, "thru_hole", "{name} {role}");
                assert_eq!(
                    pad.shape,
                    if number == "1" { "rect" } else { "oval" },
                    "{name} {role}"
                );
            }
            for (pair, expected) in case.leads.windows(2).zip(case.gaps) {
                let actual = gap(only(pads, pair[0].0), only(pads, pair[1].0), 0);
                assert!((actual - expected).abs() < TOL, "{name} gap {actual}");
            }
        })?;
    }
    Ok(())
}

struct Surface {
    name: &'static str,
    lead_x: f64,
    lead_size: [f64; 2],
    // Number, role and y.
    leads: &'static [(&'static str, &'static str, f64)],
    lead_gap: f64,
    tab: (&'static str, [f64; 2], [f64; 2]),
    tab_gap: f64,
    columns: &'static [f64],
    rows: &'static [f64],
    window: [f64; 2],
    // Paste area over tab copper area.
    coverage: f64,
}

#[test]
fn wolfspeed_and_st_surface_lands_keep_leads_tab_and_stencil() -> Result<(), String> {
    for case in [
        Surface {
            name: "Wolfspeed_TO-263-7_J_TabPin8",
            lead_x: -9.1125,
            lead_size: [3.4, 0.9],
            leads: &[
                ("1", "gate", -3.81),
                ("2", "driver source", -2.54),
                ("3", "source", -1.27),
                ("4", "source", 0.0),
                ("5", "source", 1.27),
                ("6", "source", 2.54),
                ("7", "source", 3.81),
            ],
            lead_gap: 0.37,
            tab: ("8", [2.8465, 0.0], [6.538, 10.48]),
            tab_gap: 6.99,
            columns: &[1.3465, 4.3465],
            rows: &[-2.3, 0.0, 2.3],
            window: [2.6, 1.9],
            coverage: 0.4326,
        },
        Surface {
            name: "ST_PowerFLAT_HV-5_8x8mm_TypeA",
            lead_x: -3.875,
            lead_size: [1.05, 1.3],
            leads: &[
                ("1", "gate", -3.0),
                ("2", "driver source", -1.0),
                ("3", "source", 1.0),
                ("4", "source", 3.0),
            ],
            lead_gap: 0.7,
            tab: ("5", [1.625, 0.0], [4.75, 7.6]),
            tab_gap: 2.6,
            columns: &[0.025, 1.425, 2.825],
            rows: &[-2.7, -0.9, 0.9, 2.7],
            window: [1.15, 1.5],
            coverage: 0.5734,
        },
    ] {
        let name = case.name;
        with_pads(name, |pads| check_surface(&case, pads))?;
    }
    Ok(())
}

fn check_surface(case: &Surface, pads: &[Pad]) {
    let name = case.name;
    for pad in pads {
        assert_eq!(pad.kind, "smd", "{name}");
        assert_eq!(pad.shape, "rect", "{name}");
        assert!(pad.drill_mm.is_none(), "{name}");
    }
    let (number, at, size) = case.tab;
    let tab = only(pads, number);
    assert!(
        close(tab.position_mm, at) && close(tab.size_mm, size),
        "{name} tab"
    );
    assert!(on_layers(tab, DRAIN), "{name} tab layers");
    for &(number, role, y) in case.leads {
        let pad = only(pads, number);
        assert!(
            close(pad.position_mm, [case.lead_x, y]),
            "{name} {number} {role}"
        );
        assert!(close(pad.size_mm, case.lead_size), "{name} {number} {role}");
        assert!(on_layers(pad, LEAD), "{name} {number} {role}");
        assert!(
            (gap(pad, tab, 0) - case.tab_gap).abs() < TOL,
            "{name} {number} tab gap"
        );
    }
    for pair in case.leads.windows(2) {
        let actual = gap(only(pads, pair[0].0), only(pads, pair[1].0), 1);
        assert!(
            (actual - case.lead_gap).abs() < TOL,
            "{name} lead gap {actual}"
        );
    }
    let paste: Vec<_> = pads.iter().filter(|pad| pad.number.is_empty()).collect();
    assert_eq!(paste.len(), case.columns.len() * case.rows.len(), "{name}");
    assert_eq!(pads.len(), case.leads.len() + 1 + paste.len(), "{name}");
    for &x in case.columns {
        for &y in case.rows {
            let count = paste
                .iter()
                .filter(|pad| close(pad.position_mm, [x, y]))
                .count();
            assert_eq!(count, 1, "{name} window at {x},{y}");
        }
    }
    let mut area = 0.0;
    for window in paste {
        assert!(
            close(window.size_mm, case.window) && on_layers(window, STENCIL),
            "{name}"
        );
        for layer in ["F.Cu", "F.Mask"] {
            assert!(
                covers_window(pads, window, layer, false),
                "{name} outside {layer}"
            );
        }
        area += window.size_mm.iter().product::<f64>();
    }
    let coverage = area / tab.size_mm.iter().product::<f64>();
    assert!(
        (coverage - case.coverage).abs() < 1e-4,
        "{name} coverage {coverage}"
    );
}
