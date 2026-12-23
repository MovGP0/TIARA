//! Exercise the container and the electrical projection together, including
//! when the optional collection of external Multisim designs is unavailable.
use std::collections::BTreeSet;
use std::io;
use tiara_circuit::{multisim::Mapper, netlist::nets};
use tiara_format_ms14::{Design, Ms14};
use tiara_format_ports::{Export, Import, ImportMapper};

#[test]
fn compressed_rc_preserves_terminal_order_and_separate_zero_nodes() -> io::Result<()> {
    let xml = include_bytes!("fixtures/multisim_rc.xml");
    let mut bytes = vec![];
    Ms14.export(&Design::from_xml(xml)?, &mut bytes)?;
    let design = Ms14.import(&bytes)?;
    assert_eq!(xml.as_slice(), design.xml());
    let mut unchanged = vec![];
    Ms14.export(&design, &mut unchanged)?;
    assert_eq!(unchanged, bytes);

    let mapped = Mapper.to_model(&design)?;
    let sheet = mapped.sheet.document();
    let parts = sheet.parts();
    assert_eq!(parts.len(), 4);
    for (part, (name, kind, value)) in parts.iter().zip([
        ("V1", "Multisim DC source", "7"),
        ("R1", "Resistor", "2.2k"),
        ("C1", "Capacitor", "3n"),
        ("X1", "Multisim component", ""),
    ]) {
        assert_eq!(part.label, name);
        assert_eq!(part.kind, kind);
        assert_eq!(part.value, value);
        assert!(part.pins.iter().map(|p| p.name.as_str()).eq(["2", "1"]));
    }

    // R1 and C1 meet at X1 pin 1. X1 pin 2 is open. The empty node
    // shares its display name with the return node but has a different ID.
    let actual = nets(sheet);
    assert_eq!(mapped.nodes, [19, 21, 23, 29]);
    assert_eq!(actual.len(), 4);
    for (net, pins) in actual.iter().zip([
        vec![(8, "1"), (3, "1")],
        vec![(3, "2"), (7, "1"), (9, "1")],
        vec![(7, "2"), (8, "2")],
        vec![],
    ]) {
        let expected = pins
            .into_iter()
            .map(|(id, pin)| (mapped.parts[&id], pin.to_owned()))
            .collect::<BTreeSet<_>>();
        assert_eq!(net.pins.len(), expected.len());
        assert_eq!(net.pins.iter().cloned().collect::<BTreeSet<_>>(), expected);
    }
    Ok(())
}
