use std::io;
use tiara_format_edif::{Edif, Field, Netlist};
use tiara_format_ports::{Export, Import};

fn cycle(model: &Netlist) -> io::Result<()> {
    let mut bytes = Vec::new();
    Edif.export(model, &mut bytes)?;
    assert_eq!(&Edif.import(&bytes)?.netlist()?, model);
    Ok(())
}
#[test]
fn repository_files() -> io::Result<()> {
    for (name, instances, nets, pins) in [
        ("tps40210/TPS40210", 25, 16, 61),
        ("tps54229/tps54229", 13, 9, 30),
        ("tps54240/tps54240", 17, 12, 40),
        ("tps62140/TPS62140", 10, 7, 32),
        ("tps62240/tps62240", 9, 6, 21),
    ] {
        let bytes = std::fs::read(
            std::path::Path::new(env!("TIARA_EXAMPLES")).join(format!("EDIF/{name}.edf")),
        )?;
        let doc = Edif.import(&bytes)?;
        let mut original = Vec::new();
        Edif.export(&doc, &mut original)?;
        assert_eq!(original, bytes);
        let model = doc
            .netlist()
            .map_err(|e| io::Error::other(format!("{name}: {e}")))?;
        assert_eq!(model.instances.len(), instances);
        assert_eq!(model.nets.len(), nets);
        assert_eq!(
            model.nets.iter().map(|n| n.joined.len()).sum::<usize>(),
            pins
        );
        if instances == 25 {
            assert_eq!(model.instances[0].value, "1uF");
            assert_eq!(model.nets[0].name, "3");
            let pin = &model.nets[0].joined[2];
            assert_eq!(pin.instance.as_deref(), Some("U1"));
            assert_eq!(pin.port, "COMP");
            assert_eq!(model.nets[14].joined[0].port, "DIS/EN");
        }
        cycle(&model)?;
    }
    Ok(())
}

const DATA: &str = r#"(EDIF test (edifVersion 2 0 0)(edifLevel 0)(keywordMap(keywordLevel 0))
(library L (edifLevel 0) (technology (numberDefinition))
(cell C (cellType GENERIC) (view V (viewType NETLIST)(interface (port (rename &1 "A% 34 37 %")))))
(cell T (cellType GENERIC) (view V (viewType NETLIST)(interface(port IO))
(contents (instance U (viewRef v (cellRef c)))
(net N (joined (portRef IO)(portRef &1(instanceRef &u))))))))
(design TOP(cellRef T(libraryRef L))) (userData vendor (scale 1 (e 254 -9))))"#;

#[test]
fn editing_retains_unknown_forms_and_order() -> io::Result<()> {
    let mut doc = Edif.import(DATA.as_bytes())?;
    let netlist = doc.netlist()?;
    assert_eq!(netlist.nets[0].joined[1].port, "A\"%");
    assert_eq!(netlist.nets[0].joined[0].instance, None);
    cycle(&netlist)?;
    doc.root.fields[0] = Field::Identifier("Edited".into());
    let mut bytes = Vec::new();
    Edif.export(&doc, &mut bytes)?;
    let parsed = Edif.import(&bytes)?;
    assert_eq!(parsed.root, doc.root);
    assert_eq!(parsed.netlist()?.name, "Edited");
    assert!(String::from_utf8_lossy(&bytes).contains("(scale 1 (e 254 -9))"));
    Ok(())
}

#[test]
fn reject_ambiguous_or_unrepresentable_netlists() -> io::Result<()> {
    for bad in [
        "",
        "(edif)",
        &DATA.replace("2 0 0", "3 0 0"),
        &DATA.replace("34 37", "256"),
        &format!("{DATA}()"),
        &"(".repeat(200),
    ] {
        assert!(Edif.import(bad.as_bytes()).is_err());
    }
    for bad in ["(instanceRef X)", "(instanceRef (member U 0))"] {
        assert!(
            Edif.import(DATA.replace("(instanceRef &u)", bad).as_bytes())?
                .netlist()
                .is_err()
        );
    }
    let mut model = Edif.import(DATA.as_bytes())?.netlist()?;
    let mut out = Vec::new();
    let pin = model.nets[0].joined[0].clone();
    model.nets[0].joined.push(pin);
    assert!(Edif.export(&model, &mut out).is_err());
    assert!(out.is_empty());
    model.nets[0].joined.pop();
    model.instances[0].value = "10Ω".into();
    assert!(Edif.export(&model, &mut out).is_err());
    assert!(out.is_empty());
    Ok(())
}
#[test]
fn ambiguous_scopes_and_non_scalar_data_stay_out_of_the_projection() -> io::Result<()> {
    for malformed in [
        DATA.replace("(port IO)", "(port IO)(port io)"),
        DATA.replace("(viewRef v", "(viewRef Missing"),
        DATA.replace("(instance U", "(netBundle Bundle)(instance U"),
        DATA.replace("(portRef IO)", "(portRef IO)(portRef IO)"),
        DATA.replace("(port IO)", "(port (array IO 4))"),
        DATA.replace("(portRef IO)", "(portRef unknown)"),
        DATA.replace(
            "(instance U",
            "(instance U (viewRef V(cellRef T)))(instance Other",
        ),
    ] {
        let doc = Edif.import(malformed.as_bytes())?;
        assert!(doc.netlist().is_err(), "{malformed}");
    }
    Ok(())
}
