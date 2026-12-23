use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, netlist, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

#[test]
fn bridge_styles_keep_distinct_ac_and_dc_nets_on_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("bridge.tsm");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Diode_Bridge.kicad_sym");
    let items = files::load(&path, None)?;
    let mut three_phase = 0;
    for item in &items {
        let name = item.name.as_str();
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
        let ac_pins = symbol.pins.len() - 2;
        assert!(matches!(ac_pins, 2 | 3), "{name}");
        three_phase += usize::from(ac_pins == 3);
        let mut original = None;
        for style in [1, 2] {
            let mut editor = crate::Editor::default();
            let entry = placement(item, 1, style)?;
            let state = editor.place_model(&entry, Point::new(50, 50))?;
            let part = &state.parts[0];
            let endpoints = part.pin_places();
            assert_eq!(endpoints.len(), symbol.pins.len(), "{name}");
            let mut probes = Vec::new();
            for (number, from) in endpoints {
                let pin = symbol
                    .pins
                    .iter()
                    .find(|p| p.number == number)
                    .ok_or("lost bridge pin")?;
                let (dx, dy) = match pin.angle {
                    0 => (-1, 0),
                    180 => (1, 0),
                    90 => (0, 1),
                    270 => (0, -1),
                    _ => return Err(format!("invalid bridge pin angle on {name}")),
                };
                let to = Point::new(from.x + dx, from.y + dy);
                editor.edit(crate::Edit::Wire { from, to })?;
                probes.push((number.to_owned(), to));
            }
            if let Some(first) = &original {
                assert_eq!(first, &probes, "{name}");
            } else {
                original = Some(probes.clone());
            }
            editor.save(&saved)?;
            let doc = tiara_core::macro_file::read(&saved)
                .map_err(|why| why.to_string())?
                .circuit;
            let body = library_symbol::embedded(&doc.parts()[0]).ok_or("lost bridge drawing")?;
            assert_eq!(body.style, style);
            assert_eq!(body.pins, symbol.pins, "{name}");
            for (pad, at) in probes {
                let net = netlist::net_at(&doc, at).ok_or("missing bridge net")?;
                assert_eq!(net.pins.len(), 1, "{name} pad {pad}");
                assert_eq!(net.pins[0].1, pad, "{name}");
            }
            if style == 2 {
                check_bridge(name, body);
            }
        }
    }
    assert_eq!((items.len(), three_phase), (214, 7));
    Ok(())
}

// Pad order is positive, negative, then AC from top to bottom.
// The two MB packages and the A/B suffixes have different pin assignments.
fn check_bridge(name: &str, body: &Drawing) {
    let x = 1_270_000;
    let locations: &[_] = if body.pins.len() == 4 {
        &[[6, 0], [-6, 0], [0, 6], [0, -6]]
    } else {
        &[[6, 8], [6, -8], [-8, 2], [-8, 0], [-8, -2]]
    };
    let mut order = String::new();
    for (&[a, b], role) in locations.iter().zip(["+", "-", "", "", ""]) {
        let Some(pin) = body.pins.iter().find(|p| p.position_nm == [a * x, b * x]) else {
            panic!("{name} lost bridge pin at {a}, {b}")
        };
        assert_eq!(pin.name, role, "{name}");
        order.push_str(&pin.number);
    }
    let mut tips = Vec::new();
    let mut dots = Vec::new();
    for g in &body.artwork.graphics {
        match &g.geometry {
            Geometry::Polyline { points } if points.len() == 4 && points[0] == points[3] => {
                tips.push(points[2]);
            }
            Geometry::Circle { center, .. } => dots.push(*center),
            _ => {}
        }
    }
    if body.pins.len() == 5 {
        assert_eq!(order, "15234", "{name}");
        tips.sort_unstable();
        assert_eq!(
            tips,
            [
                [-4 * x, -3 * x],
                [-4 * x, 5 * x],
                [0, -3 * x],
                [0, 5 * x],
                [4 * x, -3 * x],
                [4 * x, 5 * x]
            ],
            "{name}"
        );
        // Crossings between an AC lead and an unrelated leg must stay unconnected.
        dots.sort_unstable();
        assert_eq!(
            dots,
            [
                [-4 * x, 2 * x],
                [0, -8 * x],
                [0, 0],
                [0, 8 * x],
                [4 * x, -8 * x],
                [4 * x, -2 * x],
                [4 * x, 8 * x]
            ],
            "{name}"
        );
    } else {
        assert_eq!(tips, [[x, 0]], "{name}");
        let diamond = [
            [-4 * x, 0],
            [0, 4 * x],
            [4 * x, 0],
            [0, -4 * x],
            [-4 * x, 0],
        ];
        assert!(
            body.artwork.graphics.iter().any(|g| matches!(&g.geometry,
            Geometry::Polyline { points } if points.as_slice() == diamond)),
            "{name} lost bridge outline"
        );
        let expected = match name {
            "ABS2" | "B40C800DM" | "DF005S" | "MDB6S" => "1243",
            "B40C1500G" | "B40R" | "VS-KBPC1005" | "VS-KBPC6005" | "VS-KBPC8005" => "1342",
            "B40C2300-1500A" | "B40C5000-3x00A" => "4123",
            "B40C2300-1500B" => "3124",
            "GBU4A" | "KBU4A" => "1432",
            "MB2S" | "MB6S" => "3421",
            "MB8S" => "1234",
            "MBL104S" => "1423",
            "VBO40-08NO6" => "4312",
            _ => return,
        };
        assert_eq!(order, expected, "{name}");
    }
}
