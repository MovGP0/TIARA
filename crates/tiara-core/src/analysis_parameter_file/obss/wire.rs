use super::super::{NativeAnalysisParameterRecord, StructuredParameterMetadata};
use std::io;
use tiara_format_analysis_parameters::{self as prm, AnsiTextCodec, ParameterFile, Parameters};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

/// Project a standalone file using the caller's saved context and solver defaults.
pub struct Prm<'a, T> {
    pub baseline: &'a NativeAnalysisParameterRecord,
    pub defaults: &'a NativeAnalysisParameterRecord,
    pub metadata: &'a StructuredParameterMetadata,
    pub codec: &'a T,
}

impl<T> ImportMapper<ParameterFile, NativeAnalysisParameterRecord> for Prm<'_, T> {
    type Error = io::Error;

    fn to_model(&self, file: &ParameterFile) -> io::Result<NativeAnalysisParameterRecord> {
        project(&file.parameters, self.baseline, self.defaults)
    }
}

impl<T> ExportMapper<NativeAnalysisParameterRecord, ParameterFile> for Prm<'_, T> {
    type Error = io::Error;

    fn to_record(&self, record: &NativeAnalysisParameterRecord) -> io::Result<ParameterFile> {
        let file = to_file(self.metadata, record);
        if self.to_model(&file)? != *record {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Reopening this PRM would reset an analysis parameter to its default.",
            ));
        }
        Ok(file)
    }
}

impl<T: AnsiTextCodec> Import<NativeAnalysisParameterRecord> for Prm<'_, T> {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<NativeAnalysisParameterRecord> {
        self.to_model(&prm::decode(bytes, self.codec)?)
    }
}

impl<T: AnsiTextCodec> Export<NativeAnalysisParameterRecord> for Prm<'_, T> {
    type Error = io::Error;
    fn export(
        &self,
        model: &NativeAnalysisParameterRecord,
        output: &mut dyn io::Write,
    ) -> io::Result<()> {
        output.write_all(&prm::encode(&self.to_record(model)?, self.codec)?)
    }
}

fn to_file(
    metadata: &StructuredParameterMetadata,
    record: &NativeAnalysisParameterRecord,
) -> ParameterFile {
    ParameterFile {
        reserved: [0; 4],
        header: [
            metadata.title,
            metadata.version,
            metadata.format_date,
            metadata.description,
            &metadata.product,
            metadata.copyright,
        ]
        .map(str::to_owned),
        omitted_terminators: [false; 6],
        parameters: Parameters {
            revision: 0x24,
            configuration: record.configuration.to_vec(),
            comment: record.comment.clone(),
        },
    }
}

/// Writes the source-backed revision 24 configuration and UTF-16 comment.
/// Parameter bytes are opaque: this function supplies no row/solver mapping.
/// # Errors
/// Rejects unrepresentable header text and oversized output before writing.
pub fn encode(
    metadata: &StructuredParameterMetadata,
    record: &NativeAnalysisParameterRecord,
    codec: &impl AnsiTextCodec,
) -> io::Result<Vec<u8>> {
    prm::encode(&to_file(metadata, record), codec)
}

/// Reads revisions 22, 23 and 24 with caller-owned baseline and defaults.
///
/// Repairs the three fields at native offsets 6AA, 6B2 and 6BA exactly as
/// `FUN_014ab7b0`; the meanings of those fields remain outside this codec.
/// # Errors
/// Refuses malformed, unsupported or ambiguous containers without mutation.
pub fn decode(
    bytes: &[u8],
    baseline: &NativeAnalysisParameterRecord,
    defaults: &NativeAnalysisParameterRecord,
    codec: &impl AnsiTextCodec,
) -> io::Result<NativeAnalysisParameterRecord> {
    project(&prm::decode(bytes, codec)?.parameters, baseline, defaults)
}

fn project(
    parameters: &Parameters,
    baseline: &NativeAnalysisParameterRecord,
    defaults: &NativeAnalysisParameterRecord,
) -> io::Result<NativeAnalysisParameterRecord> {
    let source = &parameters.configuration;
    let prefix = source.len();
    if !matches!(parameters.revision, 0x22..=0x24)
        || prm::configuration_size(parameters.revision) != Some(prefix)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid PRM configuration size or revision.",
        ));
    }
    let mut record = baseline.clone();
    record.configuration[..prefix].copy_from_slice(source);
    record.comment.clone_from(&parameters.comment);
    // Native base 55A: 6AA is always reset for these revisions. 6B2 and 6BA
    // receive defaults only when their loaded values are non-positive.
    for offset in [0x150, 0x158, 0x160] {
        let value = f64::from_le_bytes(std::array::from_fn(|index| {
            record.configuration[offset + index]
        }));
        if offset == 0x150 || value <= 0.0 {
            record.configuration[offset..offset + 8]
                .copy_from_slice(&defaults.configuration[offset..offset + 8]);
        }
    }
    Ok(record)
}
