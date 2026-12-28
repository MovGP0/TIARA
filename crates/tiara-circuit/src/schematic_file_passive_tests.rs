use super::{Error, Path, Sheet, decode, decode_container};
use crate::schematic_file::{
    ComponentFault, GROUND_RECORD_TAG, NativeLinearModel, checked, component_label,
    encode_container, passives, properties, stock, validate_write,
};

#[path = "schematic_file_fault_tests.rs"]
mod fault_edits;

fn example(relative: &str) -> Vec<u8> {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).to_path_buf();
    std::fs::read(path.join(relative)).unwrap()
}

#[test]
fn fixture_passives_show_the_nominal_property() {
    for (name, expected) in [
        ("analog/rlc.tsc", ["100", "1n", "1m"]),
        ("analog/numeric.tsc", ["300", "0.000000001", "0.001"]),
        ("analog/legacy.tsc", ["250", "0.0000005", "0.0625"]),
    ] {
        let document = decode(&example(name)).unwrap();
        for (kind, expected) in ["R", "C", "L"].into_iter().zip(expected) {
            let part = document
                .parts()
                .iter()
                .find(|part| part.kind == kind)
                .unwrap();
            assert_eq!(part.value, expected, "{name} {kind}");
        }
    }

    for (name, expected) in [("analog/step.tsc", "1k"), ("analog/tolerance.tsc", "5.1k")] {
        let document = decode(&example(name)).unwrap();
        let resistor = document
            .parts()
            .iter()
            .find(|part| part.kind == "R")
            .unwrap();
        assert_eq!(resistor.value, expected, "{name}");
    }
}

#[test]
fn fixture_energy_storage_records_decode_the_nominal_and_startup_properties() {
    use crate::global_parameters::Bindings;
    use crate::stock_components::{CHARGED_CAPACITOR_TAG, ENERGY_STORING_INDUCTOR_TAG};

    let bindings = Bindings::new(&[]).unwrap();
    for (path, label, kind, tag, nominal, startup) in [
        (
            "analog/charged.tsc",
            "C1",
            "ChargedCapacitor",
            CHARGED_CAPACITOR_TAG,
            160e-9,
            Some(1e-6),
        ),
        (
            "analog/energy-c.tsc",
            "C1",
            "ChargedCapacitor",
            CHARGED_CAPACITOR_TAG,
            1e-6,
            Some(6.0),
        ),
        (
            "analog/energy-l.tsc",
            "L2",
            "EnergyStoringInductor",
            ENERGY_STORING_INDUCTOR_TAG,
            0.52,
            Some(0.1),
        ),
        (
            "analog/preset.tsc",
            "L1",
            "EnergyStoringInductor",
            ENERGY_STORING_INDUCTOR_TAG,
            12.7,
            Some(0.1),
        ),
        (
            "analog/disabled.tsc",
            "C1",
            "ChargedCapacitor",
            CHARGED_CAPACITOR_TAG,
            220e-6,
            None,
        ),
    ] {
        let document = decode(&example(path)).unwrap();
        let part = document
            .parts()
            .iter()
            .find(|part| {
                part.label == label && document.native_component_class(part.id) == Some(tag)
            })
            .unwrap();
        assert_eq!(part.kind, kind, "{path} {label}");
        let NativeLinearModel::Passive(model) =
            part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
        else {
            panic!("{path} {label} should have a passive model");
        };
        assert_eq!(
            part.saved_storage_initial_value(&bindings).unwrap(),
            startup,
            "{path} {label}"
        );
        assert!(
            (model.value(&part.value).unwrap() - nominal).abs() < 1e-12,
            "{path} {label}"
        );
    }
}

#[test]
fn native_energy_storage_nominal_edits_preserve_the_startup_property() {
    use crate::global_parameters::Bindings;
    use crate::stock_components::{CHARGED_CAPACITOR_TAG, ENERGY_STORING_INDUCTOR_TAG};

    let bindings = Bindings::new(&[]).unwrap();
    for (path, label, tag, replacement, expected, startup) in [
        (
            "analog/energy-c.tsc",
            "C1",
            CHARGED_CAPACITOR_TAG,
            "0.000002",
            2e-6,
            6.0,
        ),
        (
            "analog/energy-l.tsc",
            "L2",
            ENERGY_STORING_INDUCTOR_TAG,
            "0.25",
            0.25,
            0.1,
        ),
    ] {
        let mut sheet = Sheet::holding(decode(&example(path)).unwrap());
        let document = sheet.document();
        let id = document
            .parts()
            .iter()
            .find(|part| {
                part.label == label && document.native_component_class(part.id) == Some(tag)
            })
            .unwrap()
            .id;
        sheet.set_value(id, replacement);
        let (encoded, _) = checked::encode(sheet.document()).unwrap();
        let reopened = decode(&encoded).unwrap();
        let part = reopened
            .parts()
            .iter()
            .find(|part| {
                part.label == label && reopened.native_component_class(part.id) == Some(tag)
            })
            .unwrap();
        let NativeLinearModel::Passive(model) =
            part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
        else {
            panic!("{path} {label} should retain its passive model");
        };
        assert!((model.value(&part.value).unwrap() - expected).abs() < 1e-12);
        assert_eq!(
            part.saved_storage_initial_value(&bindings).unwrap(),
            Some(startup)
        );
    }
}

#[test]
fn native_passive_startup_edits_round_trip_without_changing_other_fields() {
    use crate::global_parameters::Bindings;
    use crate::schematic_file::StorageStartup;
    use crate::stock_components::{CHARGED_CAPACITOR_TAG, ENERGY_STORING_INDUCTOR_TAG};

    let bindings = Bindings::new(&[]).unwrap();
    for (path, tag) in [
        ("analog/rlc.tsc", 0x020b),
        ("analog/rlc.tsc", 0x020c),
        ("analog/energy-c.tsc", CHARGED_CAPACITOR_TAG),
        ("analog/energy-l.tsc", ENERGY_STORING_INDUCTOR_TAG),
    ] {
        let source = example(path);
        let original = decode_container(&source).unwrap();
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let part = sheet
            .document()
            .parts()
            .iter()
            .find(|part| sheet.document().native_component_class(part.id) == Some(tag))
            .unwrap()
            .clone();
        let startup = |enabled| StorageStartup {
            enabled,
            value: "2.5m".into(),
        };
        let edit = |sheet: &mut Sheet, enabled| {
            assert!(
                sheet
                    .set_properties_with_parameters_in(
                        part.id,
                        part.label.clone(),
                        part.value.clone(),
                        None,
                        Some(&startup(enabled)),
                        None,
                    )
                    .unwrap()
            );
        };
        edit(&mut sheet, true);
        let edited = sheet
            .document()
            .parts()
            .iter()
            .find(|edited| edited.id == part.id)
            .unwrap()
            .clone();
        assert_ne!(part, edited);
        sheet.undo();
        assert!(sheet.document().parts().contains(&part));
        sheet.redo();
        assert!(sheet.document().parts().contains(&edited));

        for enabled in [true, false] {
            if !enabled {
                edit(&mut sheet, false);
            }
            let (encoded, _) = checked::encode(sheet.document()).unwrap();
            let reopened = decode(&encoded).unwrap();
            let reopened_part = reopened
                .parts()
                .iter()
                .find(|candidate| {
                    candidate.label == part.label
                        && reopened.native_component_class(candidate.id) == Some(tag)
                })
                .unwrap();
            assert_eq!(reopened_part.value, part.value);
            assert_eq!(
                reopened_part.native_storage_startup().unwrap().enabled,
                enabled
            );
            assert!(matches!(
                reopened_part.native_linear_model,
                Some(Ok(NativeLinearModel::Passive(_)))
            ));
            assert_eq!(
                reopened_part
                    .saved_storage_initial_value(&bindings)
                    .unwrap(),
                enabled.then_some(0.0025)
            );

            let saved = decode_container(&encoded).unwrap();
            assert_only_startup_changed(&original.records, &saved.records, tag, &part.label);
        }
    }
}

#[test]
fn native_passive_startup_round_trips_with_secondary_properties() {
    use crate::schematic_file::StorageStartup;

    // RPar, RSer and component temperatures survive independent startup edits.
    for (path, label, tag, unsupported) in [
        ("analog/secondary.tsc", "C3", 0x020b, None),
        ("analog/secondary.tsc", "L1", 0x020c, None),
        ("analog/temperature.tsc", "C18", 0x020b, None),
        ("analog/temperature.tsc", "Linj", 0x020c, None),
        ("analog/fault.tsc", "C1", 0x020b, None),
        (
            "analog/fault.tsc",
            "C1",
            0x020b,
            Some("component fault state"),
        ),
    ] {
        let mut original = decode_container(&example(path)).unwrap();
        if unsupported.is_some() {
            let record = original.records.iter_mut().find(|r| r.tag == tag).unwrap();
            *record.data.last_mut().unwrap() = 0xff;
        }
        let source = encode_container(&original).unwrap();
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let part = sheet
            .document()
            .parts()
            .iter()
            .find(|part| {
                part.label == label && sheet.document().native_component_class(part.id) == Some(tag)
            })
            .unwrap()
            .clone();
        let compiled = format!("{:?}", part.native_linear_model);
        let reason = part.native_linear_model.as_ref().unwrap().as_ref().err();
        if let Some(unsupported) = unsupported {
            assert!(
                reason.is_some_and(|reason| reason.contains(unsupported)),
                "{path} {label}: {reason:?}"
            );
        } else {
            assert!(reason.is_none(), "{path} {label}: {reason:?}");
        }
        let preset = StorageStartup {
            enabled: true,
            value: "0.125".into(),
        };
        assert_ne!(part.native_storage_startup().as_ref().unwrap(), &preset);
        assert!(
            sheet
                .set_properties_with_parameters_in(
                    part.id,
                    part.label.clone(),
                    part.value.clone(),
                    None,
                    Some(&preset),
                    None,
                )
                .unwrap()
        );

        let (encoded, _) = checked::encode(sheet.document()).unwrap();
        let saved = decode_container(&encoded).unwrap();
        assert_only_startup_changed(&original.records, &saved.records, tag, label);
        let reopened = decode(&encoded).unwrap();
        let part = reopened
            .parts()
            .iter()
            .find(|part| {
                part.label == label && reopened.native_component_class(part.id) == Some(tag)
            })
            .unwrap();
        assert_eq!(part.native_storage_startup(), Some(preset));
        // The startup edit leaves the nominal value and losses untouched.
        assert_eq!(format!("{:?}", part.native_linear_model), compiled);
        if let Some(reason) = reason {
            assert!(
                crate::spice_netlist::of(&reopened, path)
                    .wanting
                    .contains(&format!("{label}: {reason}")),
                "{path} {label}: missing simulation diagnostic"
            );
        }
    }
}

#[test]
fn malformed_native_storage_fields_have_no_editable_preset() {
    let tag = 0x020b;
    let revision = stock::VERSION;
    let body = stock::body(tag, "test", 0, false, "1u", |_| Ok(1e-6), None).unwrap();
    let range = passives::startup_range(tag, revision, &body).unwrap();

    assert!(
        passives::read(tag, revision, &body[..range.end])
            .1
            .startup
            .is_none()
    );
    let mut unknown_option = body;
    unknown_option[range.start + 9] = 3;
    assert!(
        passives::read(tag, revision, &unknown_option)
            .1
            .startup
            .is_none()
    );
    assert!(passives::startup_range(tag, revision, &unknown_option).is_none());
}

fn assert_only_startup_changed(
    original: &[crate::schematic_file::NativeRecord],
    saved: &[crate::schematic_file::NativeRecord],
    tag: u16,
    label: &str,
) {
    assert_eq!(original.len(), saved.len());
    for (before, after) in original.iter().zip(saved) {
        assert_eq!((before.tag, before.version), (after.tag, after.version));
        if before.tag == tag && component_label(before.version, &before.data).unwrap().0 == label {
            let without_startup = |data: &[u8]| {
                let (_, body) = component_label(before.version, data).unwrap();
                let field = passives::startup_range(tag, before.version, &data[body..]).unwrap();
                [&data[..body + field.start], &data[body + field.end..]].concat()
            };
            assert_eq!(without_startup(&before.data), without_startup(&after.data));
        } else {
            assert_eq!(before.data, after.data);
        }
    }
}

#[test]
fn native_passive_edits_update_the_binary_scalar_and_expression() {
    let source = example("analog/rlc.tsc");
    let original = decode_container(&source).unwrap();
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let changes = [
        ("R", 0x020a, 104, b"100".as_slice(), "2.2k", 2_200.0_f64),
        ("C", 0x020b, 110, b"1n".as_slice(), "47p", 47e-12),
        ("L", 0x020c, 105, b"1m".as_slice(), "9m", 9.0 / 1_000.0),
    ];
    for (kind, _, _, _, value, _) in changes {
        let id = sheet
            .document()
            .parts()
            .iter()
            .find(|part| part.kind == kind)
            .unwrap()
            .id;
        sheet.rename(id, format!("Edited{kind}"));
        sheet.set_value(id, value);
    }
    let (encoded, _) = checked::encode(sheet.document()).unwrap();
    let saved = decode_container(&encoded).unwrap();
    assert_eq!(original.records.len(), saved.records.len());
    for (before, after) in original.records.iter().zip(saved.records.iter()) {
        assert_eq!((before.tag, before.version), (after.tag, after.version));
        if let Some((kind, _, offset, old_text, value, number)) = changes
            .iter()
            .copied()
            .find(|change| change.1 == before.tag)
        {
            let (_, before_label_end) = component_label(before.version, &before.data).unwrap();
            let (_, after_label_end) = component_label(after.version, &after.data).unwrap();
            let before = &before.data[before_label_end..];
            let after = &after.data[after_label_end..];
            assert_eq!(&after[..offset], &before[..offset], "{kind} header");
            let mut field = number.to_le_bytes().to_vec();
            field.extend(u16::try_from(value.len() + 1).unwrap().to_le_bytes());
            field.extend(value.bytes());
            field.push(0);
            assert_eq!(
                &after[offset..offset + field.len()],
                &field,
                "{kind} property"
            );
            assert_eq!(
                &after[offset + field.len()..],
                &before[offset + 8 + 2 + old_text.len() + 1..],
                "{kind} parameter tail"
            );
        } else {
            assert_eq!(before.data, after.data);
        }
    }

    let document = decode(&encoded).unwrap();
    for (kind, _, _, _, value, _) in changes {
        let part = document
            .parts()
            .iter()
            .find(|part| part.kind == kind)
            .unwrap();
        assert_eq!(part.value, value);
    }
}

#[test]
fn native_numeric_only_records_keep_the_version_and_parameter_tail() {
    let source = example("analog/numeric.tsc");
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let id = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "R")
        .unwrap()
        .id;
    sheet.set_value(id, "1k");
    assert_eq!(
        validate_write(&sheet),
        Err(Error::NativePassiveDecimalRequired)
    );
    sheet.set_value(id, "1000");
    let (encoded, _) = checked::encode(sheet.document()).unwrap();
    let resistor = |bytes: &[u8]| {
        let record = decode_container(bytes)
            .unwrap()
            .records
            .into_iter()
            .find(|record| record.tag == 0x020a)
            .unwrap();
        assert_eq!(record.version, 0x42);
        let (_, label_end) = component_label(record.version, &record.data).unwrap();
        (record.data, label_end + 104)
    };
    let (before, at) = resistor(&source);
    let (after, after_at) = resistor(&encoded);
    assert_eq!(at, after_at);
    assert_eq!(&before[at..at + 8], &300.0_f64.to_le_bytes());
    assert_eq!(&after[at..at + 8], &1000.0_f64.to_le_bytes());
    assert_eq!(&before[..at], &after[..at]);
    assert_eq!(&before[at + 8..], &after[at + 8..]);
}

#[test]
fn native_property_keeps_original_expression_text_with_its_cached_number() {
    let mut field = 1_500.0_f64.to_le_bytes().to_vec();
    field.extend(b"\x0c\0(1k + Gain)\0\xff");
    let value = properties::NominalValue::read(0x44, &field).unwrap();
    assert_eq!(value.display_text(), "(1k + Gain)");
    let source = example("analog/rlc.tsc");
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let resistor = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "R")
        .unwrap()
        .id;
    sheet.set_value(resistor, "3 * my_param");
    assert!(
        matches!(validate_write(&sheet), Err(Error::NativeValueExpression(reason)) if reason.contains("my_param"))
    );
}

#[test]
fn legacy_numeric_passive_models_use_the_cached_electrical_value() {
    for (file, values, stores_preset) in [
        ("analog/numeric.tsc", [300.0_f64, 1e-9, 1e-3], true),
        ("analog/legacy.tsc", [250.0, 5e-7, 0.0625], false),
    ] {
        let document = decode(&example(file)).unwrap();
        for (kind, expected) in ["R", "C", "L"].into_iter().zip(values) {
            let part = document
                .parts()
                .iter()
                .find(|part| part.kind == kind)
                .unwrap();
            let NativeLinearModel::Passive(model) =
                part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
            else {
                panic!("{file}: expected passive model for {kind}");
            };
            assert_eq!(
                model.value(&part.value).unwrap().to_bits(),
                expected.to_bits()
            );
            assert_eq!(
                part.native_storage_startup().is_some(),
                stores_preset && kind != "R"
            );
        }
    }
}

#[test]
fn legacy_numeric_startup_edits_preserve_the_envelope() {
    for (path, label, revision, tag, initial) in [
        ("analog/legacy-34-c2.tsc", "C2", 0x34, 0x020b, 0.0),
        ("analog/legacy-35-cf.tsc", "Cf", 0x35, 0x020b, 12.0),
        ("analog/legacy-36-cc1.tsc", "Cc1", 0x36, 0x020b, 0.42),
        ("analog/legacy-37-l1.tsc", "L1", 0x37, 0x020c, 0.25),
        ("analog/legacy-39-c14.tsc", "C14", 0x39, 0x020b, 5.0),
        ("analog/legacy-39-l1.tsc", "L1", 0x39, 0x020c, 9.5),
    ] {
        check_legacy_startup_envelope(path, label, revision, tag, initial);
    }
}

fn check_legacy_startup_envelope(path: &str, label: &str, revision: u16, tag: u16, initial: f64) {
    use crate::global_parameters::Bindings;
    use crate::schematic_file::StorageStartup;

    let bindings = Bindings::new(&[]).unwrap();
    let source = example(path);
    let original = decode_container(&source).unwrap();
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let find_part = |document: &crate::schematic_document::Document| {
        document
            .parts()
            .iter()
            .find(|part| {
                part.label == label && document.native_component_class(part.id) == Some(tag)
            })
            .unwrap()
            .clone()
    };
    let part = find_part(sheet.document());
    assert_eq!(
        part.saved_storage_initial_value(&bindings).unwrap(),
        Some(initial),
        "{path} {label}"
    );
    assert!(!part.native_storage_startup_can_disable());
    let edit = |sheet: &mut Sheet, enabled| {
        let startup = StorageStartup {
            enabled,
            value: "125m".into(),
        };
        sheet.set_properties_with_parameters_in(
            part.id,
            part.label.clone(),
            part.value.clone(),
            None,
            Some(&startup),
            None,
        )
    };
    assert!(edit(&mut sheet, false).is_err());
    assert_eq!(find_part(sheet.document()), part);
    assert!(edit(&mut sheet, true).unwrap());
    let (encoded, _) = checked::encode(sheet.document()).unwrap();

    let saved = decode_container(&encoded).unwrap();
    assert_only_startup_changed(&original.records, &saved.records, tag, label);
    let record = saved
        .records
        .iter()
        .find(|record| {
            record.tag == tag && component_label(record.version, &record.data).unwrap().0 == label
        })
        .unwrap();
    assert_eq!(record.version, revision);
    let (_, after_label) = component_label(record.version, &record.data).unwrap();
    let body = &record.data[after_label..];
    let range = passives::startup_range(tag, revision, body).unwrap();
    assert_eq!(&body[range.end - 8..range.end], &0.125_f64.to_le_bytes());

    let edited = find_part(&decode(&encoded).unwrap());
    assert_eq!(
        edited.saved_storage_initial_value(&bindings).unwrap(),
        Some(0.125)
    );
    assert_eq!(edited.value, part.value);
    let compiled_value =
        |part: &crate::schematic_document::Part| match part.native_linear_model.as_ref().unwrap() {
            Ok(NativeLinearModel::Passive(model)) => model.value(&part.value).map(f64::to_bits),
            Err(reason) => Err(*reason),
            _ => panic!("{path}: expected a passive model for {label}"),
        };
    assert_eq!(compiled_value(&edited), compiled_value(&part));
}

#[test]
fn native_nondefault_model_fields_report_the_parameter() {
    let source = example("analog/rlc.tsc");
    let container = decode_container(&source).unwrap();
    for (tag, offset, field, patch, message) in [
        (0x020a, 104, 35, vec![2], "component temperature mode"),
        (0x020a, 104, 102, vec![0xff], "component fault state"),
        // Only options 0 (finite) and 1 (infinite) select an RPar mode.
        (0x020b, 110, 27, vec![2], "native passive model layout"),
    ] {
        let record = container
            .records
            .iter()
            .find(|record| record.tag == tag)
            .unwrap();
        let (_, after_label) = component_label(record.version, &record.data).unwrap();
        let mut header = record.data[after_label..].to_vec();
        header[offset + field..offset + field + patch.len()].copy_from_slice(&patch);
        assert!(
            passives::read(tag, record.version, &header)
                .0
                .unwrap_err()
                .contains(message)
        );
    }
}

#[test]
fn all_passive_classes_decode_only_verified_terminal_faults() {
    use crate::stock_components::{CHARGED_CAPACITOR_TAG, ENERGY_STORING_INDUCTOR_TAG};

    for tag in [
        0x020a,
        0x020b,
        0x020c,
        CHARGED_CAPACITOR_TAG,
        ENERGY_STORING_INDUCTOR_TAG,
    ] {
        let mut body = stock::body(tag, "test", 0, false, "1m", |_| Ok(1e-3), None).unwrap();
        let (_, original) = passives::read(tag, stock::VERSION, &body);
        assert_eq!(original.startup.is_some(), tag != 0x020a);
        let last = body.len() - 1;
        // The property state preceding the fault is independent of the mode.
        for state in [0, 1] {
            body[last - 1] = state;
            for (byte, expected) in [
                (0, ComponentFault::Normal),
                (1, ComponentFault::Open),
                (2, ComponentFault::Short),
            ] {
                body[last] = byte;
                let (model, fields) = passives::read(tag, stock::VERSION, &body);
                assert_eq!(model.unwrap().fault(), expected);
                assert_eq!(fields, original);
            }
        }
        for unknown in [3, 0xff] {
            body[last] = unknown;
            let (model, fields) = passives::read(tag, stock::VERSION, &body);
            assert_eq!(model, Err("its component fault state is unsupported"));
            assert_eq!(fields, original);
        }
        assert!(
            passives::read(tag, stock::VERSION, &body[..last])
                .0
                .is_err()
        );
        body[last] = 1;
        body.push(2);
        assert!(passives::read(tag, stock::VERSION, &body).0.is_err());
    }
}

#[test]
fn nominal_edits_preserve_the_original_fault_byte() {
    for (byte, expected) in [(1, ComponentFault::Open), (2, ComponentFault::Short)] {
        let mut container = decode_container(&example("analog/rlc.tsc")).unwrap();
        for record in &mut container.records {
            if passives::is_passive(record.tag) {
                *record.data.last_mut().unwrap() = byte;
            }
        }
        let source = encode_container(&container).unwrap();
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        for kind in ["R", "C", "L"] {
            let id = sheet
                .document()
                .parts()
                .iter()
                .find(|p| p.kind == kind)
                .unwrap()
                .id;
            sheet.set_value(id, "2");
        }
        let (encoded, _) = checked::encode(sheet.document()).unwrap();
        let reopened = decode(&encoded).unwrap();
        for kind in ["R", "C", "L"] {
            let part = reopened.parts().iter().find(|p| p.kind == kind).unwrap();
            let Some(Ok(NativeLinearModel::Passive(model))) = &part.native_linear_model else {
                panic!("Missing passive after editing {kind}");
            };
            assert_eq!(part.value, "2");
            assert_eq!(model.fault(), expected);
        }
    }
}

#[test]
fn fault_resistance_noise_uses_device_temperature_without_nominal_coefficients() {
    use crate::global_parameters::Bindings;

    let tag = 0x020a;
    for (absolute, expected) in [(false, 34_f64), (true, 7_f64)] {
        let mut body = stock::body(tag, "test", 0, false, "1m", |_| Ok(1e-3), None).unwrap();
        // Skip the nominal, tolerance and maximum power. Replace the mode,
        // degrees and first coefficient with a deliberately unbound TC.
        let at = passives::nominal_offset(tag, stock::VERSION, &body).unwrap() + 13 + 5 + 13;
        let mut fields = vec![0, u8::from(absolute), 0];
        fields.extend(saved_field(7., None, b"7\0"));
        fields.push(0);
        fields.extend(saved_field(0., None, b"MISSING_TC\0"));
        body.splice(at..at + 2 + 2 * 13, fields);
        *body.last_mut().unwrap() = 1;
        let model = passives::read(tag, stock::VERSION, &body).0.unwrap();
        let bindings = Bindings::default();
        assert!(model.at_temperature(1., 27., &bindings).is_err());
        assert_eq!(
            model.celsius(27., &bindings).unwrap().to_bits(),
            expected.to_bits()
        );
    }
}

#[test]
fn native_saved_passive_values_use_the_signed_terminal_order() {
    use crate::schematic_document::{Document, Pin, Point};
    use crate::spice_netlist::{self, Analysis, TransientInitialState};

    let pins = |x| {
        vec![
            Pin::new("1", Point::new(x, 0)),
            Pin::new("2", Point::new(1 - x, 0)),
        ]
    };
    let ground_pins = vec![Pin::new("1", Point::new(0, 0))];
    let (source, _) = checked::encode(Sheet::default().document()).unwrap();
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let ground = sheet.place_pinned("GND", Point::new(0, 0), ground_pins.clone());
    sheet.load_native_identity(ground, GROUND_RECORD_TAG, ground_pins, true);

    let mut ambiguous = None;
    for (tag, name, first, offset, number, expression) in [
        (0x020b, "C", 0, 33, -0.75_f64, b"-750m\0".as_slice()),
        (0x020c, "L", 1, 32, -0.0025_f64, b"-2.5m\0".as_slice()),
    ] {
        let value = "1m";
        let mut body = stock::body(tag, "test", 0, false, value, |_| Ok(1e-3), None).unwrap();
        // Offsets from the nominal value include tolerance and the preceding
        // 0x47 resistance property, which has an option byte only for C.
        let at = passives::nominal_offset(tag, stock::VERSION, &body).unwrap() + offset;
        assert_eq!(
            &body[at..at + 13],
            &[0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, b'0', 0]
        );
        let mut field = number.to_le_bytes().to_vec();
        field.push(0);
        field.extend(u16::try_from(expression.len()).unwrap().to_le_bytes());
        field.extend(expression);
        body.splice(at..at + 13, field);

        let terminals = pins(first);
        let id = sheet.place_pinned_with_value(name, Point::new(0, 0), terminals.clone(), value);
        sheet.load_native_identity(id, tag, terminals, true);
        let (model, fields) = passives::read(tag, stock::VERSION, &body);
        sheet.load_native_properties(id, model.map(NativeLinearModel::Passive), fields);
        if name == "C" {
            body[at + 8] = 1;
            ambiguous = Some((id, passives::read(tag, stock::VERSION, &body)));
        }
    }

    let run = |document: &Document, initial_state| {
        spice_netlist::native_transient(
            document,
            "Native startup values",
            Analysis::TransientConfigured {
                step: "1u".into(),
                start: "0".into(),
                stop: "1m".into(),
                max_step: None,
                initial_state,
                integration: None,
            },
        )
    };
    assert_eq!(
        run(sheet.document(), TransientInitialState::Saved)
            .unwrap()
            .lines,
        ["C1 0 1 1e-3 IC=-7.5e-1", "L1 1 0 1e-3 IC=-2.5e-3"]
    );
    assert!(
        spice_netlist::require_discharged(sheet.document())
            .is_err_and(|error| error.contains("initial condition"))
    );
    let (id, (model, fields)) = ambiguous.unwrap();
    sheet.load_native_properties(id, model.map(NativeLinearModel::Passive), fields);
    let capacitor = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.id == id)
        .unwrap();
    assert!(capacitor.native_storage_startup().is_none());
    assert!(
        run(sheet.document(), TransientInitialState::Saved)
            .unwrap_err()
            .contains("C1: its saved initial capacitor voltage has an unsupported option")
    );
    for state in [
        TransientInitialState::Zero,
        TransientInitialState::OperatingPoint,
    ] {
        assert_eq!(
            run(sheet.document(), state).unwrap().lines,
            ["C1 0 1 1e-3", "L1 1 0 1e-3"]
        );
    }
}

/// A saved scalar property: binary64, optional mode byte, counted expression.
fn saved_field(number: f64, option: Option<u8>, expression: &[u8]) -> Vec<u8> {
    let mut field = number.to_le_bytes().to_vec();
    field.extend(option);
    field.extend(u16::try_from(expression.len()).unwrap().to_le_bytes());
    field.extend(expression);
    field
}

#[test]
fn native_passive_temperature_scales_storage_after_parameter_steps() {
    use crate::global_parameters::{Bindings, GlobalParameterRow};

    for (tag, absolute) in [(0x020b, false), (0x020c, true)] {
        let mut bytes = stock::body(tag, "test", 0, false, "1m", |_| Ok(1e-3), None).unwrap();
        let range = passives::startup_range(tag, stock::VERSION, &bytes).unwrap();
        // Resolve the named coefficient on every trial, ignoring the stale
        // cached value. Keep the two ratings and the startup field intact.
        let mut fields = vec![0, u8::from(absolute)];
        for (number, expression) in [(7., "7\0"), (0.25, "TCVAR\0"), (-1e-5, "-10u\0")] {
            fields.push(0);
            fields.extend(saved_field(number, None, expression.as_bytes()));
        }
        bytes.splice(range.end..range.end + 2 + 3 * 13, fields);
        let (model, fields) = passives::read(tag, stock::VERSION, &bytes);
        let model = model.unwrap();
        assert!(fields.startup.is_some());
        assert!(
            model
                .at_temperature(1e-3, 27., &Bindings::default())
                .unwrap_err()
                .contains("linear temperature coefficient")
        );
        for (ambient, linear) in [(0_f64, 0.001), (60., -0.002)] {
            let bindings =
                Bindings::new(&[GlobalParameterRow::new("TCVAR", linear.to_string(), true)])
                    .unwrap();
            let local = if absolute { 7. } else { ambient + 7. };
            let delta = local - 27.;
            let factor = delta.mul_add(linear, 1.) - delta.powi(2) / 100_000.;
            for step in [None, Some(0.005)] {
                let nominal = model.value_with("3m", &bindings, step).unwrap();
                let (effective, degrees) =
                    model.at_temperature(nominal, ambient, &bindings).unwrap();
                assert!((degrees - local).abs() < 1e-12);
                let expected = step.unwrap_or(0.003) * factor;
                assert!((effective - expected).abs() < 1e-14);
            }
        }
    }
}

/// A stock "1m" capacitor or inductor with a replaced `RPar` or `RSer` and,
/// optionally, an enabled startup value.
fn lossy(
    tag: u16,
    (number, option, expression): (f64, Option<u8>, &[u8]),
    startup: Option<(f64, &[u8])>,
) -> Vec<u8> {
    let mut body = stock::body(tag, "test", 0, false, "1m", |_| Ok(1e-3), None).unwrap();
    let nominal = passives::nominal_offset(tag, stock::VERSION, &body).unwrap();
    // The startup field follows the loss field, so patch it first.
    if let Some((value, text)) = startup {
        let at = nominal + if tag == 0x020b { 33 } else { 32 };
        assert_eq!(
            &body[at..at + 13],
            &[0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, b'0', 0]
        );
        body.splice(at..at + 13, saved_field(value, Some(0), text));
    }
    // Nominal "1m" (13 bytes), tolerance, distribution and the state byte.
    let at = nominal + 19;
    let default: &[u8] = if tag == 0x020b {
        &[0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 0, b'0', 0]
    } else {
        &[0, 0, 0, 0, 0, 0, 0, 0, 2, 0, b'0', 0]
    };
    assert_eq!(&body[at..at + default.len()], default);
    body.splice(
        at..at + default.len(),
        saved_field(number, option, expression),
    );
    body
}

/// The resolved `RPar` and `RSer`, as bit patterns for exact comparison.
fn resolved_losses(tag: u16, body: &[u8]) -> [Result<Option<u64>, String>; 2] {
    let bindings = crate::global_parameters::Bindings::new(&[]).unwrap();
    let model = passives::read(tag, stock::VERSION, body).0.unwrap();
    [
        model.parallel_resistance(&bindings),
        model.series_resistance(&bindings),
    ]
    .map(|ohms| ohms.map(|ohms| ohms.map(f64::to_bits)))
}

#[test]
fn native_capacitor_leakage_and_inductor_winding_resistance_resolve_independently() {
    let ohms = |value: f64| -> Result<Option<u64>, String> { Ok(Some(value.to_bits())) };
    let resolve = |tag, loss| resolved_losses(tag, &lossy(tag, loss, None));
    assert_eq!(
        resolve(0x020b, (2200.0, Some(0), b"2.2k\0".as_slice())),
        [ohms(2200.0), Ok(None)]
    );
    assert_eq!(
        resolve(0x020c, (4.7, None, b"4.7\0".as_slice())),
        [Ok(None), ohms(4.7)]
    );
    // The infinite mode ignores the stale cached resistance and its text.
    assert_eq!(
        resolve(0x020b, (5.0, Some(1), b"5\0".as_slice())),
        [Ok(None), Ok(None)]
    );
    // An explicit resistance of at least 1e30 Ω is the open circuit.
    assert_eq!(
        resolve(0x020b, (1e30, Some(0), b"1e30\0".as_slice())),
        [Ok(None), Ok(None)]
    );
    // Stock defaults are ideal: an infinite RPar and a zero RSer.
    for tag in [0x020a, 0x020b, 0x020c] {
        let body = stock::body(tag, "test", 0, false, "1m", |_| Ok(1e-3), None).unwrap();
        assert_eq!(
            resolved_losses(tag, &body),
            [Ok(None), Ok(None)],
            "{tag:#x}"
        );
    }
}

#[test]
fn invalid_native_loss_fields_are_refused_with_the_parameter() {
    const RPAR: &str = "parallel resistance (RPar)";
    const RSER: &str = "series resistance (RSer)";
    for (tag, loss, field) in [
        (0x020b, (0.0, Some(0), b"0\0".as_slice()), RPAR),
        (0x020b, (-1.0, Some(0), b"-1\0".as_slice()), RPAR),
        (0x020b, (3.0, Some(0), b"missing_rpar\0".as_slice()), RPAR),
        (0x020c, (-1.0, None, b"-1\0".as_slice()), RSER),
        (0x020c, (f64::NAN, None, b"\0".as_slice()), RSER),
        (0x020c, (3.0, None, b"missing_rser\0".as_slice()), RSER),
    ] {
        let [parallel, series] = resolved_losses(tag, &lossy(tag, loss, None));
        let (error, ideal) = if tag == 0x020b {
            (parallel.unwrap_err(), series)
        } else {
            (series.unwrap_err(), parallel)
        };
        assert!(error.contains(field), "{tag:#x} {loss:?}: {error}");
        assert_eq!(ideal, Ok(None));
    }
    // Only modes 0 and 1 are defined; anything else is an unknown layout.
    let body = lossy(0x020b, (2200.0, Some(2), b"2.2k\0".as_slice()), None);
    let (model, fields) = passives::read(0x020b, stock::VERSION, &body);
    assert!(model.unwrap_err().contains("model layout"));
    assert!(fields.startup.is_none());
}

#[test]
fn native_lossy_rc_and_rl_keep_their_names_terminals_and_startup_values() {
    use crate::schematic_document::{Document, Pin, Point};
    use crate::spice_netlist::{self, Analysis, TransientInitialState};

    let pins = |x| {
        vec![
            Pin::new("1", Point::new(x, 0)),
            Pin::new("2", Point::new(1 - x, 0)),
        ]
    };
    let ground_pins = vec![Pin::new("1", Point::new(0, 0))];
    let (source, _) = checked::encode(Sheet::default().document()).unwrap();
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let ground = sheet.place_pinned("GND", Point::new(0, 0), ground_pins.clone());
    sheet.load_native_identity(ground, GROUND_RECORD_TAG, ground_pins, true);

    let mut ids = Vec::new();
    for (tag, name, first, loss, startup) in [
        (
            0x020b,
            "C",
            0,
            (2200.0, Some(0), b"2.2k\0".as_slice()),
            (-0.75, b"-750m\0".as_slice()),
        ),
        (
            0x020c,
            "L",
            1,
            (4.7, None, b"4.7\0".as_slice()),
            (-0.0025, b"-2.5m\0".as_slice()),
        ),
    ] {
        let body = lossy(tag, loss, Some(startup));
        let terminals = pins(first);
        let id = sheet.place_pinned_with_value(name, Point::new(0, 0), terminals.clone(), "1m");
        sheet.load_native_identity(id, tag, terminals, true);
        let (model, fields) = passives::read(tag, stock::VERSION, &body);
        sheet.load_native_properties(id, model.map(NativeLinearModel::Passive), fields);
        ids.push(id);
    }
    let (c, l) = (ids[0].number(), ids[1].number());

    let run = |document: &Document, initial_state| {
        spice_netlist::native_transient(
            document,
            "Native lossy storage",
            Analysis::TransientConfigured {
                step: "1u".into(),
                start: "0".into(),
                stop: "1m".into(),
                max_step: None,
                initial_state,
                integration: None,
            },
        )
    };
    // The leak spans the capacitor terminals. The winding resistance sits
    // between terminal 1 and the inductor, which keeps its name, its
    // terminal-ordered startup current and the full terminal current.
    assert_eq!(
        run(sheet.document(), TransientInitialState::Saved)
            .unwrap()
            .lines,
        [
            "C1 0 1 1e-3 IC=-7.5e-1".to_owned(),
            format!("R_TIARA_RPAR_{c} 0 1 2.2e3"),
            format!("L1 tiara_rser_{l} 0 1e-3 IC=-2.5e-3"),
            format!("R_TIARA_RSER_{l} 1 tiara_rser_{l} 4.7e0"),
        ]
    );
    assert_eq!(
        run(sheet.document(), TransientInitialState::Zero)
            .unwrap()
            .lines,
        [
            "C1 0 1 1e-3".to_owned(),
            format!("R_TIARA_RPAR_{c} 0 1 2.2e3"),
            format!("L1 tiara_rser_{l} 0 1e-3"),
            format!("R_TIARA_RSER_{l} 1 tiara_rser_{l} 4.7e0"),
        ]
    );

    // A nonpositive leak refuses the deck instead of shorting the capacitor.
    let body = lossy(0x020b, (-5.0, Some(0), b"-5\0".as_slice()), None);
    let (model, fields) = passives::read(0x020b, stock::VERSION, &body);
    sheet.load_native_properties(ids[0], model.map(NativeLinearModel::Passive), fields);
    let error = run(sheet.document(), TransientInitialState::Zero).unwrap_err();
    assert!(
        error.contains("C1: its parallel resistance (RPar) must be finite and positive"),
        "{error}"
    );
}

#[test]
fn native_symmetric_tolerances_are_percentages_and_survive_nominal_edits() {
    // The resistor help gives a 5% default. The difference amplifier's
    // separate +/-1% parameter sweep does not replace that component field.
    let path = "analog/tolerance.tsc";
    let mut sheet = Sheet::holding(decode(&example(path)).unwrap());
    let id = sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.label == "R1")
        .unwrap()
        .id;
    let tolerance = |doc: &crate::schematic_document::Document| {
        doc.parts()
            .iter()
            .find(|p| p.label == "R1")
            .unwrap()
            .native_tolerance_percent()
    };
    assert_eq!(tolerance(sheet.document()), Some(5.0));
    sheet.set_value(id, "1234");
    let (encoded, _) = checked::encode(sheet.document()).unwrap();
    let reopened = decode(&encoded).unwrap();
    assert_eq!(tolerance(&reopened), Some(5.0));
    for path in ["analog/rlc.tsc", "analog/numeric.tsc"] {
        let doc = decode(&example(path)).unwrap();
        for kind in ["R", "L", "C"] {
            let part = doc.parts().iter().find(|p| p.kind == kind).unwrap();
            assert_eq!(part.native_tolerance_percent(), Some(10.0), "{path} {kind}");
        }
    }
}

#[test]
fn tolerance_annotations_do_not_affect_simulation_or_storage_startup() {
    use crate::stock_components::{CHARGED_CAPACITOR_TAG, ENERGY_STORING_INDUCTOR_TAG};
    for tag in [
        0x020a,
        0x020b,
        0x020c,
        CHARGED_CAPACITOR_TAG,
        ENERGY_STORING_INDUCTOR_TAG,
    ] {
        let mut body = stock::body(tag, "test", 0, false, "1m", |_| Ok(1e-3), None).unwrap();
        let at = passives::nominal_offset(tag, stock::VERSION, &body).unwrap() + 13;
        let (original, fields) = passives::read(tag, stock::VERSION, &body);
        assert!(original.is_ok());
        assert_eq!(fields.tolerance.map(f32::from), None);
        for dist in [0, 1] {
            body[at + 4] = dist;
            for (p, expected) in [
                (0.05_f32, Some(0.05)),
                (5.0, Some(5.0)),
                (0.0, None),
                (-1.0, None),
                (f32::NAN, None),
                (f32::INFINITY, None),
            ] {
                body[at..at + 4].copy_from_slice(&p.to_le_bytes());
                let (model, changed) = passives::read(tag, stock::VERSION, &body);
                assert_eq!(model, original);
                assert_eq!(changed.startup, fields.startup);
                assert_eq!(changed.tolerance.map(f32::from), expected);
            }
        }
        body[at..at + 4].copy_from_slice(&5_f32.to_le_bytes());
        body[at + 4] = 2;
        body.splice(at + 5..at + 5, [0; 19]);
        assert_eq!(
            passives::read(tag, stock::VERSION, &body),
            (original, fields)
        );
        body.remove(at + 5);
        let (model, fields) = passives::read(tag, stock::VERSION, &body);
        assert!(model.is_err());
        assert!(fields.tolerance.map(f32::from).is_none());
        body[at + 4] = 3;
        let (model, fields) = passives::read(tag, stock::VERSION, &body);
        assert_eq!(model, Err("its tolerance distribution is unsupported"));
        assert!(fields.tolerance.map(f32::from).is_none());
    }
}

#[test]
fn footprint_edit_only_replaces_the_counted_name_and_round_trips_with_other_edits() {
    use crate::{schematic_document::FootprintChange, schematic_file::encode_obss_string};
    let source = example("analog/rlc.tsc");
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let row = sheet
        .document()
        .footprints()
        .find(|r| r.component == "R")
        .unwrap();
    let id = row.id;
    let original = row.footprint;
    let change = |previous: &str, name: &str| FootprintChange {
        id,
        previous: previous.into(),
        footprint: name.into(),
    };
    let longer = "Special custom axial footprint";
    sheet.set_footprints(&[change(&original, longer)]).unwrap();
    let (encoded, _) = checked::encode(sheet.document()).unwrap();
    let mut before = decode_container(&source).unwrap();
    let after = decode_container(&encoded).unwrap();
    let r = before.records.iter_mut().find(|r| r.tag == 0x020a).unwrap();
    let old = encode_obss_string(&format!("{original} (R)"));
    let at = r.data.windows(old.len()).position(|w| w == old).unwrap();
    r.data.splice(
        at..at + old.len(),
        encode_obss_string(&format!("{longer} (R)")),
    );
    assert_eq!(before.records, after.records);
    assert!(checked::validate(sheet.document(), &decode(&source).unwrap(), &[]).is_err());
    sheet.undo();
    assert_eq!(checked::encode(sheet.document()).unwrap().0, source);
    sheet.redo();
    assert_eq!(checked::encode(sheet.document()).unwrap().0, encoded);
    let mut saved = Sheet::holding(decode(&encoded).unwrap());
    saved.set_footprints(&[change(longer, "S")]).unwrap();
    assert!(saved.rename(id, "R123"));
    saved.set_value(id, "2200");
    let reopened = decode(&checked::encode(saved.document()).unwrap().0).unwrap();
    let resistor = reopened.parts().iter().find(|p| p.label == "R123").unwrap();
    assert_eq!(resistor.value, "2200");
    assert_eq!(resistor.native_package().unwrap().footprint, "S");
}

#[test]
fn stock_footprint_assignment_preserves_empty_nominal_and_stock_write_checks() {
    use crate::schematic_document::{FootprintChange, Point};
    let mut sheet = Sheet::holding(crate::schematic_file::new_document().unwrap());
    let id = sheet.place("R", Point::new(1, 2));
    sheet.load_native_identity(id, 0x20a, vec![], true);
    sheet.load_stock_footprint(id, 0x20a);
    let change = FootprintChange {
        id,
        previous: String::new(),
        footprint: "R_0603".into(),
    };
    let unassigned = checked::encode(sheet.document()).unwrap().0;
    sheet.set_footprints(std::slice::from_ref(&change)).unwrap();
    let first = checked::encode(sheet.document()).unwrap().0;
    let mut reopened = Sheet::holding(decode(&unassigned).unwrap());
    reopened.set_footprints(&[change]).unwrap();
    assert_eq!(checked::encode(reopened.document()).unwrap().0, first);
    let mut assigned = Sheet::holding(decode(&first).unwrap());
    assert_eq!(
        assigned.document().footprints().next().unwrap().footprint,
        "R_0603"
    );
    assert!(assigned.document().parts()[0].value.is_empty());
    assigned.set_value(id, "12345678901234567");
    assert!(validate_write(&assigned).is_err());
}

#[test]
fn native_package_selection_survives_nominal_edit_and_reopen() {
    let source = example("analog/rlc.tsc");
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let part = sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.kind == "R")
        .unwrap();
    let id = part.id;
    let selection = part.native_package().unwrap().clone();
    assert_eq!(selection.component, "R");
    assert_eq!(selection.unit, 1);
    assert!(!selection.footprint.is_empty());
    sheet.set_value(id, "2700");
    let (encoded, _) = checked::encode(sheet.document()).unwrap();
    let reopened = decode(&encoded).unwrap();
    let part = reopened.parts().iter().find(|p| p.kind == "R").unwrap();
    assert_eq!(part.native_package(), Some(&selection));
    assert_eq!(part.value, "2700");
}

#[test]
fn native_package_requires_a_complete_unmodified_footprint_selection() {
    use crate::schematic_file::encode_obss_string;
    let template = stock::body(0x020a, "test", 0, false, "1", |_| Ok(1.0), None).unwrap();
    assert_eq!(properties::package(stock::VERSION, &template), None);
    let at = 6 + encode_obss_string("test").len();
    let end = at + 1 + usize::from(template[at]);
    let body = |label: &str| {
        let mut bytes = template.clone();
        let package = encode_obss_string(label);
        // Model flag, five indices, empty property and name lists, state byte.
        let unit = at + package.len() + 1 + 5 + 2 + 4 + 1;
        bytes.splice(at..end, package);
        bytes[unit..unit + 4].copy_from_slice(&2_u32.to_le_bytes());
        (bytes, unit)
    };
    for label in [
        "",
        "F",
        "NOPCB (R)",
        "tiara (R)",
        "F ()",
        "F (R",
        "F (R) (S)",
    ] {
        assert_eq!(properties::package(stock::VERSION, &body(label).0), None);
    }
    let (mut bytes, unit) = body("PKG (Model)");
    let id = properties::package(stock::VERSION, &bytes).unwrap().id;
    assert_eq!(
        (id.component.as_str(), id.footprint.as_str(), id.unit),
        ("Model", "PKG", 2)
    );
    assert!(properties::package(stock::VERSION, &bytes[..unit + 4]).is_none());
    bytes[unit..unit + 4].fill(0);
    assert!(properties::package(stock::VERSION, &bytes).is_none());
    bytes[unit] = 2;
    let table = unit + 5;
    let mut record = encode_obss_string("1:3,2:1,3:2,");
    record.extend(1_u32.to_le_bytes());
    bytes[table] = 1;
    bytes.splice(table + 4..table + 4, record);
    assert!(properties::scalar_offset(stock::VERSION, &bytes).is_some());
    let selected = properties::package(stock::VERSION, &bytes).unwrap();
    assert_eq!(selected.id, id);
    assert_eq!(selected.permutations[0].sources["2"], "1");
    bytes[table + 6] = b'?';
    assert!(properties::package(stock::VERSION, &bytes).is_none());
}

#[test]
fn tlr_catalogue_properties_keep_component_suffixes() {
    use tiara_format_ports::{ExportMapper, ImportMapper};
    use tiara_formats::tlr::{CatalogLibrary, CatalogMapper};
    for (name, tag, kind, manufacturer, expected) in [
        ("analog/catalog.tsc", 0x022e, "Timer", None, [1, 0]),
        (
            "analog/catalog.tsc",
            0x0241,
            "Diode",
            Some("Devices"),
            [1, 0],
        ),
        ("analog/catalog.tsc", 0x022d, "LED", None, [1, 1]),
    ] {
        let file = decode_container(&example(name)).unwrap();
        let mut count = [0; 2];
        for r in file.records.iter().filter(|r| r.tag == tag) {
            let component =
                crate::schematic_file::decode_component(tag, r.version, &r.data).unwrap();
            let body = &r.data[component.body_offset.unwrap()..];
            let bytes = &body[properties::scalar_offset(r.version, body).unwrap()..];
            let (catalog, tail) = tiara_format_tlr::Catalog::read_prefix(bytes).unwrap();
            let mapper = CatalogMapper {
                source: Some(&catalog),
            };
            let model = mapper.to_model(&catalog).unwrap();
            if model.type_name != kind {
                continue;
            }
            assert_eq!(
                model.library,
                manufacturer.map_or(CatalogLibrary::Tina, |s| CatalogLibrary::Manufacturer(
                    s.to_owned()
                ))
            );
            assert_eq!(model.model_name, "Standard");
            assert_eq!(model.option_flags[0], catalog.parameters.is_some());
            let restored = mapper.to_record(&model).unwrap();
            assert_eq!(restored, catalog);
            let mut out = restored.encode().unwrap();
            out.extend(tail);
            assert_eq!(out, bytes);
            count[usize::from(model.option_flags[0])] += 1;
        }
        assert_eq!(count, expected, "{name}");
    }
}
