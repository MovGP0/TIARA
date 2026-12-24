use super::inspect;
use tiara_format_pdsprj::{Component, Label, Pin, Schematic, Wire};

pub(super) fn sample(kind: &str) -> Schematic {
    let label = |text: &str| Label {
        text: text.into(),
        position: [0; 2],
        visible: true,
        font: String::new(),
        kind: String::new(),
    };
    let part = |offset, device: &str, primitive: &str, pins: &[(&str, u32)]| Component {
        offset,
        index: offset,
        reference: label(if offset == 1 { "U1" } else { "" }),
        device: device.into(),
        subcircuit: label(device),
        value: label(if offset == 1 { device } else { "" }),
        properties: label(&format!("{{PRIMITIVE=DIGITAL,{primitive}}}\n")),
        property_block: None,
        position: [0; 2],
        angle_tenths: 0,
        pins: pins
            .iter()
            .map(|&(name, wire)| Pin {
                name: Some(name.into()),
                number: Some(String::new()),
                wire,
            })
            .collect(),
    };
    Schematic {
        sheet: "Main".into(),
        terminals: vec![],
        generators: vec![],
        junctions: vec![],
        drawings: vec![],
        default_drawings: vec![],
        wires: [10, 20, 30]
            .map(|offset| Wire {
                offset,
                label: None,
                points: vec![[1, 0], [2, 0]],
            })
            .to_vec(),
        components: vec![
            part(
                1,
                kind,
                &format!("{kind}_2"),
                &[("Q", 30), ("D1", 20), ("D0", 10)],
            ),
            part(2, "LOGICSTATE", "RTDSTATE}\n{STATE=0", &[("Q0", 10)]),
            part(3, "LOGICSTATE", "RTDSTATE}\n{STATE=1", &[("Q0", 20)]),
            part(4, "LOGICPROBE", "RTDPROBE}\n{STATE=0", &[("D0", 30)]),
        ],
    }
}

#[test]
fn gate_preview_uses_pin_names_and_keeps_stale_probe_metadata_separate() -> std::io::Result<()> {
    for (name, expected) in [
        ("AND", [false, false, false, true]),
        ("OR", [false, true, true, true]),
        ("XOR", [false, true, true, false]),
    ] {
        let source = sample(name);
        let report = inspect(&source)?;
        assert_eq!(report.gates.len(), 1);
        let gate = &report.gates[0];
        assert_eq!(gate.device, 0);
        assert_eq!(gate.nets, [0, 1, 2]);
        assert_eq!(gate.inputs, [false, true]);
        assert!(!gate.probe);
        assert_eq!(gate.table, expected);
        assert!(report.issues.is_empty());
        let mut symbols = crate::symbol_library::SymbolLibrary::default();
        let native = super::to_native(&source, &mut symbols).map_err(std::io::Error::other)?;
        assert_eq!(native.parts().len(), 4);
        assert_eq!(crate::netlist::nets(&native).len(), 3);
    }
    Ok(())
}

#[test]
fn gate_preview_requires_complete_metadata_and_direction() -> std::io::Result<()> {
    let reject = |change: fn(&mut [Component])| -> std::io::Result<()> {
        let mut source = sample("XOR");
        change(&mut source.components);
        assert!(inspect(&source)?.gates.is_empty());
        Ok(())
    };
    reject(|c| c[0].pins[0].name = None)?;
    reject(|c| c[0].pins[1].name = Some("D0".into()))?;
    reject(|c| c[0].pins[0].name = Some("!Q".into()))?;
    reject(|c| c[0].properties.text = "{PRIMITIVE=DIGITAL,AND_2}".into())?;
    reject(|c| c[0].property_block = Some("{MODFILE=user}".into()))?;
    reject(|c| c[1].properties.text.push_str("{STATE=1}\n"))?;
    reject(|c| c[1].properties.text = "{PRIMITIVE=DIGITAL,RTDSTATE}\n{STATE=X}".into())?;
    reject(|c| c[3].properties.text = "{PRIMITIVE=DIGITAL,RTDPROBE}".into())?;
    reject(|c| c[1].pins[0].wire = 20)?;
    reject(|c| c[1].pins[0].wire = 0)?;
    reject(|c| {
        c[1].pins[0].wire = 30;
        c[3].pins[0].wire = 10;
    })?;
    Ok(())
}

#[test]
fn public_gates_open_as_native_schematic() -> Result<(), Box<dyn std::error::Error>> {
    use crate::symbol_library::SymbolLibrary;
    use tiara_format_pdsprj::Proteus;
    use tiara_format_ports::Import;
    let Some(path) = std::env::var_os("TIARA_PROTEUS_LOGIC") else {
        return Ok(());
    };
    let source = Proteus.import(&std::fs::read(path)?)?.schematic()?;
    let mut symbols = SymbolLibrary::at(std::env::var_os("TIARA_TINA_HOME").map(Into::into));
    let native = super::to_native(&source, &mut symbols)?;
    assert_eq!(native.parts().len(), 12);
    assert_eq!(crate::netlist::nets(&native).len(), 9);
    Ok(())
}

#[test]
fn reject_collisions_with_generated_input_labels() -> std::io::Result<()> {
    let mut source = sample("XOR");
    source.components[3].reference.text = "u1_d1".into();
    assert!(!inspect(&source)?.issues.is_empty());
    assert!(
        super::to_native(
            &source,
            &mut crate::symbol_library::SymbolLibrary::default()
        )
        .is_err()
    );
    Ok(())
}
