use super::{DcDrive, generator_tests::load, inspect, to_native_reviewed};
use crate::symbol_library::SymbolLibrary;
use tiara_format_pdsprj::{Schematic, Wire};

pub(super) fn divider() -> Schematic {
    let mut s = load();
    let mut rv = s.components[0].clone();
    rv.offset = 60;
    rv.index = 2;
    rv.device = "3059Y-1-103LF".into();
    rv.subcircuit.text.clone_from(&rv.device);
    rv.properties.text = "{MODFILE=POT_LIN}\n{STATE=5}\n{PACKAGE=PRE-MT1.25}\n".into();
    rv.reference.text = "RV1".into();
    rv.value.text = "10K".into();
    rv.pins.push(rv.pins[0].clone());
    for (pin, (name, wire)) in rv.pins.iter_mut().zip([("3", 10), ("1", 20), ("2", 70)]) {
        pin.name = Some(name.into());
        pin.wire = wire;
    }
    s.wires.push(Wire {
        offset: 70,
        label: None,
        points: vec![[1, 2], [4, 2]],
    });
    s.components[0].pins[0].wire = 70;
    s.components.push(rv);
    s
}

#[test]
fn assignments_must_match_an_eligible_part_and_interior_position() {
    let source = divider();
    let convert = |s: &Schematic, settings: &[(usize, u16)]| {
        to_native_reviewed(
            s,
            &mut SymbolLibrary::at(None),
            &[(3, DcDrive::Voltage)],
            settings,
        )
    };
    for settings in [
        &[][..],
        &[(0, 5000)],
        &[(1, 0)],
        &[(1, 10000)],
        &[(1, 1), (1, 5000)],
    ] {
        assert!(convert(&source, settings).is_err());
    }
    for case in 0..5 {
        let mut s = divider();
        let p = &mut s.components[1];
        match case {
            0 => p.pins[0].name = Some("1".into()),
            1 => p.pins[0].number = Some("1".into()),
            2 => p.pins[0].wire = 0,
            3 => p.property_block = Some("{MODFILE=OTHER}".into()),
            _ => s.components[0].reference.text = "rv1_23".into(),
        }
        assert!(inspect(&s).unwrap().wipers.is_empty());
        assert!(convert(&s, &[(1, 5000)]).is_err());
    }
}

#[test]
fn tied_ends_are_parallel_and_bypassed_arms_are_omitted() -> Result<(), Box<dyn std::error::Error>>
{
    for (wire, names) in [
        (20, [Some("RV1_12"), Some("RV1_23")]),
        (70, [Some("RV1_12"), None]),
    ] {
        let mut s = divider();
        s.components[1].pins[0].wire = wire;
        s.components[0].pins[1].wire = 10;
        let inspection = inspect(&s)?;
        let w = &inspection.wipers[&1];
        assert_eq!(w.arms.each_ref().map(Option::as_deref), names);
        let doc = to_native_reviewed(
            &s,
            &mut SymbolLibrary::at(None),
            &[(3, DcDrive::Voltage)],
            &[(1, 2500)],
        )?;
        for (name, value) in [
            ("RV1_12", Some("2500")),
            ("RV1_23", names[1].map(|_| "7500")),
        ] {
            assert_eq!(
                doc.parts()
                    .iter()
                    .find(|p| p.label == name)
                    .map(|p| p.value.as_str()),
                value
            );
        }
    }
    Ok(())
}

#[test]
fn expanded_resistors_count_towards_the_native_limit() -> Result<(), Box<dyn std::error::Error>> {
    let mut s = divider();
    for index in 0..60 {
        let mut r = s.components[0].clone();
        r.offset = 100 + index;
        r.index = index + 100;
        r.reference.text = format!("X{index}");
        s.components.push(r);
    }
    let report = inspect(&s)?;
    assert_eq!(report.devices.len(), 64);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.contains("64 devices"))
    );
    Ok(())
}

#[test]
fn public_clap_switch_wiper_connections() -> Result<(), Box<dyn std::error::Error>> {
    use tiara_format_ports::Import;
    let Some(file) = std::env::var_os("TIARA_PROTEUS_CLAP") else {
        return Ok(());
    };
    let source = tiara_format_pdsprj::Proteus
        .import(&std::fs::read(file)?)?
        .schematic()?;
    let report = inspect(&source)?;
    assert_eq!(report.wipers.len(), 3);
    for (&index, w) in &report.wipers {
        let d = &report.devices[index];
        assert_eq!(w.state, "5");
        assert!(d.model.is_err());
        assert_ne!(w.nets[0], w.nets[1]);
        assert!(w.arms[0].is_some());
        if d.reference == "RV1" {
            assert_eq!(w.nets[0], w.nets[2]);
            assert!(w.arms[1].is_some());
        } else {
            assert!(matches!(d.reference, "RV2" | "RV3"));
            assert_eq!(w.nets[1], w.nets[2]);
            assert!(w.arms[1].is_none());
        }
    }
    Ok(())
}
