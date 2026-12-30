use super::{Fixture, Geometry, check, find, library, verify_wired_styles};
use tiara_parts::drawing::Drawing;

// For these right-facing transistors the emitter arrow points outwards
// (right) on an NPN and towards the base (left) on a PNP.
fn check_polarity(body: &Drawing, npn: bool, model: &str) {
    let mut arrows = 0;
    for graphic in &body.artwork.graphics {
        let Geometry::Polyline { points } = &graphic.geometry else {
            continue;
        };
        if let [a, tip, b] = points.as_slice()
            && a[0] != tip[0]
            && tip[0] != b[0]
            && a[1] != tip[1]
            && tip[1] != b[1]
        {
            let direction = 2 * tip[0] - a[0] - b[0];
            assert_eq!(direction.signum(), if npn { 1 } else { -1 }, "{model}");
            arrows += 1;
        }
    }
    assert_eq!(arrows, 1, "{model}");
}

fn values(body: &Drawing) -> Vec<&str> {
    body.artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label }
                if label.value.ends_with('k') || label.value.ends_with('V') =>
            {
                Some(label.value.as_str())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn series_and_shunt_bias_resistors_match_the_transistor_polarity() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Transistors")?;
    for (model, npn, r1, r2) in [
        ("BCR135", true, "10k", "47k"),
        ("BCR185W", false, "10k", "47k"),
        ("BCR523", true, "1k", "10k"),
        ("MMUN2112LT1", false, "22k", "22k"),
        ("MMUN2211L", true, "10k", "10k"),
        ("MMUN2212LT1G", true, "22k", "22k"),
    ] {
        let body = verify_wired_styles(find(&items, model)?, 1, &f.0.join("biased.tsm"))?;
        assert_eq!(body.pins.len(), 3);
        check(&body, "1", "B", "input")?;
        check(&body, "2", "E", "passive")?;
        check(&body, "3", "C", "passive")?;
        check_polarity(&body, npn, model);
        assert_eq!(values(&body), [r1, r2], "{model}");
    }
    Ok(())
}

#[test]
fn dual_transistors_keep_each_independent_terminal_and_polarity() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Transistors")?;
    // Each triplet is base, collector, emitter in CERN unit order.
    for (model, units) in [
        (
            "DMMT3904W",
            [(true, ["2", "3", "4"]), (true, ["1", "6", "5"])],
        ),
        (
            "DMMT3906W",
            [(false, ["2", "3", "4"]), (false, ["1", "6", "5"])],
        ),
        (
            "MMDT2227",
            [(false, ["5", "3", "4"]), (true, ["2", "6", "1"])],
        ),
        (
            "ZXTC2045E6",
            [(false, ["5", "3", "4"]), (true, ["2", "1", "6"])],
        ),
    ] {
        let item = find(&items, model)?;
        for (unit, (npn, pads)) in (1..=2).zip(units) {
            let body = verify_wired_styles(item, unit, &f.0.join("dual.tsm"))?;
            assert_eq!(body.pins.len(), 3);
            for (pad, role) in pads.into_iter().zip(["B", "C", "E"]) {
                check(&body, pad, role, "passive")?;
            }
            check_polarity(&body, npn, model);
        }
    }
    Ok(())
}

#[test]
fn inductive_driver_has_a_ground_return_and_two_protection_diodes() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Transistors")?;
    let model = "MDC3105LT1G";
    let body = verify_wired_styles(find(&items, model)?, 1, &f.0.join("driver.tsm"))?;
    assert_eq!(body.pins.len(), 3);
    check(&body, "1", "IN", "input")?;
    check(&body, "2", "GND", "power_in")?;
    check(&body, "3", "OUT", "open_collector")?;
    check_polarity(&body, true, model);
    assert_eq!(values(&body), ["1k", "33k", "6.6V"]);
    let return_y = body.terminal("2").ok_or("ground")?.position_nm[1];
    let out_y = body.terminal("3").ok_or("output")?.position_nm[1];
    let mut diodes = 0;
    for g in &body.artwork.graphics {
        if let Geometry::Polyline { points } = &g.geometry
            && let [tip, a, b, end] = points.as_slice()
            && tip == end
            && a[1] == b[1]
        {
            assert_eq!(
                tip[1].cmp(&a[1]),
                out_y.cmp(&return_y),
                "anode should face the ground return"
            );
            diodes += 1;
        }
    }
    assert_eq!(diodes, 2);
    Ok(())
}
