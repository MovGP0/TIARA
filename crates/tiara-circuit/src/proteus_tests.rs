use super::*;
use tiara_format_pdsprj::{Junction, Label, Proteus, Wire};
use tiara_format_ports::Import;

#[test]
fn joins_by_pointer_even_when_geometry_disagrees() -> io::Result<()> {
    let wire = |offset| Wire {
        offset,
        label: None,
        points: vec![[1, 2], [3, 4]],
    };
    let label = |text: &str| Label {
        text: text.to_owned(),
        position: [0, 0],
        visible: true,
        font: String::new(),
        kind: "TERMINAL LABEL".into(),
    };
    let terminal = |offset, wire| Terminal {
        offset,
        wire,
        label: label("X"),
        symbol: "$TERDEFAULT".into(),
        position: [1, 2],
        angle_tenths: 0,
    };
    let mut source = Schematic {
        sheet: "CCT000".into(),
        components: vec![],
        drawings: vec![],
        default_drawings: vec![],
        generators: vec![],
        wires: vec![wire(10), wire(20), wire(30), wire(40)],
        terminals: vec![terminal(50, 10), terminal(60, 40)],
        junctions: vec![Junction {
            position: [8, 9],
            wires: [20, 40, 0, 0],
        }],
    };
    let report = inspect(&source)?;
    assert_eq!(report.nets, ["X", ""]);
    assert_eq!(report.devices[0].pins[0].net, Some(0));
    assert_eq!(report.devices[1].pins[0].net, Some(0));
    assert!(report.devices.iter().all(|d| d.model.is_err()));
    assert!(report.issues.contains(&"A net has fewer than two contacts"));
    let rows = networks(&source)?;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].contacts, [(50, 0), (60, 0)]);
    assert!(rows[1].contacts.is_empty());
    source.generators.push(tiara_format_pdsprj::Generator {
        offset: 70,
        position: [1, 2],
        angle_tenths: 0,
        id: 1,
        name: "M1".into(),
        symbol: "$DCGEN".into(),
        label: label("5V"),
        properties: label(""),
        property_block: None,
        wires: [10, 30],
        tail: vec![],
    });
    let inspected = inspect(&source)?;
    assert_eq!(inspected.nets, ["X"]);
    assert_eq!(inspected.devices[2].pins[0].net, Some(0));
    assert!(inspected.devices[2].model.is_err());
    source.generators[0].position = [2, 2];
    assert!(inspect(&source).is_err());
    source.generators.clear();
    source.wires[1].label = Some(label("Y"));
    assert!(networks(&source).is_err());
    Ok(())
}

#[test]
fn external_project_connectivity() -> io::Result<()> {
    let Some(dir) = std::env::var_os("TIARA_PROTEUS_EXAMPLES") else {
        return Ok(());
    };
    let mut count = 0;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_none_or(|s| !s.eq_ignore_ascii_case("pdsprj"))
        {
            continue;
        }
        let file = Proteus.import(&std::fs::read(&path)?)?;
        let source = file.schematic()?;
        let doc = Mapper
            .to_model(&file)
            .map_err(|e| io::Error::other(format!("{path:?}: {e}")))?;
        assert_eq!(
            source.components.len() + source.terminals.len() + source.generators.len(),
            doc.parts().len()
        );
        let mapped = nets(&doc);
        assert_eq!(
            mapped.iter().map(|n| n.pins.len()).sum::<usize>(),
            source
                .components
                .iter()
                .flat_map(|p| &p.pins)
                .filter(|p| p.wire != 0)
                .count()
                + source.terminals.iter().filter(|t| t.wire != 0).count()
                + source.generators.iter().filter(|g| g.wires[0] != 0).count()
        );
        if path.file_stem().is_some_and(|s| s == "LED") {
            assert_eq!(mapped.len(), 5);
            let labels = doc
                .parts()
                .iter()
                .map(|part| (part.id, part.label.as_str()))
                .collect::<BTreeMap<_, _>>();
            let sets = mapped
                .iter()
                .map(|n| {
                    n.pins
                        .iter()
                        .map(|(id, pin)| (labels[id], pin.as_str()))
                        .collect::<BTreeSet<_>>()
                })
                .collect::<Vec<_>>();
            assert!(sets.contains(&BTreeSet::from([
                ("Q1", "E"),
                ("BAT1", "-"),
                ("GND", "port")
            ])));
            assert!(sets.contains(&BTreeSet::from([("Q1", "C"), ("D1", "A"), ("D2", "K")])));
            assert!(sets.contains(&BTreeSet::from([
                ("BAT1", "+"),
                ("D1", "K"),
                ("D2", "A"),
                ("R1", "1")
            ])));
        }
        count += 1;
    }
    assert!(count > 0);
    Ok(())
}
