mod interfaces;
mod optical_receivers;
mod optocouplers;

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
        check("3", "K", "passive");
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

// Independent package-order pin tables. Only orders with identical terminal
// names, directions, and output stages share a row.
const DIGITAL_ISOLATORS: &[(&[&str], &str)] = &[
    (
        &["ADuM1400xRW"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VID:i NC:n GND1:w \
        GND2:w VE2:i VOD:t VOC:t VOB:t VOA:t GND2:w VDD2:w",
    ),
    (
        &["ADuM1401xRW"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VOD:t VE1:i GND1:w \
        GND2:w VE2:i VID:i VOC:t VOB:t VOA:t GND2:w VDD2:w",
    ),
    (
        &["ADuM1402xRW"],
        "VDD1:w GND1:w VIA:i VIB:i VOC:t VOD:t VE1:i GND1:w \
        GND2:w VE2:i VID:i VIC:i VOB:t VOA:t GND2:w VDD2:w",
    ),
    (
        &["ADuM1410"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VID:i DISABLE:i GND1:w \
        GND2:w CTRL2:i VOD:o VOC:o VOB:o VOA:o GND2:w VDD2:w",
    ),
    (
        &["ADuM1411"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VOD:o CTRL1:i GND1:w \
        GND2:w CTRL2:i VID:i VOC:o VOB:o VOA:o GND2:w VDD2:w",
    ),
    (
        &["ADuM1412"],
        "VDD1:w GND1:w VIA:i VIB:i VOC:o VOD:o CTRL1:i GND1:w \
        GND2:w CTRL2:i VID:i VIC:i VOB:o VOA:o GND2:w VDD2:w",
    ),
    (
        &[
            "ISO7320C",
            "ISO7320FC",
            "ISO6720BD",
            "ISO6720FBD",
            "ISO7720D",
            "ISO7720DWV",
        ],
        "VCC1:w INA:i INB:i GND1:w GND2:w OUTB:o OUTA:o VCC2:w",
    ),
    (
        &[
            "ISO7321C",
            "ISO7321FC",
            "ISO6721BD",
            "ISO6721FBD",
            "ISO7721D",
            "ISO7721DWV",
        ],
        "VCC1:w OUTA:o INB:i GND1:w GND2:w OUTB:o INA:i VCC2:w",
    ),
    (
        &["ISO7330C", "ISO7330FC"],
        "VCC1:w GND1:w INA:i INB:i INC:i NC:n NC:n GND1:w \
        GND2:w EN:i NC:n OUTC:t OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO7331C", "ISO7331FC"],
        "VCC1:w GND1:w INA:i INB:i OUTC:t NC:n EN1:i GND1:w \
        GND2:w EN2:i NC:n INC:i OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO7340C", "ISO7340FC"],
        "VCC1:w GND1:w INA:i INB:i INC:i IND:i NC:n GND1:w \
        GND2:w EN:i OUTD:t OUTC:t OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO7341C", "ISO7341FC"],
        "VCC1:w GND1:w INA:i INB:i INC:i OUTD:t EN1:i GND1:w \
        GND2:w EN2:i IND:i OUTC:t OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO7342C", "ISO7342FC"],
        "VCC1:w GND1:w INA:i INB:i OUTC:t OUTD:t EN1:i GND1:w \
        GND2:w EN2:i IND:i INC:i OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO6721RBD", "ISO6721RFBD"],
        "VCC1:w INA:i OUTB:o GND1:w GND2:w INB:i OUTA:o VCC2:w",
    ),
    (
        &["ISO7760DBQ", "ISO7760DW", "ISO7760FDBQ", "ISO7760FDW"],
        "VCC1:w INA:i INB:i INC:i IND:i INE:i INF:i GND1:w \
        GND2:w OUTF:o OUTE:o OUTD:o OUTC:o OUTB:o OUTA:o VCC2:w",
    ),
    (
        &["ISO7761DBQ", "ISO7761DW", "ISO7761FDBQ", "ISO7761FDW"],
        "VCC1:w INA:i INB:i INC:i IND:i INE:i OUTF:o GND1:w \
        GND2:w INF:i OUTE:o OUTD:o OUTC:o OUTB:o OUTA:o VCC2:w",
    ),
    (
        &["ISO7762DBQ", "ISO7762DW", "ISO7762FDBQ", "ISO7762FDW"],
        "VCC1:w INA:i INB:i INC:i IND:i OUTE:o OUTF:o GND1:w \
        GND2:w INF:i INE:i OUTD:o OUTC:o OUTB:o OUTA:o VCC2:w",
    ),
    (
        &["ISO7763DBQ", "ISO7763DW", "ISO7763FDBQ", "ISO7763FDW"],
        "VCC1:w INA:i INB:i INC:i OUTD:o OUTE:o OUTF:o GND1:w \
        GND2:w INF:i INE:i IND:i OUTC:o OUTB:o OUTA:o VCC2:w",
    ),
    (
        &[
            "Si8640BA-B-IU",
            "Si8640BB-B-IS",
            "Si8640BB-B-IS1",
            "Si8640BB-B-IU",
            "Si8640BC-B-IS1",
            "Si8640BD-B-IS",
            "Si8640BD-B-IS2",
            "Si8640EB-B-IU",
            "Si8640EC-B-IS1",
            "Si8640ED-B-IS",
            "Si8640ED-B-IS2",
        ],
        "VDD1:w GND1:w A1:i A2:i A3:i A4:i NC:p GND1:w \
        GND2:w EN2:i B4:t B3:t B2:t B1:t GND2:w VDD2:w",
    ),
    (
        &[
            "Si8641BA-B-IU",
            "Si8641BB-B-IS",
            "Si8641BB-B-IS1",
            "Si8641BB-B-IU",
            "Si8641BC-B-IS1",
            "Si8641BD-B-IS",
            "Si8641BD-B-IS2",
            "Si8641EB-B-IU",
            "Si8641EC-B-IS1",
            "Si8641ED-B-IS",
            "Si8641ED-B-IS2",
        ],
        "VDD1:w GND1:w A1:i A2:i A3:i A4:t EN1:i GND1:w \
        GND2:w EN2:i B4:i B3:t B2:t B1:t GND2:w VDD2:w",
    ),
    (
        &[
            "Si8642BA-B-IU",
            "Si8642BB-B-IS",
            "Si8642BB-B-IS1",
            "Si8642BB-B-IU",
            "Si8642BC-B-IS1",
            "Si8642BD-B-IS",
            "Si8642BD-B-IS2",
            "Si8642EA-B-IU",
            "Si8642EB-B-IU",
            "Si8642EC-B-IS1",
            "Si8642ED-B-IS",
            "Si8642ED-B-IS2",
        ],
        "VDD1:w GND1:w A1:i A2:i A3:t A4:t EN1:i GND1:w \
        GND2:w EN2:i B4:i B3:i B2:t B1:t GND2:w VDD2:w",
    ),
    (
        &[
            "Si8645BA-B-IU",
            "Si8645BB-B-IS",
            "Si8645BB-B-IS1",
            "Si8645BB-B-IU",
            "Si8645BC-B-IS1",
            "Si8645BD-B-IS",
        ],
        "VDD1:w GND1:w A1:i A2:i A3:i A4:i NC:p GND1:w \
        GND2:w NC:p B4:o B3:o B2:o B1:o GND2:w VDD2:w",
    ),
    (
        &[
            "Si8660BA-AS1",
            "Si8660BA-B-IS1",
            "Si8660BB-AS1",
            "Si8660BB-AU",
            "Si8660BB-B-IS1",
            "Si8660BB-B-IU",
            "Si8660BC-AS1",
            "Si8660BC-B-IS1",
            "Si8660BD-AS",
            "Si8660BD-B-IS",
            "Si8660EB-AU",
            "Si8660EB-B-IU",
            "Si8660EC-AS1",
            "Si8660EC-B-IS1",
            "Si8660ED-AS",
            "Si8660ED-B-IS",
        ],
        "VDD1:w A1:i A2:i A3:i A4:i A5:i A6:i GND1:w \
        GND2:w B6:o B5:o B4:o B3:o B2:o B1:o VDD2:w",
    ),
    (
        &[
            "Si8661BB-AS1",
            "Si8661BB-AU",
            "Si8661BB-B-IS1",
            "Si8661BB-B-IU",
            "Si8661BC-AS1",
            "Si8661BC-B-IS1",
            "Si8661BD-AS",
            "Si8661BD-AS2",
            "Si8661BD-B-IS",
            "Si8661BD-B-IS2",
            "Si8661EB-AU",
            "Si8661EB-B-IU",
            "Si8661EC-AS1",
            "Si8661EC-B-IS1",
            "Si8661ED-AS",
            "Si8661ED-B-IS",
        ],
        "VDD1:w A1:i A2:i A3:i A4:i A5:i A6:o GND1:w \
        GND2:w B6:i B5:o B4:o B3:o B2:o B1:o VDD2:w",
    ),
    (
        &[
            "Si8662BB-AS1",
            "Si8662BB-AU",
            "Si8662BB-B-IS1",
            "Si8662BB-B-IU",
            "Si8662BC-AS1",
            "Si8662BC-B-IS1",
            "Si8662BD-AS",
            "Si8662BD-B-IS",
            "Si8662EB-AU",
            "Si8662EB-B-IU",
            "Si8662EC-AS1",
            "Si8662EC-B-IS1",
            "Si8662ED-AS",
            "Si8662ED-B-IS",
        ],
        "VDD1:w A1:i A2:i A3:i A4:i A5:o A6:o GND1:w \
        GND2:w B6:i B5:i B4:o B3:o B2:o B1:o VDD2:w",
    ),
    (
        &[
            "Si8663BB-AS1",
            "Si8663BB-AU",
            "Si8663BB-B-IS1",
            "Si8663BB-B-IU",
            "Si8663BC-AS1",
            "Si8663BC-B-IS1",
            "Si8663BD-AS",
            "Si8663BD-B-IS",
            "Si8663EB-AU",
            "Si8663EB-B-IU",
            "Si8663EC-AS1",
            "Si8663EC-B-IS1",
            "Si8663ED-AS",
            "Si8663ED-B-IS",
        ],
        "VDD1:w A1:i A2:i A3:i A4:o A5:o A6:o GND1:w \
        GND2:w B6:i B5:i B4:i B3:o B2:o B1:o VDD2:w",
    ),
];

#[test]
fn digital_isolator_orders_preserve_contacts_and_isolation() -> Result<(), String> {
    let saved = Fixture::new()?;
    let path = saved.0.join("digital-isolator.tsm");
    let items = isolators()?;
    let mut pads = 0;
    for &(models, map) in DIGITAL_ISOLATORS {
        for &model in models {
            let item = find(&items, model)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(model.into());
            };
            assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{model}");
            let bonds: &[&[&str]] = match model {
                "ADuM1410" | "ADuM1411" | "ADuM1412" => &[&["2", "8"], &["15", "9"]],
                _ => &[],
            };
            let mut baseline = None;
            for style in [1, 2] {
                let (contacts, body) =
                    super::wiring::probe_groups(item, 1, style, &[], &path, bonds)?;
                assert_eq!(
                    baseline.get_or_insert_with(|| contacts.clone()),
                    &contacts,
                    "{model}"
                );
                assert_eq!(body.pins.len(), map.split_whitespace().count(), "{model}");
                for (number, entry) in (1_u8..).zip(map.split_whitespace()) {
                    let (name, code) = entry.split_once(':').ok_or(entry)?;
                    let role = match code {
                        "i" => "input",
                        "o" => "output",
                        "t" => "tri_state",
                        "w" => "power_in",
                        "n" => "no_connect",
                        "p" => "passive",
                        _ => return Err(entry.into()),
                    };
                    let pin = body.terminal(&number.to_string()).ok_or(model)?;
                    assert_eq!(pin.name, name, "{model} pad {number}");
                    assert_eq!(pin.electrical, role, "{model} pad {number}");
                    assert_eq!(pin.shape, "line", "{model} pad {number}");
                    assert!(!pin.hidden, "{model} pad {number}");
                }
            }
            pads += map.split_whitespace().count();
        }
    }
    assert_eq!(pads, 2224);
    Ok(())
}

#[test]
fn digital_isolator_metadata_matches_the_ordered_package() -> Result<(), String> {
    let items = isolators()?;
    for model in ["Si8663BD-AS", "Si8663BD-B-IS"] {
        let Asset::Symbol(symbol) = &find(&items, model)?.asset else {
            return Err(model.into());
        };
        assert_eq!(
            symbol.field("Footprint"),
            "Package_SO:SOIC-16W_7.5x10.3mm_P1.27mm"
        );
        assert!(symbol.field("ki_fp_filters").contains("7.5x10.3mm"));
    }
    for model in ["ISO7330C", "ISO7330FC", "ISO7331C", "ISO7331FC"] {
        let Asset::Symbol(symbol) = &find(&items, model)?.asset else {
            return Err(model.into());
        };
        assert!(symbol.field("Description").contains("Triple"));
        assert!(symbol.field("ki_keywords").contains("Triple"));
        assert!(symbol.field("Datasheet").ends_with("/iso7330c.pdf"));
    }
    Ok(())
}
