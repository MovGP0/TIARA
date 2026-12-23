use std::{fs, io};
use tiara_format_ms14::{Design, Ms14};
use tiara_format_ports::{Export, Import};

const XML: &str = r#"<MSMElectronicsWorkbench Schema="67"><Project><Elements>
<Item CiID="1" Class="CiCircuit"><CiCircuit LocalName="">
<Components><Item CiID="2"/></Components><Nodes><Item CiID="5"/></Nodes></CiCircuit></Item>
<Item CiID="2" Class="CiComponent"><CiComponent LocalName="&amp;ASCR1" Circuit="1">
<Ports><Item CiID="4"/><Item CiID="3"/></Ports></CiComponent></Item>
<Item CiID="3" Class="CiPort"><CiPort LocalName="&amp;ASC1" Component="2"/></Item>
<Item CiID="4" Class="CiPort"><CiPort LocalName="&amp;ASC2" Component="2"/></Item>
<Item CiID="5" Class="CiNode"><CiNode LocalName="&amp;ASC0" Circuit="1">
<Ports><Item CiID="3"/></Ports></CiNode></Item>
</Elements><Unknown/></Project></MSMElectronicsWorkbench>"#;

fn encode(xml: &[u8]) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    Ms14.export(&Design::from_xml(xml)?, &mut bytes)?;
    Ok(bytes)
}

#[test]
fn multiblock_xml_and_port_order() -> io::Result<()> {
    let xml = XML.replace(
        "<Unknown/>",
        &format!("<Unknown>{}</Unknown>", "x".repeat(9000)),
    );
    let bytes = encode(xml.as_bytes())?;
    let file = Ms14.import(&bytes)?;
    assert_eq!(file.xml(), xml.as_bytes());
    let circuit = file.circuit()?;
    assert_eq!(circuit.components[0].reference, "R1");
    assert_eq!(circuit.components[0].ports[0].id, 4);
    assert_eq!(circuit.nodes[0].ports, [3]);
    Ok(())
}

#[test]
fn inconsistent_objects_are_refused_in_projection() -> io::Result<()> {
    for (old, new) in [
        ("Component=\"2\"", "Component=\"5\""),
        ("CiID=\"5\"", "CiID=\"2\""),
        (
            "<Item CiID=\"3\"/></Ports></CiNode>",
            "<Item CiID=\"3\"/><Item CiID=\"3\"/></Ports></CiNode>",
        ),
        ("CiID=\"4\"/>", "CiID=\"7\"/>"),
        ("Schema=\"67\"", "Schema=\"99\""),
    ] {
        let doc = Design::from_xml(XML.replace(old, new).as_bytes())?;
        assert!(doc.circuit().is_err(), "{old}");
    }
    Ok(())
}

#[test]
fn reject_corrupt_streams_and_excessive_sizes() -> io::Result<()> {
    let bytes = encode(XML.as_bytes())?;
    for end in [0, 36, 43, 48, 51, bytes.len() - 1] {
        assert!(Ms14.import(&bytes[..end]).is_err());
    }
    for pos in [0, 36, 40, 44, 48, 52] {
        let mut bad = bytes.clone();
        bad[pos..pos + 4].fill(255);
        assert!(Ms14.import(&bad).is_err());
    }
    let mut trailing = bytes;
    trailing.push(0);
    let size = u32::try_from(trailing.len() - 52).map_err(io::Error::other)?;
    trailing[48..52].copy_from_slice(&size.to_le_bytes());
    assert!(Ms14.import(&trailing).is_err());
    assert!(Design::from_xml(b"<other/>").is_err());
    Ok(())
}

#[test]
fn external_designs_preserve_xml_and_original_compression() -> io::Result<()> {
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
        let original = fs::read(&path)?;
        let design = Ms14.import(&original)?;
        let mut same = Vec::new();
        Ms14.export(&design, &mut same)?;
        assert_eq!(original, same);
        let fresh = Ms14.import(&encode(design.xml())?)?;
        assert_eq!(fresh.xml(), design.xml());
        let circuit = design.circuit()?;
        assert_eq!(fresh.circuit()?, circuit);
        if path.file_stem().is_some_and(|s| s == "Lab#3") {
            let r = circuit
                .components
                .iter()
                .find(|c| c.reference == "R1")
                .ok_or_else(|| io::Error::other("R1"))?;
            assert_eq!(r.parameters[1], "1k");
            assert_eq!(r.ports[0].name, "2");
            assert_eq!(r.ports[1].name, "1");
            assert!(
                circuit
                    .nodes
                    .iter()
                    .any(|n| n.name == "2" && n.ports.contains(&r.ports[0].id))
            );
        }
        count += 1;
    }
    assert!(count > 0);
    Ok(())
}
#[test]
fn single_byte_tail_and_non_ascii_xml() -> io::Result<()> {
    for size in [4095, 4096, 4097, 4098] {
        let mut bytes = XML.as_bytes().to_vec();
        let marker = XML
            .find("Unknown")
            .ok_or_else(|| io::Error::other("marker"))?;
        bytes[marker] = 0xe4;
        bytes.resize(size, b' ');
        let file = Ms14.import(&encode(&bytes)?)?;
        assert_eq!(file.xml(), bytes);
    }
    Ok(())
}
