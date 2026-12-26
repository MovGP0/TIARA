use super::{NativeRecord, Path, Sheet, decode, decode_container};
use crate::schematic_file::{
    NativeAnalysisParameterRecord, analysis_parameters, checked, decode_with_symbols,
    encode_container, operating_point::read_settings, set_analysis_parameters,
    validate_operating_point_settings,
};

const DIVIDER: &str = "analog/divider.tsc";

#[test]
fn table_smoothing_resets_in_every_supported_native_revision() {
    let mut defaults = NativeAnalysisParameterRecord::default();
    defaults.configuration[336..344].copy_from_slice(&0.001_f64.to_le_bytes());
    for version in (0x10..=0x19).chain(0x20..=0x24) {
        let size = tiara_format_analysis_parameters::configuration_size(version).unwrap();
        let mut data = vec![0; size];
        if version >= 0x23 {
            data[336..344].copy_from_slice(&0.02_f64.to_le_bytes());
        }
        if version >= 0x22 {
            data.extend(0_u32.to_le_bytes());
        }
        let record = NativeRecord {
            tag: 0xf28c,
            version,
            data,
        };
        let decoded =
            crate::schematic_file::operating_point::configuration(Some(&record), &defaults)
                .unwrap();
        assert_eq!(
            &decoded.configuration[336..344],
            &defaults.configuration[336..344]
        );
    }
}

#[test]
fn native_analysis_parameters_write_preserves_other_records_and_undoes() {
    let source = example(DIVIDER);
    let original = decode_container(&source).unwrap();
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let defaults = NativeAnalysisParameterRecord::default();
    let baseline = analysis_parameters(sheet.document(), &defaults).unwrap();
    let mut edited = baseline.clone();
    edited.configuration[176..184].copy_from_slice(&5e-9_f64.to_le_bytes());
    edited.comment = "Timestep verification · µs".into();
    let mut inexact = edited.clone();
    inexact.configuration[336..344].copy_from_slice(&0.01_f64.to_le_bytes());
    assert!(set_analysis_parameters(&mut sheet, inexact, &defaults).is_err());
    assert!(!sheet.is_modified());
    set_analysis_parameters(&mut sheet, edited.clone(), &defaults).unwrap();
    assert!(sheet.is_modified());
    assert_eq!(
        analysis_parameters(sheet.document(), &defaults).unwrap(),
        edited
    );
    let (encoded, _) = checked::encode(sheet.document()).unwrap();
    let written = decode_container(&encoded).unwrap();
    assert_eq!(written.records.len(), original.records.len());
    for (before, after) in original.records.iter().zip(&written.records) {
        assert_eq!(before.tag, after.tag);
        if before.tag != 0xf28c {
            assert_eq!(before, after);
        }
    }
    assert_eq!(
        analysis_parameters(&decode(&encoded).unwrap(), &defaults).unwrap(),
        edited
    );
    sheet.undo();
    assert_eq!(
        analysis_parameters(sheet.document(), &defaults).unwrap(),
        baseline
    );
}

fn example(relative: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("TIARA_TEST_FIXTURES"))
            .to_path_buf()
            .join(relative),
    )
    .unwrap()
}

#[test]
fn native_operating_point_settings_accept_single_mode_with_other_analysis_data() {
    for path in [DIVIDER, "analog/active.tsc", "analog/settings-22.tsc"] {
        let source = example(path);
        let document = decode(&source).unwrap();
        assert_eq!(
            validate_operating_point_settings(&document),
            Ok(()),
            "{path}"
        );
        assert_eq!(checked::encode(&document).unwrap().0, source);
    }
}

#[test]
fn native_operating_point_settings_reject_a_component_omitted_by_import() {
    let original = example(DIVIDER);
    let part_count = decode(&original).unwrap().parts().len();
    let mut container = decode_container(&original).unwrap();
    container.records.insert(
        1,
        NativeRecord {
            tag: 0x020a,
            version: 0x43,
            data: Vec::new(),
        },
    );
    let source = encode_container(&container).unwrap();
    let document = decode(&source).unwrap();
    assert_eq!(document.parts().len(), part_count);
    let error = validate_operating_point_settings(&document).unwrap_err();
    assert!(
        error.contains("Native component 0x020A version 0x0043"),
        "{error}"
    );
    assert_eq!(checked::encode(&document).unwrap().0, source);
}

#[test]
fn native_operating_point_settings_name_unsupported_analysis_modes() {
    let source = example("analog/rlc.tsc");
    let document = decode(&source).unwrap();
    let error = validate_operating_point_settings(&document).unwrap_err();
    assert!(error.contains("Parameter stepping"), "{error}");
    assert_eq!(checked::encode(&document).unwrap().0, source);
}

#[test]
fn native_operating_point_settings_follow_the_saved_source_through_a_component_edit() {
    let source = example("notes/parameters.tsc");
    let document = decode(&source).unwrap();
    let saved_settings = validate_operating_point_settings(&document);
    let mut sheet = Sheet::holding(document);
    let part_id = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "R")
        .unwrap()
        .id;
    sheet.set_value(part_id, "2k");
    assert!(sheet.document().is_modified());
    let (encoded, _) = checked::encode(sheet.document()).unwrap();
    let reopened = decode(&encoded).unwrap();
    assert_eq!(validate_operating_point_settings(&reopened), saved_settings);
    let original = decode_container(&source).unwrap();
    let saved = decode_container(&encoded).unwrap();
    for tag in [0x0200, 0xf280, 0xf401] {
        let before = original
            .records
            .iter()
            .find(|record| record.tag == tag)
            .unwrap();
        let after = saved
            .records
            .iter()
            .find(|record| record.tag == tag)
            .unwrap();
        assert_eq!(after.version, before.version);
        assert_eq!(after.data, before.data);
    }
}

#[test]
fn native_operating_point_recognizes_design_metadata_without_importing_its_inputs() {
    use crate::schematic_file::operating_point::{
        DESIGN_PARAMETERS_TAG, validate_design_parameters,
    };

    let source = example("notes/parameters.tsc");
    let designer = decode_container(&source)
        .unwrap()
        .records
        .into_iter()
        .find(|record| record.tag == DESIGN_PARAMETERS_TAG)
        .unwrap();
    assert_eq!(validate_design_parameters(&designer), Ok(true));
    let mut divider = decode_container(&example(DIVIDER)).unwrap();
    let empty_designer = divider
        .records
        .iter_mut()
        .find(|record| record.tag == DESIGN_PARAMETERS_TAG)
        .unwrap();
    assert_eq!(validate_design_parameters(empty_designer), Ok(false));
    *empty_designer = designer;
    let encoded = encode_container(&divider).unwrap();
    let document = decode(&encoded).unwrap();
    assert_eq!(validate_operating_point_settings(&document), Ok(()));
    assert!(document.global_parameters().rows.is_empty());
    assert_eq!(checked::encode(&document).unwrap().0, encoded);

    for (path, revision) in [("analog/design.tsc", 0x14), ("notes/parameters.tsc", 0x15)] {
        let mut settings = decode_container(&example(path))
            .unwrap()
            .records
            .into_iter()
            .find(|record| record.tag == DESIGN_PARAMETERS_TAG)
            .unwrap();
        assert_eq!(settings.version, revision);
        assert_eq!(validate_design_parameters(&settings), Ok(true), "{path}");
        settings.data.pop();
        assert!(
            validate_design_parameters(&settings)
                .unwrap_err()
                .contains("Incomplete native design parameters"),
            "{path}"
        );
    }
}

#[test]
fn native_operating_point_settings_keep_revision_and_content_errors_separate() {
    let source = example(DIVIDER);
    for (tag, setting) in [
        (0x0200, "circuit settings"),
        (0xf280, "analysis mode"),
        (0xf28c, "analysis parameters"),
        (0xf401, "design parameters"),
    ] {
        let mut container = decode_container(&source).unwrap();
        let record = container
            .records
            .iter_mut()
            .find(|it| it.tag == tag)
            .unwrap();
        record.version = 0xff;
        let source_with_unknown_revision = encode_container(&container).unwrap();
        let document = decode(&source_with_unknown_revision).unwrap();
        let error = validate_operating_point_settings(&document).unwrap_err();
        assert!(
            error.contains(&format!("{setting} revision 0x00FF")),
            "{error}"
        );
        assert_eq!(
            checked::encode(&document).unwrap().0,
            source_with_unknown_revision
        );

        let mut container = decode_container(&source).unwrap();
        let record = container
            .records
            .iter_mut()
            .find(|it| it.tag == tag)
            .unwrap();
        record.data.pop();
        let source_with_short_record = encode_container(&container).unwrap();
        let document = decode(&source_with_short_record).unwrap();
        let error = validate_operating_point_settings(&document).unwrap_err();
        assert!(
            error.contains(&format!("Incomplete native {setting}")),
            "{error}"
        );
    }
}

#[test]
fn native_operating_point_rejects_spice_command_notes_but_accepts_quoted_commands() {
    let mut container = decode_container(&example("notes/links.tsc")).unwrap();
    let text = container
        .records
        .iter_mut()
        .find(|r| r.tag == 0x0106)
        .unwrap();
    assert_eq!(text.version, 0x102);
    // The 0x60 note contains a single UTF-16 paragraph and its style index.
    assert_eq!(&text.data[68..72], &1_u32.to_le_bytes());
    let length = u32::from_le_bytes(text.data[72..76].try_into().unwrap());
    let end = 80 + 2 * usize::try_from(length).unwrap();
    assert_eq!(&text.data[end..end + 9], b"\0\x07Symbol\0");
    let units: Vec<_> = ".TRAN 1m 10m".encode_utf16().collect();
    let mut paragraph_list = 1_u32.to_le_bytes().to_vec();
    paragraph_list.extend(u32::try_from(units.len()).unwrap().to_le_bytes());
    paragraph_list.extend(units.into_iter().flat_map(u16::to_le_bytes));
    paragraph_list.extend(0_u32.to_le_bytes());
    let subtype_at = 68 + paragraph_list.len();
    text.data.splice(68..end, paragraph_list);
    let quoted = decode(&encode_container(&container).unwrap()).unwrap();
    assert_eq!(validate_operating_point_settings(&quoted), Ok(()));
    assert_eq!(crate::schematic_file::spice_command_text(&quoted), Ok(None));

    let text = container
        .records
        .iter_mut()
        .find(|r| r.tag == 0x0106)
        .unwrap();
    text.data[subtype_at] = 4;
    let saved = encode_container(&container).unwrap();
    let document = decode(&saved).unwrap();
    let error = validate_operating_point_settings(&document).unwrap_err();
    assert!(error.contains("saved SPICE command note"), "{error}");
    assert_eq!(
        crate::schematic_file::spice_command_text(&document),
        Ok(Some(".TRAN 1m 10m"))
    );
    crate::schematic_file::spice_command_settings(&document).unwrap();
    assert_eq!(checked::encode(&document).unwrap().0, saved);

    let mut ambiguous = container.clone();
    let extra = ambiguous
        .records
        .iter()
        .find(|r| r.tag == 0x0106)
        .unwrap()
        .clone();
    ambiguous.records.insert(1, extra);
    let duplicate = decode(&encode_container(&ambiguous).unwrap()).unwrap();
    assert!(crate::schematic_file::spice_command_text(&duplicate).is_err());
    assert!(crate::schematic_file::spice_command_settings(&duplicate).is_err());

    let text = container
        .records
        .iter_mut()
        .find(|r| r.tag == 0x0106)
        .unwrap();
    text.data.truncate(subtype_at);
    let document = decode(&encode_container(&container).unwrap()).unwrap();
    let error = validate_operating_point_settings(&document).unwrap_err();
    assert!(
        error.contains("Incomplete native schematic text"),
        "{error}"
    );
}

#[test]
fn native_operating_point_settings_read_synthetic_analysis_parameter_revisions() {
    for (name, revision) in [
        ("analog/legacy.tsc", 0x14),
        ("analog/settings-15.tsc", 0x15),
        ("analog/settings-19.tsc", 0x19),
        ("analog/settings-20.tsc", 0x20),
        ("analog/settings-22.tsc", 0x22),
        ("analog/preset.tsc", 0x23),
        (DIVIDER, 0x24),
    ] {
        let record = numerical_record(name);
        assert_eq!(record.version, revision);
        let expected = if revision == 0x23 { 1e-12_f64 } else { 0.0 };
        assert_eq!(
            read_settings(&[record])
                .unwrap()
                .shunt_conductance
                .to_bits(),
            expected.to_bits(),
            "{name}"
        );
    }
}

#[test]
fn native_operating_point_settings_name_temperature_initial_conditions_and_invalid_values() {
    let cold = numerical_record("analog/cold.tsc");
    assert!(read_settings(std::slice::from_ref(&cold)).is_ok());
    assert!((crate::schematic_file::operating_point::ambient(&cold).unwrap() + 55.).abs() < 1e-12);
    let error = read_settings(&[numerical_record("analog/initial.tsc")]).unwrap_err();
    assert!(
        error.contains("Operating point with initial conditions"),
        "{error}"
    );
    for (slot, value, option) in [
        (0, -273.15, "Temperature of environment"),
        (0, f64::NAN, "Temperature of environment"),
        (5, -1.0, "GMIN"),
        (29, f64::INFINITY, "Shunt conductance"),
    ] {
        let mut record = numerical_record(DIVIDER);
        record.data[slot * 8..(slot + 1) * 8].copy_from_slice(&value.to_le_bytes());
        let error = read_settings(&[record]).unwrap_err();
        assert!(error.contains(option), "{error}");
    }
    // Both zero and nondefault positive GMIN are immaterial for an RLC deck.
    assert!(read_settings(&[numerical_record("analog/divider.tsc")]).is_ok());
}

#[test]
fn native_operating_point_uses_shunt_without_applying_transient_settings() {
    use crate::schematic_document::Point;
    use crate::spice_netlist::{Analysis, native_operating_point, node_at};
    use crate::symbol_library::SymbolLibrary;

    let mut symbols = SymbolLibrary::at(None);
    let source = example(DIVIDER);
    let document = decode_with_symbols(&source, Some(&mut symbols)).unwrap();
    let base = native_operating_point(&document, "Divider").unwrap();
    let source_node = node_at(&document, Point::new(10, 15)).unwrap();
    let output_node = node_at(&document, Point::new(22, 12)).unwrap();

    let mut file = decode_container(&source).unwrap();
    let numerical = file.records.iter_mut().find(|r| r.tag == 0xf28c).unwrap();
    numerical.data[5 * 8..6 * 8].copy_from_slice(&1e-9_f64.to_le_bytes());
    numerical.data[19 * 8..20 * 8].copy_from_slice(&14.0_f64.to_le_bytes());
    let updated =
        decode_with_symbols(&encode_container(&file).unwrap(), Some(&mut symbols)).unwrap();
    assert_eq!(native_operating_point(&updated, "Divider").unwrap(), base);

    let numerical = file.records.iter_mut().find(|r| r.tag == 0xf28c).unwrap();
    numerical.data[29 * 8..30 * 8].copy_from_slice(&0.125_f64.to_le_bytes());
    let updated_bytes = encode_container(&file).unwrap();
    let updated = decode_with_symbols(&updated_bytes, Some(&mut symbols)).unwrap();
    let deck = native_operating_point(&updated, "Divider").unwrap();
    assert_eq!(deck.asking, Some(Analysis::OperatingPoint));
    assert_eq!(deck.lines.len(), base.lines.len() + 2);
    assert_eq!(deck.lines[..base.lines.len()], base.lines);
    for node in [source_node, output_node] {
        assert!(
            deck.lines
                .contains(&format!("G_TIARA_SHUNT_{node} {node} 0 {node} 0 1.25e-1"))
        );
    }
    assert_eq!(checked::encode(&updated).unwrap().0, updated_bytes);
}

fn numerical_record(name: &str) -> NativeRecord {
    decode_container(&example(name))
        .unwrap()
        .records
        .into_iter()
        .find(|record| record.tag == 0xf28c)
        .unwrap()
}

#[test]
fn native_transient_maximum_timestep_uses_the_current_parameter_slot() {
    let older = numerical_record("analog/legacy.tsc");
    assert_eq!(older.version, 0x14);
    assert_eq!(&older.data[176..184], &2.0_f64.to_le_bytes());
    assert!(
        read_settings(&[older])
            .unwrap()
            .transient_max_step
            .is_none()
    );

    let mut current = numerical_record(DIVIDER);
    assert!(current.version >= 0x15);
    current.data[176..184].copy_from_slice(&10e-9_f64.to_le_bytes());
    assert_eq!(
        read_settings(&[current])
            .unwrap()
            .transient_max_step
            .map(f64::to_bits),
        Some(10e-9_f64.to_bits())
    );
}

#[test]
fn native_operating_point_settings_reject_variants_and_normalize_legacy_single() {
    let source = example(DIVIDER);
    let mut container = decode_container(&source).unwrap();
    let header = container
        .records
        .iter_mut()
        .find(|it| it.tag == 0x0200)
        .unwrap();
    // The title and two 16-bit sheet fields precede the variation count.
    let variation_count = 1 + usize::from(header.data[0]) + 4;
    assert_eq!(
        &header.data[variation_count..variation_count + 4],
        &[1, 0, 0, 0]
    );
    header.data[variation_count] = 2;
    let document = decode(&encode_container(&container).unwrap()).unwrap();
    assert!(
        validate_operating_point_settings(&document)
            .unwrap_err()
            .contains("circuit variations")
    );

    let mut data = vec![0; 57];
    data[0] = 5;
    assert!(
        read_settings(&[NativeRecord {
            tag: 0xf280,
            version: 0x19,
            data
        }])
        .is_ok()
    );
}
