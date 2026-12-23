use super::*;
use crate::schematic_document::{Pin, WireKind};
use tiara_format_edif::Edif;
use tiara_format_ports::{Export, Import};

fn canonical(mut model: Netlist) -> Netlist {
    for net in &mut model.nets {
        net.joined.sort();
    }
    model
}

#[test]
fn repository_nets_survive_sheet_import_and_export() -> io::Result<()> {
    let root = std::path::Path::new(env!("TIARA_EXAMPLES")).join("EDIF");
    let mut count = 0;
    for dir in std::fs::read_dir(root)? {
        let dir = dir?.path();
        if !dir.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("edf"))
            {
                continue;
            }
            let input = Edif.import(&std::fs::read(&path)?)?.netlist()?;
            let circuit = Mapper
                .to_model(&input)
                .map_err(|e| io::Error::other(format!("{}: {e}", path.display())))?;
            let after = Mapper.to_record(&circuit)?;
            let mut bytes = Vec::new();
            Edif.export(&after, &mut bytes)?;
            assert_eq!(canonical(Edif.import(&bytes)?.netlist()?), canonical(input));
            count += 1;
        }
    }
    assert!(count >= 5);
    Ok(())
}

#[test]
fn interface_and_open_pins_are_distinct() -> io::Result<()> {
    let model = Netlist {
        name: "TOP".into(),
        ports: vec!["ext".into()],
        instances: vec![Instance {
            reference: "U1".into(),
            cell: "part".into(),
            value: String::new(),
            ports: vec!["input".into(), "free".into(), "test".into()],
        }],
        nets: vec![
            Net {
                name: "supply".into(),
                joined: vec![
                    PinRef {
                        instance: Some("U1".into()),
                        port: "input".into(),
                    },
                    PinRef {
                        instance: None,
                        port: "ext".into(),
                    },
                ],
            },
            Net {
                name: "probe".into(),
                joined: vec![PinRef {
                    instance: Some("U1".into()),
                    port: "test".into(),
                }],
            },
        ],
    };
    let mut result = Mapper.to_model(&model)?;
    let connections = nets(result.sheet.document());
    assert_eq!(connections.len(), 2);
    assert_eq!(connections[0].pins.len(), 2);
    assert_eq!(connections[1].pins.len(), 1);
    let id = result.sheet.document().parts()[0].id;
    result.sheet.set_value(id, "edited");
    let exported = Mapper.to_record(&result)?;
    assert_eq!(exported.instances[0].value, "edited");
    assert_eq!(exported.nets, model.nets);
    Ok(())
}

#[test]
fn map_existing_document_and_refuse_bus_or_unnamed_contacts() -> io::Result<()> {
    let mut sheet = Sheet::default();
    let a = Point::new(0, 0);
    let b = Point::new(5, 0);
    sheet.place_pinned("R", a, vec![Pin::new("plus", a)]);
    sheet.place_pinned("C", b, vec![Pin::new("A", a)]);
    sheet.draw_wire(a, b, WireKind::Wire);
    let model = Mapper.to_record(sheet.document())?;
    assert_eq!(model.nets[0].name, "N1");
    assert_eq!(model.nets[0].joined[0].port, "plus");
    assert_eq!(model.nets[0].joined[1].port, "A");
    sheet.draw_wire(b, Point::new(7, 0), WireKind::Bus);
    assert!(Mapper.to_record(sheet.document()).is_err());
    let mut missing = Sheet::default();
    missing.place("R", a);
    missing.draw_wire(a, b, WireKind::Wire);
    assert!(Mapper.to_record(missing.document()).is_err());
    Ok(())
}
#[test]
fn shared_wire_origin_cannot_hide_a_conflicting_label() {
    let mut sheet = Sheet::default();
    let a = Point::new(0, 0);
    sheet.place_pinned("R", a, vec![Pin::new("plus", a)]);
    sheet.load_wire(&[a, Point::new(2, 0)], Some(("first".into(), true)));
    sheet.load_wire(&[a, Point::new(0, 2)], Some(("second".into(), true)));
    assert!(Mapper.to_record(sheet.document()).is_err());
}
