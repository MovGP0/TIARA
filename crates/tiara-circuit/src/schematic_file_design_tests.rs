use super::*;
use crate::schematic_file::{
    self, Sheet, checked, decode_container, encode_container, validate_operating_point_settings,
};

fn divider() -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc"))
        .unwrap()
}

fn procedure() -> DesignProcedure {
    DesignProcedure {
        title: "Input resistor Ω".into(),
        inputs: vec![DesignInput {
            name: "Scale".into(),
            value: "2".into(),
            min: "100m".into(),
            max: "1+2".into(),
        }],
        code: "R2:=Scale*1k\nR2=[1k]".into(),
    }
}

fn wide(text: &str) -> Vec<u8> {
    let mut bytes = u32::try_from(text.encode_utf16().count())
        .unwrap()
        .to_le_bytes()
        .to_vec();
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

fn legacy(text: &str) -> Vec<u8> {
    let mut bytes = vec![u8::try_from(text.len() + 1).unwrap()];
    bytes.extend_from_slice(text.as_bytes());
    bytes.push(0);
    bytes
}

fn example(version: u16) -> NativeRecord {
    let field = if version < 0x15 { legacy } else { wide };
    let mut data = 1_u32.to_le_bytes().to_vec();
    data.extend(field("R2:=Scale*1k"));
    data.extend(42_i32.to_le_bytes());
    data.extend(1_u32.to_le_bytes());
    data.extend(field("Scale=2#100m{1+2"));
    data.extend((-3_i32).to_le_bytes());
    match version {
        0x10 => {}
        0x11 | 0x12 => data.extend(legacy("Input resistor")),
        _ => data.extend(wide("Input resistor Ω")),
    }
    if version >= 0x12 {
        data.push(1);
    }
    if version >= 0x14 {
        data.extend(1_u32.to_le_bytes());
        data.extend(wide("Unrelated row"));
        data.extend(9_i32.to_le_bytes());
    }
    if version >= 0x15 {
        data.extend(wide("Opaque trailer 😸"));
    }
    NativeRecord {
        tag: TAG,
        version,
        data,
    }
}

#[test]
fn native_design_preserves_revision_object_indices_and_opaque_fields() {
    for version in 0x10..=0x15 {
        let record = example(version);
        let original = decode(&record).unwrap();
        assert_eq!(original.procedure.inputs, procedure().inputs);
        assert_eq!(original.procedure.code, "R2:=Scale*1k");
        let mut edited = original.procedure.clone();
        edited.code = "R1:=Scale*1k".into();
        assert!(
            decode(&record)
                .unwrap()
                .encode(version, &edited)
                .unwrap_err()
                .contains("object reference")
        );
        edited.code.clone_from(&original.procedure.code);
        edited.inputs[0].value = "2.5".into();
        let updated = decode(&record).unwrap().encode(version, &edited).unwrap();
        let saved = decode(&updated).unwrap();
        assert_eq!(saved.procedure, edited);
        assert_eq!(saved.code_indices, [42]);
        assert_eq!(saved.input_indices, [-3]);
        assert_eq!(saved.tail, original.tail);
        assert_eq!(saved.encode(version, &original.procedure).unwrap(), record);
    }
}

#[test]
fn native_design_run_reopens_with_values_and_annotations_and_undo_restores_source() {
    let source = divider();
    let mut sheet = Sheet::holding(schematic_file::decode(&source).unwrap());
    assert!(
        read_design(sheet.document())
            .unwrap()
            .unwrap()
            .code
            .is_empty()
    );
    let mut design = procedure();
    let preview = sheet.apply_design(design.clone(), true).unwrap();
    assert_eq!(preview.changes[0].value, "2000");
    assert_ne!(preview.code, design.code);
    design.code = preview.code;
    let encoded = checked::encode(sheet.document()).unwrap().0;
    let saved = schematic_file::decode(&encoded).unwrap();
    assert_eq!(read_design(&saved).unwrap(), Some(design));
    assert_eq!(
        saved
            .parts()
            .iter()
            .find(|p| p.label == "R2")
            .unwrap()
            .value,
        "2000"
    );
    assert!(saved.global_parameters().rows.is_empty());
    assert_eq!(validate_operating_point_settings(&saved), Ok(()));
    sheet.undo();
    assert_eq!(checked::encode(sheet.document()).unwrap().0, source);
}

#[test]
fn native_design_adds_missing_record_and_refuses_unsafe_edits_without_mutation() {
    let mut file = decode_container(&divider()).unwrap();
    file.records.retain(|record| record.tag != TAG);
    let load = |file: &_| {
        Sheet::holding(schematic_file::decode(&encode_container(file).unwrap()).unwrap())
    };
    let mut sheet = load(&file);
    assert_eq!(read_design(sheet.document()).unwrap(), None);
    sheet.apply_design(procedure(), false).unwrap();
    let encoded = checked::encode(sheet.document()).unwrap().0;
    assert_eq!(
        read_design(&schematic_file::decode(&encoded).unwrap()).unwrap(),
        Some(procedure())
    );

    file.records.insert(1, example(0x12));
    let mut sheet = load(&file);
    let mut design = read_design(sheet.document()).unwrap().unwrap();
    design.title = "Ω".into();
    assert!(
        sheet
            .apply_design(design.clone(), true)
            .unwrap_err()
            .contains("Windows-1252")
    );
    design.title.clear();
    design.code.push_str("\nR2=");
    assert!(
        sheet
            .apply_design(design, true)
            .unwrap_err()
            .contains("object references")
    );
    assert!(!sheet.is_modified());
    assert_eq!(
        checked::encode(sheet.document()).unwrap().0,
        encode_container(&file).unwrap()
    );

    file.records.insert(1, example(0x14));
    let mut sheet = load(&file);
    assert!(
        sheet
            .apply_design(procedure(), false)
            .unwrap_err()
            .contains("multiple native Design Tool")
    );
    assert!(!sheet.is_modified());
}
