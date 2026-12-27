use super::{Asset, Fixture, Item, cern::find, files, wiring::verify_wired_styles};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Geometry};

fn isolators() -> Result<Vec<Item>, String> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Isolator.kicad_sym");
    files::load(&path, None)
}

fn check_channels(body: &Drawing, reverse_a: bool) {
    assert_eq!(body.pins.len(), 8);
    let graphics = &body.artwork.graphics;
    assert!(
        graphics
            .iter()
            .any(|g| matches!(&g.geometry,Geometry::Text { label } if label.value=="X//Y"))
    );
    let pad = |number: &str| {
        body.pins
            .iter()
            .find(|pin| pin.number == number)
            .unwrap_or_else(|| panic!("missing pad {number}"))
    };
    for (number, name) in [("1", "VDD1"), ("4", "GND1"), ("5", "GND2"), ("8", "VDD2")] {
        assert_eq!(pad(number).name, name);
        assert_eq!(pad(number).electrical, "power_in");
    }
    for (input, output, channel, y, sign) in [
        if reverse_a {
            ("7", "2", "A", 2_540_000, -1)
        } else {
            ("2", "7", "A", 2_540_000, 1)
        },
        ("3", "6", "B", -2_540_000, 1),
    ] {
        let source = pad(input);
        let sink = pad(output);
        assert_eq!(source.electrical, "input");
        assert_eq!(sink.electrical, "output");
        assert_eq!(source.name, format!("VI{channel}"));
        assert_eq!(sink.name, format!("VO{channel}"));
        assert_eq!(source.position_nm, [-12_700_000 * sign, y]);
        assert_eq!(sink.position_nm, [12_700_000 * sign, y]);
        let head = [
            [508_000 * sign, y + 635_000],
            [1_270_000 * sign, y],
            [508_000 * sign, y - 635_000],
        ];
        assert!(
            graphics.iter().any(
                |g| matches!(&g.geometry,Geometry::Polyline{points} if points.as_slice()==head)
            )
        );
    }
}

#[test]
fn isolated_level_converters_keep_independent_channels_and_supplies() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("isolator.tsm");
    let items = isolators()?;
    for (reverse_a, parts) in [
        (
            false,
            &[
                "ADuM1200AR",
                "ADuM1200BR",
                "ADuM1200CR",
                "ADuM1200WS",
                "ADuM1200WT",
                "ADuM1200WU",
                "ADuM120N",
                "π120U30",
                "π120U31",
            ][..],
        ),
        (
            true,
            &[
                "ADuM1201AR",
                "ADuM1201BR",
                "ADuM1201CR",
                "ADuM1201WS",
                "ADuM1201WT",
                "ADuM1201WU",
                "ADuM121N",
                "ADuM1281",
            ][..],
        ),
    ] {
        for name in parts {
            let item = find(&items, name)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(item.name.clone());
            };
            if name.starts_with("ADuM120") || name.starts_with("ADuM121") {
                let direction = if reverse_a {
                    "one channel in each direction"
                } else {
                    "two channels from side 1 to side 2"
                };
                assert!(symbol.field("Description").contains(direction), "{name}");
            }
            check_channels(&verify_wired_styles(item, 1, &saved)?, reverse_a);
        }
    }
    Ok(())
}

#[test]
fn single_channel_optocouplers_keep_nc_and_split_darlington_pads() -> Result<(), String> {
    let items = isolators()?;
    for name in [
        "HCPL-261A",
        "HCPL-261N",
        "6N137",
        "VO2601",
        "VO2611",
        "6N138",
        "6N139",
    ] {
        let Asset::Symbol(symbol) = &find(&items, name)?.asset else {
            return Err(name.into());
        };
        let check = |number: &str, label: &str, role: &str| {
            let pin = symbol
                .pins
                .iter()
                .find(|p| p.number == number)
                .unwrap_or_else(|| panic!("{name} pad {number}"));
            assert_eq!(pin.name, label, "{name} pad {number}");
            assert_eq!(pin.electrical, role, "{name} pad {number}");
        };
        check("1", "NC", "no_connect");
        check("2", "A", "passive");
        check("3", "C", "passive");
        check("4", "NC", "no_connect");
        check("5", "GND", "power_in");
        check("6", "VO", "open_collector");
        if matches!(name, "6N138" | "6N139") {
            check("7", "VB", "passive");
        } else {
            check("7", "EN", "input");
        }
        check("8", "VCC", "power_in");
    }
    Ok(())
}
