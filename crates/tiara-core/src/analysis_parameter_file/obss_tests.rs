use super::obss::{AnsiTextCodec, AsciiText, ObssParameterCodec, decode, encode};
use super::*;
use std::io::Cursor;

fn configuration() -> NativeAnalysisParameterRecord {
    let mut record = NativeAnalysisParameterRecord {
        configuration: std::array::from_fn(|index| u8::try_from(index % 251).unwrap()),
        comment: "Owned notes\r\nΩ, é and 🦀".into(),
    };
    set(&mut record, 42, 42.5);
    set(&mut record, 43, 43.5);
    set(&mut record, 44, 44.5);
    record
}

fn set(record: &mut NativeAnalysisParameterRecord, field: usize, value: f64) {
    record.configuration[field * 8..field * 8 + 8].copy_from_slice(&value.to_le_bytes());
}

fn frame(revision: u16, payload: &[u8]) -> Vec<u8> {
    let mut output = b"OBSS\x1a\x01\0\0\0\0\0".to_vec();
    let mut header = Vec::new();
    for value in [
        "Analysis parameters",
        "V1.00",
        "Owned date",
        "Owned description",
        "Owned product",
        "Owned copyright",
    ] {
        header.push(u8::try_from(value.len() + 1).unwrap());
        header.extend_from_slice(value.as_bytes());
        header.push(0);
    }
    header.extend_from_slice(&0_u32.to_le_bytes());
    for (tag, sub, data) in [
        (2_u16, 0, header.as_slice()),
        (0xf28c, revision, payload),
        (255, 0, &[]),
    ] {
        output.extend_from_slice(&tag.to_le_bytes());
        output.extend_from_slice(&sub.to_le_bytes());
        output.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
        output.extend_from_slice(data);
    }
    output
}

fn ansi_payload(record: &NativeAnalysisParameterRecord, count: usize, comment: &[u8]) -> Vec<u8> {
    let mut payload = record.configuration[..count].to_vec();
    payload.extend_from_slice(&u32::try_from(comment.len()).unwrap().to_le_bytes());
    payload.extend_from_slice(comment);
    payload
}

#[test]
fn current_output_has_the_actual_records_utf16_count_and_exact_unknown_configuration_bytes() {
    let record = configuration();
    let metadata = StructuredParameterMetadata::for_product_version("owned-test");
    let bytes = encode(&metadata, &record, &AsciiText).unwrap();
    let mut container = crate::obss::Container::open(Cursor::new(&bytes)).unwrap();
    let records = container.records().unwrap();
    assert_eq!(
        records
            .iter()
            .map(|record| (record.tag, record.sub))
            .collect::<Vec<_>>(),
        [(2, 0), (0xf28c, 0x24), (255, 0)]
    );
    assert_eq!(records[2].next(), u64::try_from(bytes.len()).unwrap());
    let payload = container.read(records[1]).unwrap();
    assert_eq!(&payload[..400], &record.configuration);
    let units = record.comment.encode_utf16().collect::<Vec<_>>();
    assert_eq!(
        u32::from_le_bytes(payload[400..404].try_into().unwrap()),
        u32::try_from(units.len()).unwrap()
    );
    assert_eq!(
        &payload[404..],
        units
            .iter()
            .flat_map(|unit| unit.to_le_bytes())
            .collect::<Vec<_>>()
    );
    let decoded = decode(
        &bytes,
        &NativeAnalysisParameterRecord::default(),
        &record,
        &AsciiText,
    )
    .unwrap();
    assert_eq!(decoded, record);
}

#[test]
fn installed_ansi_revisions_overlay_the_correct_prefix_and_keep_the_bound_tail() {
    let baseline = configuration();
    let defaults = configuration();
    for (revision, prefix) in [(0x22, 280), (0x23, 400)] {
        let mut loaded = NativeAnalysisParameterRecord {
            configuration: [7; 400],
            comment: String::new(),
        };
        set(&mut loaded, 43, 3.0);
        set(&mut loaded, 44, 4.0);
        let bytes = frame(revision, &ansi_payload(&loaded, prefix, b"Owned notes\r\n"));
        let original = bytes.clone();
        let result = decode(&bytes, &baseline, &defaults, &AsciiText).unwrap();
        let mut expected = baseline.configuration;
        expected[..prefix].copy_from_slice(&loaded.configuration[..prefix]);
        expected[336..344].copy_from_slice(&defaults.configuration[336..344]);
        assert_eq!(result.configuration, expected);
        assert_eq!(result.comment, "Owned notes\r\n");
        assert_eq!(bytes, original);
    }
}

#[test]
fn recovered_default_repairs_apply_by_field_condition_and_preserve_other_bytes() {
    let defaults = configuration();
    for (field43, field44) in [(-1.0, 0.0), (3.0, 4.0), (f64::NAN, f64::INFINITY)] {
        let mut loaded = configuration();
        set(&mut loaded, 42, 100.0);
        set(&mut loaded, 43, field43);
        set(&mut loaded, 44, field44);
        let bytes = encode(
            &StructuredParameterMetadata::for_product_version("test"),
            &loaded,
            &AsciiText,
        )
        .unwrap();
        let result = decode(&bytes, &loaded, &defaults, &AsciiText).unwrap();
        let mut expected = loaded.configuration;
        expected[336..344].copy_from_slice(&defaults.configuration[336..344]);
        if field43 <= 0.0 {
            expected[344..352].copy_from_slice(&defaults.configuration[344..352]);
        }
        if field44 <= 0.0 {
            expected[352..360].copy_from_slice(&defaults.configuration[352..360]);
        }
        assert_eq!(result.configuration, expected);
        assert_eq!(result.comment, loaded.comment);
    }
}

#[test]
fn malformed_wrong_kind_unknown_revisions_and_trailing_data_fail_without_mutation() {
    let record = configuration();
    let valid = encode(
        &StructuredParameterMetadata::for_product_version("test"),
        &record,
        &AsciiText,
    )
    .unwrap();
    let prefix = record.clone();
    let mut variants = vec![
        valid[..10].to_vec(),
        valid[..valid.len() - 1].to_vec(),
        frame(0x25, &[0; 404]),
        frame(0x20, &[0; 404]),
    ];
    let mut wrong_title = valid.clone();
    wrong_title[20] = b'X';
    variants.push(wrong_title);
    let mut trailing = valid.clone();
    trailing.push(0);
    variants.push(trailing);
    let mut invalid_count = record.configuration.to_vec();
    invalid_count.extend_from_slice(&(-1_i32).to_le_bytes());
    variants.push(frame(0x24, &invalid_count));
    let mut invalid_unicode = record.configuration.to_vec();
    invalid_unicode.extend_from_slice(&1_u32.to_le_bytes());
    invalid_unicode.extend_from_slice(&0xd800_u16.to_le_bytes());
    variants.push(frame(0x24, &invalid_unicode));
    variants.push(frame(0x23, &ansi_payload(&record, 400, &[0xe9])));
    for bytes in variants {
        assert!(decode(&bytes, &record, &record, &AsciiText).is_err());
    }
    for length in 0..valid.len() {
        assert!(decode(&valid[..length], &record, &record, &AsciiText).is_err());
    }
    assert_eq!(record, prefix);
}

struct TestPath(std::path::PathBuf);
impl TestPath {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp");
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder.join(format!(
            "prm-codec-{}-{}.PRM",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )))
    }
}
impl Drop for TestPath {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn structured_adapter_replaces_only_the_requested_context_and_preserves_files_on_encode_errors() {
    let bound = configuration();
    let mut other = bound.clone();
    other.comment = "Other record".into();
    other.configuration[0] ^= 0xff;
    let mut codec = ObssParameterCodec::new(bound.clone(), bound.clone(), AsciiText);
    let path = TestPath::new();
    let mut metadata = StructuredParameterMetadata::for_product_version("test");
    assert_eq!(codec.write(&path.0, &metadata, &other).unwrap(), 0);
    let original = std::fs::read(&path.0).unwrap();
    let temporary = codec
        .read(&path.0, StructuredReadMode::TemporaryRecord)
        .unwrap();
    assert_eq!(temporary.record, Some(other.clone()));
    assert_eq!(codec.bound_record(), &bound);
    let applied = codec
        .read(&path.0, StructuredReadMode::BoundContext)
        .unwrap();
    assert!(applied.record.is_none());
    assert_eq!(codec.bound_record(), &other);
    metadata.product = "X".repeat(255);
    assert!(codec.write(&path.0, &metadata, &bound).is_err());
    assert_eq!(std::fs::read(&path.0).unwrap(), original);
    metadata.product = "Owned product".into();
    metadata.title = "Wrong file kind";
    assert!(codec.write(&path.0, &metadata, &bound).is_err());
    assert_eq!(std::fs::read(&path.0).unwrap(), original);
    std::fs::write(&path.0, b"bad input").unwrap();
    assert!(
        codec
            .read(&path.0, StructuredReadMode::BoundContext)
            .is_err()
    );
    assert_eq!(codec.bound_record(), &other);
}

struct Latin1;
impl AnsiTextCodec for Latin1 {
    fn encode(&self, text: &str) -> io::Result<Vec<u8>> {
        text.chars()
            .map(|character| u8::try_from(u32::from(character)).map_err(io::Error::other))
            .collect()
    }
    fn decode(&self, bytes: &[u8]) -> io::Result<String> {
        Ok(bytes.iter().copied().map(char::from).collect())
    }
}

#[test]
fn caller_supplied_ansi_policy_decodes_legacy_comments_without_replacement_characters() {
    let record = configuration();
    let bytes = frame(0x23, &ansi_payload(&record, 400, b"Own\xe9d comment"));
    assert!(decode(&bytes, &record, &record, &AsciiText).is_err());
    let decoded = decode(&bytes, &record, &record, &Latin1).unwrap();
    assert_eq!(decoded.comment, "Ownéd comment");
    let mut metadata = StructuredParameterMetadata::for_product_version("test");
    metadata.product = "Ownéd product".into();
    let bytes = encode(&metadata, &decoded, &Latin1).unwrap();
    assert_eq!(decode(&bytes, &record, &record, &Latin1).unwrap(), decoded);
}

#[derive(Default)]
struct Statuses(Vec<u32>);
impl AnalysisParameterStatusRecorder for Statuses {
    fn record_status(&mut self, status: u32) {
        self.0.push(status);
    }
}

#[test]
fn existing_structured_file_api_uses_the_real_codec_without_invented_row_definitions() {
    let original = configuration();
    let mut codec = ObssParameterCodec::new(original.clone(), original.clone(), AsciiText);
    let path = TestPath::new();
    let mut statuses = Statuses::default();
    save_analysis_parameter_file(
        &path.0,
        AnalysisParameterFormat::Structured,
        "test",
        &original,
        &[],
        &[],
        &mut codec,
        &InvariantAnalysisParameterTextCodec,
        &mut statuses,
    )
    .unwrap();
    let mut output = NativeAnalysisParameterRecord::default();
    load_analysis_parameter_file(
        &path.0,
        AnalysisParameterFormat::Structured,
        NativeAnalysisParameterTarget::Replace(&mut output),
        &[],
        &mut [],
        &mut codec,
        &InvariantAnalysisParameterTextCodec,
        &mut statuses,
    )
    .unwrap();
    assert_eq!(output, original);
    assert!(statuses.0.is_empty());
    assert_eq!(codec.bound_record(), &original);
}

#[test]
fn installed_parameter_sets_decode_from_runtime_files_without_embedding_them() {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return;
    };
    let home = std::path::PathBuf::from(home);
    let default_bytes = std::fs::read(home.join("default.PRM")).unwrap();
    let mut source = crate::obss::Container::open(Cursor::new(&default_bytes)).unwrap();
    let parameter = source.find(0xf28c).unwrap().unwrap();
    assert_eq!(parameter.sub, 0x23);
    let payload = source.read(parameter).unwrap();
    let mut defaults = NativeAnalysisParameterRecord::default();
    defaults.configuration.copy_from_slice(&payload[..400]);
    let mut count = 0;
    for entry in std::fs::read_dir(home).unwrap() {
        let path = entry.unwrap().path();
        if !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("prm"))
        {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let decoded = decode(&bytes, &defaults, &defaults, &AsciiText).unwrap();
        let modern = encode(
            &StructuredParameterMetadata::for_product_version("test"),
            &decoded,
            &AsciiText,
        )
        .unwrap();
        assert_eq!(
            decode(&modern, &defaults, &defaults, &AsciiText).unwrap(),
            decoded
        );
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        count += 1;
    }
    assert!(count > 0);
}

#[test]
fn prm_port_prevents_silent_resets_on_reopen() -> io::Result<()> {
    use tiara_format_ports::{Export, Import};
    let defaults = configuration();
    let metadata = StructuredParameterMetadata::for_product_version("16");
    let port = obss::Prm {
        baseline: &defaults,
        defaults: &defaults,
        metadata: &metadata,
        codec: &AsciiText,
    };
    let mut record = defaults.clone();
    record.comment = "Δ 🦀".into();
    let mut bytes = Vec::new();
    port.export(&record, &mut bytes)?;
    assert_eq!(port.import(&bytes)?, record);
    bytes.clear();
    set(&mut record, 42, 0.0);
    assert!(port.export(&record, &mut bytes).is_err());
    assert!(bytes.is_empty());
    Ok(())
}
