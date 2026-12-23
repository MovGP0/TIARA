use super::*;

fn auxiliary_file(count: u32, definitions: &[(u16, &[u8])], data: &[u8]) -> Vec<u8> {
    let one = 1_u32.to_le_bytes();
    let mut list = count.to_le_bytes().to_vec();
    list.extend(100_u32.to_le_bytes());
    list.extend(50_u32.to_le_bytes());
    let mut bytes = file(
        2,
        &[
            (PROVIDER, &one),
            (PROVIDER_SIGNALS, &one),
            (ANALOG_SIGNAL, &[0x95]),
            (PROVIDER_DATA, &[0x9a]),
            (AUXILIARY, &list),
        ],
    );
    bytes.truncate(bytes.len() - obss::RECORD_HEADER);
    for (revision, definition) in definitions {
        append_record(&mut bytes, AUXILIARY_DEFINITION, *revision, definition);
    }
    append_record(&mut bytes, PROVIDER_DATA, 0x10, data);
    append_record(&mut bytes, 0x0408, 0x33, &[0x89, 0xab]);
    append_record(&mut bytes, obss::END_TAG, 0, &[]);
    bytes
}

#[test]
fn groups_and_reserializes_nonempty_auxiliary_streams() -> TestResult {
    let legacy = b"\x03Q\xE9\0\x07\0\x04\0\x01\x12\x34\x56\x78";
    let unicode = b"\x02\0\0\0N\0\xA9\x03\x08\0\x08\0\x02\xA1B\xC3D\xE5F\x87H";
    let data = [
        1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    let bytes = auxiliary_file(2, &[(0x11, legacy), (0x12, unicode)], &data);
    let archive = decode(&bytes)?;
    let [provider, opaque] = archive.objects.as_slice() else {
        panic!("expected provider and opaque chart object");
    };
    assert_eq!(
        provider
            .records
            .iter()
            .map(|record| record.tag)
            .collect::<Vec<_>>(),
        [
            PROVIDER,
            PROVIDER_SIGNALS,
            ANALOG_SIGNAL,
            PROVIDER_DATA,
            AUXILIARY,
            AUXILIARY_DEFINITION,
            AUXILIARY_DEFINITION,
            PROVIDER_DATA,
        ]
    );
    assert_eq!(opaque.records[0].revision, 0x33);
    let auxiliary = provider
        .auxiliary_stream()?
        .ok_or_else(|| invalid("Missing auxiliary stream."))?;
    assert_eq!(auxiliary.data, data);
    assert_eq!(
        auxiliary.definitions,
        [
            AuxiliaryDefinition {
                name: ArchiveText::Legacy(b"Q\xE9"),
                row_width_bytes: 4,
                descriptors: b"\x12\x34\x56\x78",
            },
            AuxiliaryDefinition {
                name: ArchiveText::Unicode("NΩ".into()),
                row_width_bytes: 8,
                descriptors: b"\xA1B\xC3D\xE5F\x87H",
            },
        ]
    );
    let encoded = encode(&archive)?;
    assert_eq!(encoded, bytes);
    let reopened = decode(&encoded)?;
    assert_eq!(reopened.objects[0].auxiliary_stream()?, Some(auxiliary));
    Ok(())
}

#[test]
fn preserves_legacy_auxiliary_descriptor_groups() -> TestResult {
    let legacy = b"\x02R\0\x07\0\x08\0\x01\x01\x02\x03\x11\x12\x13";
    let data = 1.25_f64.to_le_bytes();
    let bytes = auxiliary_file(1, &[(0x10, legacy)], &data);
    let archive = decode(&bytes)?;
    let auxiliary = archive.objects[0]
        .auxiliary_stream()?
        .ok_or_else(|| invalid("Missing auxiliary stream."))?;
    assert_eq!(
        auxiliary.definitions[0].descriptors,
        &[1, 2, 3, 0x11, 0x12, 0x13]
    );
    assert_eq!(auxiliary.data, data);
    assert_eq!(encode(&archive)?, bytes);
    Ok(())
}

#[test]
fn reads_auxiliary_data_when_the_primary_list_is_empty() -> TestResult {
    let definition = b"\x02A\0\x05\0\x08\0\x01\x01\x02\x03\x04\x05\x06";
    let data = 1.25_f64.to_le_bytes();
    let bytes = file(
        1,
        &[
            (PROVIDER, &1_u32.to_le_bytes()),
            (PROVIDER_SIGNALS, &[0; 13]),
            (PROVIDER_DATA, &[]),
            (AUXILIARY, &[1, 0, 0, 0, 100, 0, 0, 0, 50, 0, 0, 0]),
            (AUXILIARY_DEFINITION, definition),
            (PROVIDER_DATA, &data),
        ],
    );
    let archive = decode(&bytes)?;
    let provider = &archive.objects[0];
    assert!(matches!(
        provider.kind,
        ObjectKind::Provider {
            signal_count: 0,
            signals: Signals::Analog,
            ..
        }
    ));
    let auxiliary = provider
        .auxiliary_stream()?
        .ok_or_else(|| invalid("Missing auxiliary stream."))?;
    assert_eq!(auxiliary.data, data);
    assert_eq!(auxiliary.definitions.len(), 1);
    assert_eq!(encode(&archive)?, bytes);
    Ok(())
}

#[test]
fn rejects_mismatched_lists_truncated_definitions_and_orphans() {
    let legacy = b"\x02A\0\x05\0\x08\0\x01\x01\x02\x03\x04";
    rejects(
        &auxiliary_file(2, &[(0x11, legacy)], &[]),
        "missing record 0x0305",
    );
    rejects(
        &auxiliary_file(0, &[(0x11, legacy)], &[]),
        "missing record 0x0306",
    );
    rejects(
        &auxiliary_file(1, &[(0x11, &legacy[..legacy.len() - 1])], &[]),
        "descriptor count",
    );
    rejects(
        &file(1, &[(AUXILIARY_DEFINITION, legacy)]),
        "outside a provider",
    );
}

#[test]
fn writer_rejects_mismatched_typed_objects() -> TestResult {
    let bytes = auxiliary_file(0, &[], &[]);
    let mut archive = decode(&bytes)?;
    archive.objects[0].kind = ObjectKind::Opaque;
    assert!(matches!(encode(&archive), Err(error) if error.to_string().contains("do not match")));
    Ok(())
}
