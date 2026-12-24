use super::{Projection, inspect, to_logic_drawing, to_native};
use crate::{netlist, symbol_library::SymbolLibrary};
use tiara_format_pdsprj::Proteus;
use tiara_format_ports::Import;

#[test]
fn public_adder_preserves_signal_contacts() -> Result<(), Box<dyn std::error::Error>> {
    let Some(path) = std::env::var_os("TIARA_PROTEUS_ADDER") else {
        return Ok(());
    };
    let source = Proteus.import(&std::fs::read(path)?)?.schematic()?;
    let report = inspect(&source)?;
    let drawing = report.drawing.as_ref().ok_or("No adder projection")?;
    let mut symbols = SymbolLibrary::default();
    assert!(to_native(&source, &mut symbols).is_err());
    let doc = to_logic_drawing(&source, &mut symbols)?;
    let nets = netlist::nets(&doc);
    assert_eq!(nets.len(), 8);
    assert_eq!(doc.parts().len(), 10);
    for part in &drawing.parts {
        let d = &report.devices[part.device];
        let id = doc
            .parts()
            .iter()
            .find(|p| p.label == part.name)
            .ok_or("Missing part")?
            .id;
        for pin in &d.pins {
            let native = match pin.name {
                "Q0" => "3",
                "Q" => "2",
                "D0" => "0",
                "D1" | "A" => "1",
                "K" => continue,
                _ => return Err("Unknown terminal".into()),
            };
            let index = pin.net.ok_or("No signal")?;
            assert!(
                nets[index].pins.contains(&(id, native.into())),
                "{} {}",
                part.name,
                pin.name
            );
        }
        if let Projection::Switch { high, .. } = part.projection {
            assert!(high);
        }
    }
    Ok(())
}

fn cascade() -> tiara_format_pdsprj::Schematic {
    use tiara_format_pdsprj::{Pin, Terminal};
    let mut source = super::logic_tests::sample("XOR");
    for offset in [40, 50] {
        let mut wire = source.wires[0].clone();
        wire.offset = offset;
        source.wires.push(wire);
    }
    source.components[1].device = "LOGICTOGGLE".into();
    source.components[1].subcircuit.text = "LOGICTOGGLE".into();
    let mut gate = source.components[0].clone();
    gate.offset = 5;
    gate.index = 5;
    gate.reference.text = "U2".into();
    gate.pins[0].wire = 40;
    gate.pins[1].wire = 30;
    source.components.push(gate);
    let led = &mut source.components[3];
    led.device = "LED-RED".into();
    led.reference.text = "D1".into();
    led.value.text = led.device.clone();
    led.subcircuit.text = led.device.clone();
    led.properties.text.clear();
    led.property_block = Some(
        "{MODFILE=LEDA}\n{VF=2V}\n{IMAX=8mA}\n{BV=5V}\n{RS=3}\n{ROFF=10k}\n{TLITMIN=1ms}\n".into(),
    );
    led.pins = [("K", 50), ("A", 40)]
        .map(|(name, wire)| Pin {
            name: Some(name.into()),
            wire,
            number: None,
        })
        .to_vec();
    source.terminals.push(Terminal {
        offset: 6,
        position: [0; 2],
        angle_tenths: 0,
        symbol: "$TERGROUND".into(),
        label: led.properties.clone(),
        wire: 50,
    });
    source
}

#[test]
fn shared_inputs_cross_stages_without_merging() -> Result<(), Box<dyn std::error::Error>> {
    let mut source = cascade();
    source.components.reverse();
    let mut symbols = SymbolLibrary::default();
    assert!(to_native(&source, &mut symbols).is_err());
    let doc = to_logic_drawing(&source, &mut symbols)?;
    let nets = netlist::nets(&doc);
    assert_eq!(nets.len(), 4);
    assert_eq!(nets[0].pins.len(), 3);
    for (name, high) in [("SW2", false), ("SW3", true)] {
        assert_eq!(
            doc.parts()
                .iter()
                .find(|p| p.label == name)
                .and_then(crate::schematic_document::Part::native_switch_high),
            Some(high)
        );
    }
    Ok(())
}

#[test]
fn reject_uncertain_or_noncombinational_circuits() -> std::io::Result<()> {
    use tiara_format_pdsprj::Schematic;
    let reject = |mutate: fn(&mut Schematic)| -> std::io::Result<()> {
        let mut source = cascade();
        mutate(&mut source);
        assert!(inspect(&source)?.drawing.is_none());
        assert!(to_logic_drawing(&source, &mut SymbolLibrary::default()).is_err());
        Ok(())
    };
    reject(|s| {
        s.components[3].pins[0].wire = 40;
        s.components[3].pins[1].wire = 50;
    })?;
    reject(|s| s.components[3].property_block = None)?;
    reject(|s| s.components[1].properties.text.push_str("{STATE=0}\n"))?;
    reject(|s| s.components[0].reference.text = "sw2".into())?;
    reject(|s| s.components[0].pins[1].name = Some("D0".into()))?;
    reject(|s| s.components[4].pins[2].wire = 50)?;
    reject(|s| s.components[0].pins[2].wire = 40)?;
    reject(|s| {
        let mut other = s.components[1].clone();
        other.index = 99;
        other.offset = 99;
        s.components.push(other);
    })?;
    reject(|s| s.terminals[0].symbol = "$TERPOWER".into())?;
    Ok(())
}
