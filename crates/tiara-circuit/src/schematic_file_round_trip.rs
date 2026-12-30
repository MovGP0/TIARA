//! Native save validation against the actual reader, before filesystem writes.
//! Pins come from external libraries; this checks fields stored by the codec.

use std::collections::BTreeMap;

use super::{Document, Error, Id, Part, decode, encode_with_ids};

pub(super) fn encode(document: &Document) -> Result<(Vec<u8>, Vec<u32>), Error> {
    encode_as(document, super::TscCompression::Preserve)
}

pub(super) fn encode_as(
    document: &Document,
    compression: super::TscCompression,
) -> Result<(Vec<u8>, Vec<u32>), Error> {
    let (bytes, ids) = encode_with_ids(document, compression)?;
    let reopened = if super::read_u16(&bytes, 11) == Some(super::EMBEDDED_CIRCUIT_TAG) {
        let container = super::decode_embedded_container(&bytes)?;
        super::decode_records_at_depth(&container.records, 0, None)?
    } else {
        decode(&bytes)?
    };
    validate(document, &reopened, &ids)?;
    Ok((bytes, ids))
}

fn validate_contents(document: &Document, reopened: &Document) -> Result<(), Error> {
    if reopened.parts().len() != document.parts().len()
        || reopened.wires().len() != document.wires().len()
        || reopened.notes().len() != document.notes().len()
        || reopened.title_blocks().len() != document.title_blocks().len()
        || reopened.pictures().len() != document.pictures().len()
        || reopened.global_parameters() != document.global_parameters()
        || reopened.native_analysis_records != document.native_analysis_records
        || !super::curves::matches(&reopened.saved_curves, &document.saved_curves)
    {
        return Err(Error::NativeWriteUnsupported);
    }
    Ok(())
}

pub(super) fn validate(document: &Document, reopened: &Document, ids: &[u32]) -> Result<(), Error> {
    validate_contents(document, reopened)?;
    let parts: BTreeMap<_, _> = document
        .parts()
        .iter()
        .map(|part| (part.id.number(), part))
        .collect();
    for actual in reopened.parts() {
        let expected = parts
            .get(&mapped(actual.id, ids))
            .ok_or(Error::NativeWriteUnsupported)?;
        if !same_part(expected, actual)
            || document
                .native_component_class(expected.id)
                .is_some_and(|class| reopened.native_component_class(actual.id) != Some(class))
        {
            return Err(Error::NativeWriteUnsupported);
        }
        match (
            document.macro_body(expected.id),
            reopened.macro_body(actual.id),
        ) {
            (Some(expected), Some(actual)) => {
                let (expected, _) = encode(expected)?;
                if actual.native_source() != Some(expected.as_slice()) {
                    return Err(Error::NativeWriteUnsupported);
                }
            }
            (None, None) => {}
            _ => return Err(Error::NativeWriteUnsupported),
        }
    }
    let wires: BTreeMap<_, _> = document
        .wires()
        .iter()
        .map(|wire| (wire.id.number(), wire))
        .collect();
    for actual in reopened.wires() {
        let expected = wires
            .get(&mapped(actual.id, ids))
            .ok_or(Error::NativeWriteUnsupported)?;
        if actual.from != expected.from
            || actual.to != expected.to
            || actual.kind != expected.kind
            || actual.identifier.as_ref().map(|id| (&id.name, id.visible))
                != expected
                    .identifier
                    .as_ref()
                    .map(|id| (&id.name, id.visible))
        {
            return Err(Error::NativeWriteUnsupported);
        }
    }
    let notes: BTreeMap<_, _> = document
        .notes()
        .iter()
        .map(|note| (note.id.number(), note))
        .collect();
    for mut actual in reopened.notes().iter().cloned() {
        let expected = *notes
            .get(&mapped(actual.id, ids))
            .ok_or(Error::NativeWriteUnsupported)?;
        actual.id = expected.id;
        if &actual != expected {
            return Err(Error::NativeWriteUnsupported);
        }
    }
    let blocks: BTreeMap<_, _> = document
        .title_blocks()
        .iter()
        .map(|block| (block.id.number(), &block.data))
        .collect();
    for actual in reopened.title_blocks() {
        if blocks.get(&mapped(actual.id, ids)) != Some(&&actual.data) {
            return Err(Error::NativeWriteUnsupported);
        }
    }
    let pictures: BTreeMap<_, _> = document
        .pictures()
        .iter()
        .map(|picture| (picture.id.number(), picture))
        .collect();
    for actual in reopened.pictures() {
        let expected = pictures
            .get(&mapped(actual.id, ids))
            .ok_or(Error::NativeWriteUnsupported)?;
        if actual.native_anchor() != expected.native_anchor() || actual.image() != expected.image()
        {
            return Err(Error::NativeWriteUnsupported);
        }
    }
    Ok(())
}

fn mapped(id: Id, ids: &[u32]) -> u32 {
    // An unchanged imported source has implicit sequential record IDs.
    ids.get(usize::try_from(id.number().saturating_sub(1)).unwrap_or(usize::MAX))
        .copied()
        .unwrap_or_else(|| id.number())
}

fn same_part(expected: &Part, actual: &Part) -> bool {
    expected.kind == actual.kind
        && expected.label == actual.label
        && expected.value == actual.value
        && expected.at == actual.at
        && expected.rotation == actual.rotation
        && expected.mirrored == actual.mirrored
        && expected.hidden == actual.hidden
        && expected.locked == actual.locked
        && expected.catalogue == actual.catalogue
        && expected.native_package_selection() == actual.native_package_selection()
        && expected.native_macro.as_ref().map(|m| m.edited)
            == actual.native_macro.as_ref().map(|m| m.edited)
        && expected
            .native_module_name()
            .is_none_or(|name| actual.native_module_name() == Some(name))
        && expected
            .native_bom_parameters()
            .is_none_or(|values| actual.native_bom_parameters() == Some(values))
        && expected.native_digital == actual.native_digital
        && expected.native_speaker_channel() == actual.native_speaker_channel()
        && expected
            .editable_fault()
            .is_none_or(|fault| actual.editable_fault() == Some(fault))
        && expected
            .native_generator_signal_bytes()
            .is_none_or(|bytes| actual.native_generator_signal_bytes() == Some(bytes))
        && expected
            .native_storage_startup_bytes()
            .is_none_or(|bytes| actual.native_storage_startup_bytes() == Some(bytes))
}
