use super::{NativeRecord, Path, Sheet, decode, decode_container};
use crate::schematic_file::{
    SavedTransientInitialState, TransientIntegration, TransientIntegrationMethod, checked,
    encode_container, prepare_transient_setup, transient_setup,
};

const EULER: &str = "Interpreter/EULER.TSC";

fn example(relative: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("TIARA_EXAMPLES"))
            .to_path_buf()
            .join(relative),
    )
    .unwrap()
}

fn check_neighbors(saved: &[NativeRecord], source: &[NativeRecord]) {
    assert_eq!(
        saved.iter().map(|record| record.tag).collect::<Vec<_>>(),
        source.iter().map(|record| record.tag).collect::<Vec<_>>()
    );
    for (saved, source) in saved.iter().zip(source) {
        assert!(saved == source, "Record 0x{:04X} changed", source.tag);
    }
}

#[test]
fn native_transient_setup_reads_original_windows_methods_and_initial_states() {
    use SavedTransientInitialState::{OperatingPoint, SavedConditions, Zero};
    use TransientIntegrationMethod::{Gear, Trapezoidal};
    for (name, initial, draw, stop, integration) in [
        (
            EULER,
            OperatingPoint,
            true,
            20e-6,
            Some(TransientIntegration {
                method: Gear,
                order: 2,
            }),
        ),
        ("Interpreter/TIMEDIAG.TSC", OperatingPoint, true, 2e-3, None),
        (
            "4011 Oscillator.TSC",
            Zero,
            true,
            2e-3,
            Some(TransientIntegration {
                method: Gear,
                order: 2,
            }),
        ),
        (
            "Quartz Oscillator with 1 Inverter.TSC",
            SavedConditions,
            true,
            10e-6,
            Some(TransientIntegration {
                method: Gear,
                order: 2,
            }),
        ),
        (
            "FOUREX1.TSC",
            Zero,
            false,
            1e-8,
            Some(TransientIntegration {
                method: Gear,
                order: 2,
            }),
        ),
        (
            "Design Tool/Oscillators/Hartley Oscillator 1.TSC",
            OperatingPoint,
            false,
            500e-6,
            Some(TransientIntegration {
                method: Trapezoidal,
                order: 2,
            }),
        ),
        (
            "Texas Instruments/TI Test Circuits/BUF602.TSC",
            OperatingPoint,
            true,
            50e-6,
            Some(TransientIntegration {
                method: Gear,
                order: 3,
            }),
        ),
    ] {
        let bytes = example(name);
        let document = decode(&bytes).unwrap();
        let settings = transient_setup(&document).unwrap().unwrap();
        assert_eq!(settings.start.to_bits(), 0.0_f64.to_bits(), "{name}");
        assert!((settings.stop - stop).abs() < 1e-15, "{name}: {settings:?}");
        assert_eq!(settings.initial_state, initial, "{name}");
        assert_eq!(settings.draw_excitation, draw, "{name}");
        assert_eq!(settings.integration, integration, "{name}");
        assert_eq!(checked::encode(&document).unwrap().0, bytes);
    }
}

#[test]
fn native_transient_setup_keeps_optional_and_invalid_records_distinct() {
    let bytes = example(EULER);
    let mut container = decode_container(&bytes).unwrap();
    let position = container
        .records
        .iter()
        .position(|record| record.tag == 0xf283)
        .unwrap();
    let setup = container.records.remove(position);
    let without = encode_container(&container).unwrap();
    assert_eq!(transient_setup(&decode(&without).unwrap()), Ok(None));

    let mut legacy = setup.clone();
    legacy.version = 0x10;
    legacy.data.drain(4..6);
    legacy.data.truncate(20);
    container.records.insert(position, legacy);
    let document = decode(&encode_container(&container).unwrap()).unwrap();
    let legacy = transient_setup(&document).unwrap().unwrap();
    assert_eq!(legacy.integration, None);
    assert!((legacy.stop - 20e-6).abs() < 1e-15);

    let mut invalid = setup.clone();
    invalid.version = 0xff;
    container.records[position] = invalid;
    let message =
        transient_setup(&decode(&encode_container(&container).unwrap()).unwrap()).unwrap_err();
    assert!(message.contains("revision 0x00FF"), "{message}");

    let mut truncated = setup.clone();
    truncated.data.pop();
    container.records[position] = truncated;
    let source = encode_container(&container).unwrap();
    let message = transient_setup(&decode(&source).unwrap()).unwrap_err();
    assert!(
        message.contains("native transient setup length"),
        "{message}"
    );

    container.records[position] = setup.clone();
    container.records.insert(position, setup);
    let message =
        transient_setup(&decode(&encode_container(&container).unwrap()).unwrap()).unwrap_err();
    assert!(
        message.contains("multiple native transient setup records"),
        "{message}"
    );
}

#[test]
fn native_transient_setup_updates_each_revision_without_rewriting_neighbors() {
    let bytes = example(EULER);
    let template = decode_container(&bytes).unwrap();
    let position = template
        .records
        .iter()
        .position(|record| record.tag == 0xf283)
        .unwrap();
    let original = transient_setup(&decode(&bytes).unwrap()).unwrap().unwrap();
    for version in [0x10, 0x11, 0x12] {
        let mut container = decode_container(&bytes).unwrap();
        let record = &mut container.records[position];
        record.version = version;
        record.data[1] = 0x7d;
        if version != 0x12 {
            record.data[0] = 0xfa;
            record.data.drain(4..6);
        }
        if version == 0x10 {
            record.data.truncate(20);
        }
        let source = encode_container(&container).unwrap();
        let mut sheet = Sheet::holding(decode(&source).unwrap());
        let setup = crate::schematic_file::TransientSetup {
            start: 5e-6,
            stop: 30e-6,
            initial_state: SavedTransientInitialState::SavedConditions,
            draw_excitation: false,
            integration: Some(TransientIntegration {
                method: TransientIntegrationMethod::Trapezoidal,
                order: 1,
            }),
        };
        if version != 0x12 {
            let legacy = crate::schematic_file::TransientSetup {
                integration: None,
                ..setup
            };
            prepare_transient_setup(sheet.document(), legacy)
                .unwrap()
                .unwrap()
                .apply(&mut sheet);
            let saved = checked::encode(&sheet.project_document()).unwrap().0;
            assert_eq!(transient_setup(&decode(&saved).unwrap()), Ok(Some(legacy)));
            let updated = &decode_container(&saved).unwrap().records[position];
            assert_eq!(updated.version, version);
            assert_eq!(&updated.data[..2], &container.records[position].data[..2]);
            assert_eq!(&updated.data[20..], &container.records[position].data[20..]);
            sheet.undo();
        }
        let edit = prepare_transient_setup(sheet.document(), setup)
            .unwrap()
            .unwrap();
        assert!(!sheet.is_modified());
        edit.apply(&mut sheet);
        assert!(sheet.is_modified());
        let saved = checked::encode(&sheet.project_document()).unwrap().0;
        let reopened = decode(&saved).unwrap();
        assert_eq!(transient_setup(&reopened), Ok(Some(setup)));
        assert!(prepare_transient_setup(&reopened, setup).unwrap().is_none());
        let mut records = decode_container(&saved).unwrap().records;
        let edited = records.remove(position);
        assert_eq!(edited.version, 0x12);
        let old = container.records.remove(position);
        check_neighbors(&records, &container.records);
        let first = if version == 0x12 { old.data[0] } else { 1 };
        assert_eq!(&edited.data[..2], &[first, 0x7d]);
        let third = if version == 0x10 {
            original.stop.to_le_bytes().to_vec()
        } else {
            old.data[old.data.len() - 8..].to_vec()
        };
        assert_eq!(edited.data[22..], third);

        sheet.undo();
        assert!(!sheet.is_modified());
        assert_eq!(
            checked::encode(&sheet.project_document()).unwrap().0,
            source
        );
        sheet.redo();
        assert_eq!(transient_setup(sheet.document()), Ok(Some(setup)));
    }
}

#[test]
fn native_transient_setup_can_insert_and_remove_explicit_integration() {
    let bytes = example(EULER);
    let mut container = decode_container(&bytes).unwrap();
    let position = container
        .records
        .iter()
        .position(|record| record.tag == 0xf283)
        .unwrap();
    let removed = container.records.remove(position);
    let original = transient_setup(&decode(&bytes).unwrap()).unwrap().unwrap();
    let mut sheet = Sheet::holding(decode(&encode_container(&container).unwrap()).unwrap());

    prepare_transient_setup(sheet.document(), original)
        .unwrap()
        .unwrap()
        .apply(&mut sheet);
    let saved = checked::encode(&sheet.project_document()).unwrap().0;
    let mut records = decode_container(&saved).unwrap().records;
    let position_added = records
        .iter()
        .position(|record| record.tag == 0xf283)
        .unwrap();
    let inserted = records.remove(position_added);
    assert_eq!(inserted.tag, 0xf283);
    assert_eq!(&inserted.data[..2], &removed.data[..2]);
    assert_eq!(inserted.data[22..], original.stop.to_le_bytes());
    check_neighbors(&records, &container.records);
    let mut reopened = Sheet::holding(decode(&saved).unwrap());
    let legacy = crate::schematic_file::TransientSetup {
        integration: None,
        ..original
    };
    prepare_transient_setup(reopened.document(), legacy)
        .unwrap()
        .unwrap()
        .apply(&mut reopened);
    let saved = checked::encode(&reopened.project_document()).unwrap().0;
    assert_eq!(transient_setup(&decode(&saved).unwrap()), Ok(Some(legacy)));
    let records = decode_container(&saved).unwrap().records;
    assert_eq!(records[position_added].version, 0x11);
    assert_eq!(records[position_added].data[20..], inserted.data[22..]);

    let mut unsupported = removed;
    unsupported.data[0] = 2;
    container.records.insert(position, unsupported);
    let source = encode_container(&container).unwrap();
    let document = decode(&source).unwrap();
    assert!(
        prepare_transient_setup(&document, legacy)
            .unwrap_err()
            .contains("other settings")
    );
    assert_eq!(checked::encode(&document).unwrap().0, source);
}

#[test]
fn invalid_native_transient_fields_leave_the_rest_of_the_file_readable() {
    let bytes = example(EULER);
    for (offset, replacement, expected) in [
        (2, &[5][..], "Draw excitation"),
        (3, &[7], "initial-state"),
        (4, &[4], "integration method"),
        (5, &[7], "Gear integration order"),
        (6, &(-1.0_f64).to_le_bytes()[..], "Start display"),
        (14, &f64::NAN.to_le_bytes()[..], "End display"),
    ] {
        let mut container = decode_container(&bytes).unwrap();
        let setup = container
            .records
            .iter_mut()
            .find(|record| record.tag == 0xf283)
            .unwrap();
        setup.data[offset..offset + replacement.len()].copy_from_slice(replacement);
        let source = encode_container(&container).unwrap();
        let document = decode(&source).unwrap();
        let message = transient_setup(&document).unwrap_err();
        assert!(message.contains(expected), "{message}");
        assert_eq!(checked::encode(&document).unwrap().0, source);
    }
}
