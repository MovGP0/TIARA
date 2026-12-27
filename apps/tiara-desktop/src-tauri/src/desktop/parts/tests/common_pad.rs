use super::{Fixture, files, placement};
use tiara_circuit::{netlist, schematic_document::Point};

fn sample(a: &str, b: &str, name: &str) -> String {
    format!(
        r#"(kicad_symbol_lib(version 20241209)(symbol "Lug"
      (symbol "Lug_1_1"
        (pin {a} line(at 0 0 90)(length 1.27)(name "LUG")(number "1"))
        (pin {b} line(at 5.08 0 90)(length 1.27)(name "{name}")(number "1")))))"#
    )
}

#[test]
fn repeated_passive_pad_joins_either_site_and_rejects_mismatched_leads() -> Result<(), String> {
    let f = Fixture::new()?;
    let file = f.0.join("lug.kicad_sym");
    for (a, b, name) in [
        ("output", "output", "LUG"),
        ("passive", "input", "LUG"),
        ("passive", "passive", "OTHER"),
    ] {
        f.write("lug.kicad_sym", &sample(a, b, name))?;
        let items = files::load(&file, None)?;
        assert!(placement(&items[0], 1, 1).is_err());
    }
    f.write("lug.kicad_sym", &sample("passive", "passive", "LUG"))?;
    let items = files::load(&file, None)?;
    let entry = placement(&items[0], 1, 1)?;
    let path = f.0.join("lug.tsm");
    for mask in 0..4 {
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&entry, Point::new(10, 10))?;
        let sites = state.parts[0].pin_places();
        assert_eq!(sites.len(), 2);
        let mut points = Vec::new();
        for (i, (number, from)) in sites.into_iter().enumerate() {
            assert_eq!(number, "1");
            points.push(from);
            if mask & (1 << i) != 0 {
                let to = Point::new(from.x, from.y + 1);
                editor.edit(crate::Edit::Wire { from, to })?;
                points.push(to);
            }
        }
        editor.save(&path)?;
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let doc = tiara_core::macro_file::decode(&bytes)
            .map_err(|e| e.to_string())?
            .circuit;
        let mut record: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        assert_eq!(record["version"], 40);
        record["version"] = 39.into();
        assert!(tiara_core::macro_file::decode(record.to_string().as_bytes()).is_err());
        let nets = netlist::nets(&doc);
        assert_eq!(netlist::loose_pins(&doc).len(), usize::from(mask == 0));
        if mask == 0 {
            assert!(nets.is_empty());
            continue;
        }
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].pins, [(doc.parts()[0].id, "1".to_owned())]);
        assert!(points.iter().all(|p| nets[0].holds(*p)));
        assert_eq!(netlist::connected_wires(&doc).len(), 1);
    }
    Ok(())
}

#[test]
fn separate_repeated_pads_join_only_their_own_sites() -> Result<(), String> {
    let f = Fixture::new()?;
    let file = f.0.join("multiple.kicad_sym");
    let source = r#"(kicad_symbol_lib(version 20241209)(symbol "Multiple"
        (symbol "Multiple_1_1"
            (pin passive line(at 0 0 90)(length 1.27)(name "A")(number "1"))
            (pin passive line(at 5.08 0 90)(length 1.27)(name "B")(number "2"))
            (pin passive line(at 10.16 0 90)(length 1.27)(name "A")(number "1"))
            (pin passive line(at 15.24 0 90)(length 1.27)(name "B")(number "2"))
            (pin passive line(at 20.32 0 90)(length 1.27)(name "C")(number "3")))))"#;
    for invalid in [
        source.replace("passive line(at 10.16", "input line(at 10.16"),
        source.replace(
            "10.16 0 90)(length 1.27)(name \"A\"",
            "10.16 0 90)(length 1.27)(name \"B\"",
        ),
        source.replace("10.16 0 90", "0 0 90"),
    ] {
        f.write("multiple.kicad_sym", &invalid)?;
        let items = files::load(&file, None)?;
        assert!(placement(&items[0], 1, 1).is_err());
    }
    f.write("multiple.kicad_sym", source)?;
    let items = files::load(&file, None)?;
    let entry = placement(&items[0], 1, 1)?;
    let path = f.0.join("multiple.tsm");
    let mut editor = crate::Editor::default();
    let state = editor.place_model(&entry, Point::new(10, 10))?;
    let sites = state.parts[0].pin_places();
    let id = state.parts[0].id;
    for (index, loose) in [
        (None, 3),
        (Some(2_usize), 2),
        (Some(1), 1),
        (Some(0), 1),
        (Some(3), 1),
        (Some(4), 0),
    ] {
        if let Some(i) = index {
            let from = sites[i].1;
            editor.edit(crate::Edit::Wire {
                from,
                to: Point::new(from.x, from.y + 1),
            })?;
        }
        editor.save(&path)?;
        let doc = tiara_core::macro_file::read(&path)
            .map_err(|why| why.to_string())?
            .circuit;
        assert_eq!(netlist::loose_pins(&doc).len(), loose);
        let nets = netlist::nets(&doc);
        assert_eq!(nets.len(), 3 - loose);
        assert_eq!(netlist::connected_wires(&doc).len(), nets.len());
        for net in nets {
            assert_eq!(net.pins.len(), 1);
            let (part, number) = &net.pins[0];
            assert_eq!(*part, id);
            for (pad, at) in &sites {
                assert_eq!(net.holds(*at), *pad == number);
            }
        }
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut record: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    assert_eq!(record["version"], 44);
    record["version"] = 43.into();
    assert!(tiara_core::macro_file::decode(record.to_string().as_bytes()).is_err());
    Ok(())
}
