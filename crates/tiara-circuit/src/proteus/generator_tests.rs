use super::{DcDrive, inspect, to_native, to_native_with_dc};
use crate::{spice_netlist::node_at, symbol_library::SymbolLibrary};
use tiara_format_pdsprj::{Component, Generator, Label, Pin, Schematic, Terminal, Wire};

pub(super) fn load() -> Schematic {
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

pub(super) fn with_meter() -> Schematic {
    let mut source = load();
    let mut probe = source.components[0].clone();
    probe.offset = 60;
    probe.index = 2;
    probe.device = "$IDC VOLTMETER".into();
    probe.subcircuit.text.clone_from(&probe.device);
    probe.reference.text.clear();
    probe.value.text.clear();
    probe.property_block =
        Some("{MODDLL=READOUT}\n{MODFILE=DCVMETER}\n{STATE=2}\n{LOAD=100M}\n".into());
    probe.pins[0].name = Some("+".into());
    probe.pins[1].name = Some("-".into());
    source.components.push(probe);
    source
}

#[test]
fn meter_names_avoid_later_references_and_shunts_keep_case()
-> Result<(), Box<dyn std::error::Error>> {
    let mut source = with_meter();
    source.generators[0].name = "vm1".into();
    source.components[0].reference.text = "rvm1".into();
    let mut symbols = SymbolLibrary::default();
    for load in ["100M", "100m", ""] {
        source.components[1].property_block = Some(format!(
            "{{MODDLL=READOUT}}\n{{MODFILE=DCVMETER}}\n{{STATE=2}}\n{{LOAD={load}}}\n"
        ));
        let doc = to_native_with_dc(&source, &mut symbols, &[(3, DcDrive::Voltage)])?;
        let vm = doc
            .parts()
            .iter()
            .find(|p| p.label == "VM2")
            .ok_or("Missing probe")?;
        assert_eq!(vm.kind, "Voltmeter");
        let shunt = doc.parts().iter().find(|p| p.label == "RVM2");
        assert_eq!(
            shunt.map(|r| r.value.as_str()),
            (!load.is_empty()).then_some(load)
        );
        if let Some(shunt) = shunt {
            assert_eq!(shunt.kind, "R");
            for ((_, a), (_, b)) in vm.pin_places().iter().zip(shunt.pin_places()) {
                assert_eq!(node_at(&doc, *a), node_at(&doc, b));
            }
        }
    }
    Ok(())
}

#[test]
fn meter_rejects_ambiguous_polarity_invalid_load_and_hidden_extra_device() {
    for case in 0..5 {
        let mut source = with_meter();
        let meter = &mut source.components[1];
        match case {
            0 => meter.pins[0].name = Some("-".into()),
            1 => meter.pins[0].wire = 20,
            2 => {
                meter.property_block =
                    Some("{MODDLL=READOUT}\n{MODFILE=DCVMETER}\n{STATE=2}\n{LOAD=0}\n".into());
            }
            3 => meter.reference.text = "R1".into(),
            _ => {
                for index in 0..60 {
                    let mut part = source.components[0].clone();
                    part.offset = 100 + index;
                    part.index = 100 + index;
                    part.reference.text = format!("X{index}");
                    source.components.push(part);
                }
            }
        }
        let device = source.components.len() + 1;
        assert!(
            to_native_with_dc(
                &source,
                &mut SymbolLibrary::default(),
                &[(device, DcDrive::Voltage)]
            )
            .is_err()
        );
    }
}
