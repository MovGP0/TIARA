use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, netlist, schematic_document::Point};

// Commas join pads at one wire site. Plus joins separate sites on the
// same internal net. Spaces separate nets.
// Rejected drawings name the first conflicting pair instead.
struct Case {
    name: &'static str,
    unit: u16,
    groups: &'static str,
}

const fn case(name: &'static str, unit: u16, groups: &'static str) -> Case {
    Case { name, unit, groups }
}

const CASES: &[(&str, &[Case])] = &[
    (
        "cern/SchLib/Analog & Interface",
        &[case("PCA_EP198", 1, "7,8")],
    ),
    (
        "cern/SchLib/Bonding",
        &[case(
            "CERN_FBCM2023_REDUCED",
            1,
            "3,D3 4,D4 5,D5 6,D6 7,D7 8,D8 40,D40 39,D39 29,D29 28,D28 27,D27 35,D35 36,D36 37,D37 38,D38 10,D10 86,D86 33,D33 62,D62 12,D12 71,D71 31,D31 41,D41 51,D51 64,D64 59,D59 58,D58 56,D56 55,D55 53,D53 52,D52 50,D50 49,D49 47,D47 46,D46 44,D44 43,D43 23,D23 1,D1",
        )],
    ),
    (
        "cern/SchLib/Connectors",
        &[
            case(
                "Connector DIN41612 Type H15 Female_30Pin",
                1,
                "!Pads Z3 and Z5 overlap",
            ),
            case("LEMO_HEN.2M.308.XLNP", 1, "!Pads 10 and 11 overlap"),
            case("LEMO_HEN.2M.312.XLNP", 1, "!Pads 13 and 14 overlap"),
            case("LEMO_HEN.2M.319.XLNP", 1, "!Pads 20 and 21 overlap"),
            case("LEMO_HEP.2M.308.XLNP", 1, "!Pads 10 and 11 overlap"),
            case("LEMO_HES.2M.308.XLDP", 1, "!Pads 10 and 11 overlap"),
            case("LEMO_HET.2M.308.XLDP", 1, "!Pads 10 and 11 overlap"),
            case("LEMO_HEU.2M.308.XLNP", 1, "!Pads 10 and 11 overlap"),
            case("SCHURTER_0040.1011", 1, "!Pads 1 and 2 overlap"),
            case("SCHURTER_0040.1101", 1, "!Pads 1 and 2 overlap"),
            case("SCHURTER_0040.1111", 1, "!Pads 1 and 2 overlap"),
        ],
    ),
    (
        "cern/SchLib/Diodes",
        &[
            case("Diode A1A3_C2C4", 1, "!Pads 2 and 4 overlap"),
            case("Diode Schottky x2 A1C2C4_A3C2C4", 1, "2,4"),
            case("Diode Schottky x2 A1C2C4_A3C2C4", 2, "2,4"),
            case("Diode x2 A1C2C4_A3C2C4", 1, "2,4"),
            case("Diode x2 A1C2C4_A3C2C4", 2, "2,4"),
            case("Diode x2 C1A2A4_C3A2A4", 1, "2,4"),
            case("Diode x2 C1A2A4_C3A2A4", 2, "2,4"),
            case("PESD3V3S4UD", 1, "2,5"),
            case("PESD3V3S4UD", 2, "2,5"),
            case("PESD3V3S4UD", 3, "2,5"),
            case("PESD3V3S4UD", 4, "2,5"),
        ],
    ),
    (
        "cern/SchLib/Fuses",
        &[case("Fuse Holder 2x3", 1, "1,2,3 4,5,6")],
    ),
    (
        "cern/SchLib/Inductors & Transformers",
        &[
            case("IND_CERN_HCRANDH001-0", 1, "1,2 3,4 5,6 7,8 10,9 11,12"),
            case("IND_TECHPOWER_C20800136", 1, "1,2 3,4 5,6 7,8 10,9 11,12"),
        ],
    ),
    (
        "cern/SchLib/Logic",
        &[
            case("XC7A100T-2FGG676C", 9, "F10,F12"),
            case("XCZU4EG-L1SFVC784I", 20, "U11,U17"),
            case("XCZU4EV-1SFVC784E", 20, "U11,U17"),
        ],
    ),
    (
        "cern/SchLib/Operational Amplifiers",
        &[
            case("MAX912", 1, "14,3"),
            case("MAX912", 2, "14,3"),
            case("MAX912 [alt]", 1, "14,3"),
            case("MAX912 [alt]", 2, "14,3"),
        ],
    ),
    (
        "cern/SchLib/Optocouplers",
        &[case("OPTO-150", 1, "1,2 3,4")],
    ),
    ("cern/SchLib/Regulators", &[case("TL431xD_a", 1, "2,3,6,7")]),
    (
        "cern/SchLib/Relays",
        &[
            case("REL_FINDER_40.61", 2, "11,21 12,22 14,24"),
            case("REL_FINDER_41.61", 2, "11,21 12,22 14,24"),
        ],
    ),
    (
        "cern/SchLib/Switches",
        &[
            case("PB SPST 12NO-34NO", 1, "1,2 3,4"),
            case("PB SPST 14NO-23NO 5CASE", 1, "1,4 2,3"),
            case("SW_WURTH_461011220101", 1, "1,2 3,4"),
            // The rollerball footprint still needs a verified contact map.
            case("Tilt Switch Type1", 1, "!Pads 1 and 2 overlap"),
        ],
    ),
    (
        "cern/SchLib/Transistors",
        &[case(
            "EPC2053",
            1,
            "5,6,7,8+13,14,15,16+21,22,23,24 2,3,4+10,11,12,9+17,18,19,20+25,26,27,28",
        )],
    ),
    (
        "kicad/Regulator_Switching",
        &[
            case("TLV62080DSGx", 1, "2,3,9"),
            case("TLV62084ADSGx", 1, "2,3,9"),
            case("TLV62084DSGx", 1, "2,3,9"),
        ],
    ),
];

fn check_erc(doc: &tiara_circuit::schematic_document::Document, groups: &str, name: &str) {
    let erc = tiara_core::rules_check::schematic_of(doc);
    assert_eq!(
        erc.connectivity_source.len(),
        groups.split_whitespace().count(),
        "{name}"
    );
    assert!(
        erc.connectivity_source
            .iter()
            .all(|node| node.pins.len() == 1),
        "{name}"
    );
}

#[test]
fn shared_visible_leads_wire_every_pad_and_keep_source_visibility() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("visible.tsm");
    let libs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries");
    for &(lib, entries) in CASES {
        let items = files::load(&libs.join(format!("{lib}.kicad_sym")), None)?;
        for &Case { name, unit, groups } in entries {
            let item = items
                .iter()
                .find(|it| it.name == name)
                .ok_or_else(|| format!("{lib}/{name} missing"))?;
            let result = placement(item, unit, 1);
            if let Some(pair) = groups.strip_prefix('!') {
                let reason = result.err().ok_or_else(|| format!("accepted {name}"))?;
                assert!(reason.contains(pair), "{name} {reason}");
                continue;
            }
            let entry = result?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name.into());
            };
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&entry, Point::new(200, 200))?;
            let part = &state.parts[0];
            let body = library_symbol::embedded(part).ok_or("lost drawing")?;
            assert!(body.supplies.is_empty(), "{name}");
            let expected: Vec<_> = symbol
                .pins
                .iter()
                .filter(|p| {
                    (p.unit == 0 || p.unit == unit)
                        && p.style <= 1
                        && !(p.hidden && p.electrical == "no_connect")
                })
                .collect();
            assert_eq!(expected, body.pins.iter().collect::<Vec<_>>(), "{name}");
            let places = part.pin_places();
            let mut checked = vec![];
            let sites = groups
                .split_whitespace()
                .flat_map(|net| net.split('+').map(move |site| (site, net)));
            for (group, net) in sites {
                let numbers: Vec<_> = group.split(',').collect();
                let from = places
                    .iter()
                    .find(|(n, _)| *n == numbers[0])
                    .ok_or("missing endpoint")?
                    .1;
                let here: Vec<_> = places
                    .iter()
                    .filter_map(|(n, at)| (*at == from).then_some(*n))
                    .collect();
                assert_eq!(here, numbers, "{name}");
                assert!(
                    numbers
                        .iter()
                        .filter(|n| body.terminal(n).is_some_and(|p| !p.hidden))
                        .count()
                        > 1
                );
                // Wire just this endpoint, even in a dense package.
                let to = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .map(|(x, y)| Point::new(from.x + x, from.y + y))
                    .into_iter()
                    .find(|end| {
                        !places.iter().any(|(_, p)| p == end)
                            && !checked.iter().any(|(_, pt)| pt == end)
                    })
                    .ok_or("no free space")?;
                checked.push((net, to));
                editor.edit(crate::Edit::Wire { from, to })?;
            }
            editor.save(&path)?;
            let doc = tiara_core::macro_file::read(&path)
                .map_err(|why| why.to_string())?
                .circuit;
            assert_eq!(library_symbol::embedded(&doc.parts()[0]), Some(body));
            for (group, end) in checked {
                let net = netlist::net_at(&doc, end).ok_or("wire missing")?;
                let mut expected: Vec<_> = group
                    .split([',', '+'])
                    .map(|n| (part.id, n.to_owned()))
                    .collect();
                let mut actual = net.pins;
                if group.contains('+') {
                    expected.sort_unstable_by(|a, b| a.1.cmp(&b.1));
                    actual.sort_unstable_by(|a, b| a.1.cmp(&b.1));
                }
                assert_eq!(actual, expected, "{name}");
            }
            check_erc(&doc, groups, name);
        }
    }
    Ok(())
}

#[test]
fn visible_stack_needs_stack_aware_storage_and_matching_leads() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "pair.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)(symbol "Pair"
      (symbol "Pair_1_1"
        (pin output line(at 0 0 0)(length 2.54)(name "OUT")(number "7"))
        (pin output line(at 0 0 0)(length 2.54)(name "OUT")(number "8")))))"#,
    )?;
    let items = files::load(&f.0.join("pair.kicad_sym"), None)?;
    let mut editor = crate::Editor::default();
    editor.place_model(&placement(&items[0], 1, 1)?, Point::new(10, 10))?;
    let path = f.0.join("pair.tsm");
    editor.save(&path)?;
    let mut record: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    assert_eq!(record["version"], 28);
    record["version"] = 27.into();
    assert!(tiara_core::macro_file::decode(record.to_string().as_bytes()).is_err());
    record["version"] = 28.into();
    *record
        .pointer_mut("/circuit/parts/0/catalogue/symbol/Library/drawing/pins/1/shape")
        .ok_or("missing lead")? = "inverted".into();
    assert!(tiara_core::macro_file::decode(record.to_string().as_bytes()).is_err());
    Ok(())
}
