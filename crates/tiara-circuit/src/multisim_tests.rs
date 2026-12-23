use super::*;
use std::fs;
use tiara_format_ms14::Ms14;
use tiara_format_ports::Import;

#[test]
fn repeated_names_do_not_connect_distinct_ids() -> io::Result<()> {
    let input = br#"<MSMElectronicsWorkbench Schema="67"><Elements>
<Item CiID="1" Class="CiCircuit"><CiCircuit LocalName="">
<Components><Item CiID="2"/><Item CiID="3"/></Components>
<Nodes><Item CiID="7"/><Item CiID="8"/><Item CiID="9"/></Nodes></CiCircuit></Item>
<Item CiID="2" Class="CiComponent"><CiComponent LocalName="&amp;ASC0" Circuit="1">
<Ports><Item CiID="4"/></Ports></CiComponent></Item>
<Item CiID="3" Class="CiComponent"><CiComponent LocalName="&amp;ASC0" Circuit="1">
<Ports><Item CiID="5"/><Item CiID="6"/></Ports></CiComponent></Item>
<Item CiID="4" Class="CiPort"><CiPort LocalName="&amp;ASC1" Component="2"/></Item>
<Item CiID="5" Class="CiPort"><CiPort LocalName="&amp;ASC1" Component="3"/></Item>
<Item CiID="6" Class="CiPort"><CiPort LocalName="&amp;ASC2" Component="3"/></Item>
<Item CiID="7" Class="CiNode"><CiNode LocalName="&amp;ASC0" Circuit="1">
<Ports><Item CiID="4"/></Ports></CiNode></Item>
<Item CiID="8" Class="CiNode"><CiNode LocalName="&amp;ASC0" Circuit="1">
<Ports><Item CiID="5"/></Ports></CiNode></Item>
<Item CiID="9" Class="CiNode"><CiNode LocalName="&amp;ASC4" Circuit="1"><Ports/></CiNode></Item>
</Elements></MSMElectronicsWorkbench>"#;
    let mapped = Mapper.to_model(&Design::from_xml(input)?)?;
    assert_eq!(mapped.nodes, [7, 8, 9]);
    let doc = mapped.sheet.document();
    let connected = nets(doc);
    assert_eq!(connected[0].pins, [(mapped.parts[&2], "1".to_owned())]);
    assert_eq!(connected[1].pins, [(mapped.parts[&3], "1".to_owned())]);
    assert!(connected[2].pins.is_empty());
    assert_eq!(doc.parts()[1].pins.len(), 2);
    Ok(())
}

#[test]
fn external_circuits_retain_every_pin() -> io::Result<()> {
    let Some(dir) = std::env::var_os("TIARA_MS14_EXAMPLES") else {
        return Ok(());
    };
    let mut count = 0;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case("ms14"))
        {
            continue;
        }
        let design = Ms14.import(&fs::read(&path)?)?;
        let mapped = Mapper.to_model(&design)?;
        let doc = mapped.sheet.document();
        let source = design.circuit()?;
        assert_eq!(doc.parts().len(), source.components.len());
        for (part, expected) in doc.parts().iter().zip(&source.components) {
            assert_eq!(part.label, expected.reference);
            assert!(
                part.pins
                    .iter()
                    .map(|p| &p.name)
                    .eq(expected.ports.iter().map(|p| &p.name))
            );
        }
        if path.file_stem().is_some_and(|s| s == "Lab#3") {
            let r = doc
                .parts()
                .iter()
                .find(|p| p.label == "R1")
                .ok_or_else(|| io::Error::other("missing R1"))?;
            assert_eq!(r.value, "1k");
            assert_eq!(r.kind, "Resistor");
            let index = source
                .nodes
                .iter()
                .position(|n| n.name == "2")
                .ok_or_else(|| io::Error::other("missing node 2"))?;
            let actual = nets(doc);
            let links = actual[index]
                .pins
                .iter()
                .filter_map(|(id, pin)| {
                    doc.parts()
                        .iter()
                        .find(|p| p.id == *id)
                        .map(|p| (p.label.as_str(), pin.as_str()))
                })
                .collect::<BTreeSet<_>>();
            assert_eq!(
                links,
                BTreeSet::from([("R1", "2"), ("U1", "1"), ("C1", "1")])
            );
        }
        count += 1;
    }
    assert!(count > 0);
    Ok(())
}
