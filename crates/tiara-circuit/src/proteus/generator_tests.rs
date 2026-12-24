use super::{DcDrive, inspect, to_native, to_native_with_dc};
use crate::{spice_netlist::node_at, symbol_library::SymbolLibrary};
use tiara_format_pdsprj::{Component, Generator, Label, Pin, Schematic, Terminal, Wire};

fn load() -> Schematic {
    let label = |s: &str| Label {
        text: s.to_owned(),
        position: [0; 2],
        visible: true,
        font: String::new(),
        kind: String::new(),
    };
    Schematic {
        sheet: "Main".into(),
        wires: [10, 20]
            .map(|offset| Wire {
                offset,
                label: None,
                points: vec![[1, 2], [3, 4]],
            })
            .to_vec(),
        terminals: vec![Terminal {
            offset: 30,
            position: [0; 2],
            angle_tenths: 0,
            symbol: "$TERGROUND".into(),
            label: label(""),
            wire: 20,
        }],
        components: vec![Component {
            offset: 40,
            index: 1,
            device: "RES".into(),
            reference: label("R1"),
            value: label("2k"),
            subcircuit: label(""),
            properties: label(""),
            property_block: None,
            position: [0; 2],
            angle_tenths: 0,
            pins: [("1", 10), ("2", 20)]
                .map(|(name, wire)| Pin {
                    name: Some(name.into()),
                    wire,
                    number: None,
                })
                .to_vec(),
        }],
        generators: vec![Generator {
            offset: 50,
            id: 4,
            name: "M00000004".into(),
            symbol: "$DCGEN".into(),
            position: [1, 2],
            angle_tenths: 0,
            label: label("9v"),
            properties: label(""),
            property_block: Some(
                "{VALUE=-0.002}\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=TRUE}\n".into(),
            ),
            wires: [10, 0],
            tail: vec![4, 0, 0, 0],
        }],
        junctions: vec![],
        drawings: vec![],
        default_drawings: vec![],
    }
}

#[test]
fn assigned_source_polarity_and_value_come_from_the_reviewed_contact()
-> Result<(), Box<dyn std::error::Error>> {
    let source = load();
    let mut symbols = SymbolLibrary::default();
    let report = inspect(&source)?;
    assert_eq!(report.dc.len(), 1);
    let g = &report.dc[0];
    assert_eq!((g.device, g.output, g.ground, g.label), (2, 0, 1, "9v"));
    assert!(report.devices[2].model.is_err());
    assert!(to_native(&source, &mut symbols).is_err());
    for (drive, kind, positive, ground) in [
        (DcDrive::Voltage, "VS", "+", "-"),
        (DcDrive::Inject, "IS", "2", "1"),
        (DcDrive::Sink, "IS", "1", "2"),
    ] {
        let doc = to_native_with_dc(&source, &mut symbols, &[(2, drive)])?;
        let part = doc
            .parts()
            .iter()
            .find(|p| p.label == "M00000004")
            .ok_or("source")?;
        assert_eq!((part.kind.as_str(), part.value.as_str()), (kind, "-0.002"));
        let load = &doc.parts()[0];
        let node = |pin: &str| {
            part.pin_places()
                .iter()
                .find(|p| p.0 == pin)
                .and_then(|p| node_at(&doc, p.1))
        };
        assert_eq!(node(ground).as_deref(), Some("0"));
        let driven = node(positive).ok_or("output")?;
        assert_ne!(driven, "0");
        assert_eq!(Some(driven), node_at(&doc, load.pin_places()[0].1));
    }
    Ok(())
}

#[test]
fn incomplete_or_conflicting_generator_assignments_are_rejected() -> std::io::Result<()> {
    let mut symbols = SymbolLibrary::default();
    let mut source = load();
    let voltage = (2, DcDrive::Voltage);
    let mut reject = |change: fn(&mut Schematic)| -> std::io::Result<()> {
        let mut bad = load();
        change(&mut bad);
        assert!(inspect(&bad)?.dc.is_empty());
        assert!(to_native_with_dc(&bad, &mut symbols, &[voltage]).is_err());
        Ok(())
    };
    reject(|s| s.generators[0].wires[0] = 0)?;
    reject(|s| s.generators[0].wires[0] = 20)?;
    reject(|s| s.generators[0].property_block = None)?;
    reject(|s| s.generators[0].name = "r1".into())?;
    reject(|s| s.terminals.clear())?;
    reject(|s| s.terminals[0].symbol = "$TERPOWER".into())?;
    let mut second = source.generators[0].clone();
    second.name = "M5".into();
    second.offset = 60;
    second.id = 5;
    source.generators.push(second);
    for drivers in [
        &[voltage][..],
        &[voltage, voltage],
        &[voltage, (3, DcDrive::Voltage)],
        &[(3, DcDrive::Inject), voltage],
    ] {
        assert!(to_native_with_dc(&source, &mut symbols, drivers).is_err());
    }
    assert!(to_native_with_dc(&source, &mut symbols, &[voltage, (3, DcDrive::Inject)]).is_ok());
    Ok(())
}

#[test]
fn parallel_battery_prevents_a_second_voltage_drive() {
    let mut source = load();
    let load = &mut source.components[0];
    load.device = "BATTERY".into();
    load.reference.text = "BAT1".into();
    load.value.text = "9V".into();
    load.pins[0].name = Some("+".into());
    load.pins[1].name = Some("-".into());
    let mut symbols = SymbolLibrary::default();
    assert!(to_native_with_dc(&source, &mut symbols, &[(2, DcDrive::Voltage)]).is_err());
    assert!(to_native_with_dc(&source, &mut symbols, &[(2, DcDrive::Inject)]).is_ok());
}
