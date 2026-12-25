use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, netlist, schematic_document::Point};

// AD8655 Rev E, Fig. 1 and OPA134 Rev B, Fig. 4-1. The five active
// terminals share the LM741/OP07 layout, but neither part has trim pins.
#[test]
fn single_amplifiers_keep_nc_pads_out_of_the_netlist() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Amplifier_Operational.kicad_sym");
    let items = files::load(&path, None)?;
    let find = |name: &str| {
        items
            .iter()
            .find(|item| item.name == name)
            .ok_or_else(|| format!("Missing {name}"))
    };
    // The two eight-pad families also include a second level of inheritance
    // through OPA196xD. Both styles must reach placement with only five leads.
    let names = "AD8655 OPA134 MCP601-xP AD8001AN OPA333xxD AD8001AR ADA4077-1xR
        ADA4077-1xRM ADA4522-1 ADA4610-1xR LM6171D LM6171xxN LMH6609MA LMH6702MA
        MCP601-xSN OPA1655D OPA188xxD OPA196xD OPA189xD OPA197xD OPA330xxD OPA336Ux
        OPA340P OPA340UA OPA356xxD OPA365xxD OPA376xxD OPA810xD OPA842xD OPA843xD
        OPA846xD THS4631D TLV2371D TLV2371P TSV911IDT";
    for name in names.split_whitespace() {
        let item = find(name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err("Expected symbol".into());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(
            symbol
                .fields
                .iter()
                .any(|f| f.name == "Value" && f.value == name)
        );
        let original = match name {
            "AD8655" => Some(("LM741", ["1", "5"])),
            "OPA134" => Some(("OP07", ["1", "8"])),
            _ => None,
        };
        if original.is_some() {
            assert!(
                symbol
                    .fields
                    .iter()
                    .any(|f| f.name == "Footprint" && f.value.is_empty())
            );
        }
        for style in [1, 2] {
            let pads: Vec<_> = symbol
                .pins
                .iter()
                .filter(|p| p.style == style || p.style == 0)
                .collect();
            assert_eq!(pads.len(), 8);
            for number in ["1", "5", "8"] {
                assert!(
                    pads.iter()
                        .any(|p| p.number == number && p.hidden && p.electrical == "no_connect")
                );
            }
            if let Some((source, trim)) = original {
                let parent = placement(find(source)?, 1, style)?;
                assert!(trim.iter().all(|n| parent.pins.iter().any(|p| p == n)));
            }
            let entry = placement(item, 1, style)?;
            assert_eq!(entry.pins, ["2", "3", "4", "6", "7"]);
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&entry, Point::new(30, 30))?;
            let saved = fixture.0.join(format!("{name}-{style}.tsm"));
            editor.save(&saved)?;
            let restored = crate::Editor::default().open(&saved)?;
            assert_eq!(restored.parts, state.parts);
            let part = &restored.parts[0];
            let body = library_symbol::embedded(part).ok_or("lost amplifier drawing")?;
            assert_eq!(body.style, style);
            for (number, label, role, position) in [
                ("2", "-", "input", [-7_620_000, -2_540_000]),
                ("3", "+", "input", [-7_620_000, 2_540_000]),
                ("4", "V-", "power_in", [-2_540_000, -7_620_000]),
                ("6", "", "output", [7_620_000, 0]),
                ("7", "V+", "power_in", [-2_540_000, 7_620_000]),
            ] {
                let p = body.terminal(number).ok_or("missing amplifier terminal")?;
                assert_eq!(
                    (p.name.as_str(), p.electrical.as_str(), p.position_nm),
                    (label, role, position)
                );
            }
            let doc = tiara_core::macro_file::read(&saved)
                .map_err(|why| why.to_string())?
                .circuit;
            let loose = netlist::loose_pins(&doc);
            assert_eq!(loose.len(), 5);
            assert!(loose.iter().all(|(_, n)| entry.pins.contains(n)));
        }
    }
    Ok(())
}
