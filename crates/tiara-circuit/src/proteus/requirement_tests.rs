use super::{DcDrive, ModelSource, generator_tests::load, inspect, to_native_with_dc};
use crate::symbol_library::SymbolLibrary;
use tiara_format_pdsprj::{Pin, Schematic};

pub(super) fn pair() -> Schematic {
    let mut s = load();
    let mut unit = s.components[0].clone();
    unit.device = "LM358".into();
    unit.value.text.clone_from(&unit.device);
    unit.subcircuit.text.clone_from(&unit.device);
    unit.property_block=Some("{SPICEMODEL=LM358/NS}\n{SPICELIB=NATOA}\n{SPICEPINS=+IP,-IP,V+,V-,OP}\n{PACKAGE=DIL08}\n{PRIMITIVE=ANALOG,SUBCKT}\n".into());
    for (reference, numbers) in [
        ("U2:A", ["3", "2", "1", "8", "4"]),
        ("U2:B", ["5", "6", "7", "8", "4"]),
    ] {
        unit.index += 1;
        unit.offset += 1;
        unit.reference.text = reference.into();
        unit.pins = ["+IP", "-IP", "OP", "V+", "V-"]
            .into_iter()
            .zip(numbers)
            .map(|(name, n)| Pin {
                name: Some(name.into()),
                number: Some(n.into()),
                wire: if name == "V-" { 20 } else { 10 },
            })
            .collect();
        s.components.push(unit.clone());
    }
    s
}

#[test]
fn units_use_declared_order_and_only_share_physical_pins() {
    let s = pair();
    let view = inspect(&s).unwrap();
    let [group] = view.requirements.as_slice() else {
        panic!("one model")
    };
    assert!(matches!(
        group.source,
        ModelSource::Spice {
            name: "LM358/NS",
            library: "NATOA"
        }
    ));
    assert_eq!(group.units.len(), 2);
    for unit in &group.units {
        assert_eq!(
            view.devices[unit.device].model,
            Err("External model required")
        );
        assert_eq!(
            unit.pins
                .iter()
                .map(|p| (p.role, p.contact, p.shared))
                .collect::<Vec<_>>(),
            [
                ("+IP", Some(0), false),
                ("-IP", Some(1), false),
                ("V+", Some(3), true),
                ("V-", Some(4), true),
                ("OP", Some(2), false)
            ]
        );
    }
    assert!(view.issues.is_empty());
    assert!(to_native_with_dc(&s, &mut SymbolLibrary::at(None), &[(4, DcDrive::Voltage)]).is_err());
}

#[test]
fn never_infer_shared_supplies_from_just_a_name_or_a_net() {
    for case in 0..5 {
        let mut s = pair();
        let b = &mut s.components[2];
        match case {
            0 => b.pins[3].wire = 0,
            1 => b.pins[3].wire = 20,
            2 => b.reference.text = "U3:B".into(),
            3 => b.pins[3].number = Some("9".into()),
            _ => b.reference.text = "U2:A".into(),
        }
        let view = inspect(&s).unwrap();
        assert!(view.requirements[0].units.iter().all(|u| !u.pins[2].shared));
        if matches!(case, 0 | 1 | 4) {
            assert_eq!(view.devices[1].model, Err("Conflicting shared package pin"));
            assert_eq!(view.devices[2].model, Err("Conflicting shared package pin"));
        }
    }
}

#[test]
fn ambiguous_roles_and_declarations_cannot_silently_replace_a_model() {
    for case in 0..5 {
        let mut s = pair();
        let b = &mut s.components[2];
        match case {
            0 => b.pins[2].name = Some("+IP".into()),
            1 => b.pins[2].name = None,
            2 => b.properties.text = "{MODEL=X,Y}".into(),
            3 => b.value.text = "OTHER".into(),
            _ => b
                .property_block
                .as_mut()
                .unwrap()
                .push_str("{SPICELIB=OTHER}\n"),
        }
        let view = inspect(&s).unwrap();
        let units = &view.requirements[0].units;
        if case < 2 {
            assert_eq!(units[1].pins[4].contact, None);
            assert_eq!(
                view.devices[2].model,
                Err("Missing or ambiguous model terminals")
            );
        } else {
            assert_eq!(units.len(), 1);
            assert_eq!(
                view.devices[2].model,
                Err("Ambiguous or unsupported external model declaration")
            );
        }
    }
}

#[test]
fn different_spice_libraries_with_the_same_model_stay_separate() {
    let mut s = pair();
    let b = &mut s.components[2];
    b.property_block = Some(b.property_block.as_ref().unwrap().replace("NATOA", "OTHER"));
    let view = inspect(&s).unwrap();
    assert_eq!(view.requirements.len(), 2);
    assert!(
        view.requirements
            .iter()
            .all(|g| g.units.len() == 1 && g.units[0].pins.iter().all(|p| !p.shared))
    );
}
