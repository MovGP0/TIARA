use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::Path;

pub mod obss;
pub mod settings;

#[cfg(test)]
#[path = "analysis_parameter_file/obss_tests.rs"]
mod obss_tests;

pub const ANALYSIS_PARAMETER_COUNT: usize = 45;
pub use tiara_circuit::schematic_file::{NATIVE_CONFIGURATION_SIZE, NativeAnalysisParameterRecord};

const TEXT_HEADING: &str = "Parameter Value";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisParameterFormat {
    Structured,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisParameterKind {
    Integer,
    Boolean,
    Choice(Vec<String>),
    FloatingPoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisParameterDefinition {
    pub name: String,
    pub line_position: usize,
    pub kind: AnalysisParameterKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuredParameterMetadata {
    pub title: &'static str,
    pub version: &'static str,
    pub format_date: &'static str,
    pub description: &'static str,
    pub product: String,
    pub copyright: &'static str,
}

impl StructuredParameterMetadata {
    #[must_use]
    pub fn for_product_version(product_version: &str) -> Self {
        Self {
            title: "Analysis parameters",
            version: "V1.00",
            format_date: "02/02/96 17:00 CET",
            description: "Analysis parameters of a circuit.",
            product: format!("TINA {product_version}"),
            copyright: "(c) Copyright 1993,94,95,96 DesignSoft Inc.\n\rAll rights reserved.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructuredReadMode {
    TemporaryRecord,
    BoundContext,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuredReadResult {
    pub record: Option<NativeAnalysisParameterRecord>,
    pub status: u32,
}

/// Adapter for structured PRM files. See [`obss::ObssParameterCodec`].
///
/// Implementations must apply a `BoundContext` read to their bound context.
/// A `TemporaryRecord` read must return the decoded record for the core loader
/// to copy into its output.
pub trait StructuredParameterCodec {
    /// Writes one structured PRM file and returns its final status value.
    ///
    /// # Errors
    ///
    /// Returns the first file or format error.
    fn write(
        &mut self,
        path: &Path,
        metadata: &StructuredParameterMetadata,
        record: &NativeAnalysisParameterRecord,
    ) -> io::Result<u32>;

    /// Reads one structured PRM file and returns its decoded result and status.
    ///
    /// # Errors
    ///
    /// Returns the first file or format error.
    fn read(&mut self, path: &Path, mode: StructuredReadMode) -> io::Result<StructuredReadResult>;
}

pub trait AnalysisParameterStatusRecorder {
    fn record_status(&mut self, status: u32);
}

pub trait AnalysisParameterTextCodec {
    #[must_use]
    fn format_float(&self, value: f64) -> String;

    /// Parses a localized floating-point token.
    ///
    /// # Errors
    ///
    /// Returns an error when the token is not a valid number.
    fn parse_float(&self, token: &str) -> Result<f64, AnalysisParameterFileError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct InvariantAnalysisParameterTextCodec;

impl AnalysisParameterTextCodec for InvariantAnalysisParameterTextCodec {
    fn format_float(&self, value: f64) -> String {
        value.to_string()
    }

    fn parse_float(&self, token: &str) -> Result<f64, AnalysisParameterFileError> {
        token
            .parse()
            .map_err(|_| AnalysisParameterFileError::InvalidFloat(token.to_owned()))
    }
}

pub enum NativeAnalysisParameterTarget<'a> {
    Replace(&'a mut NativeAnalysisParameterRecord),
    BoundContext,
}

#[derive(Debug)]
pub enum AnalysisParameterFileError {
    Io(io::Error),
    DefinitionCount { actual: usize },
    InvalidLinePosition { parameter: usize, position: usize },
    MissingTemporaryRecord,
    InvalidInteger(String),
    InvalidFloat(String),
    InvalidChoiceIndex { parameter: usize, index: i64 },
    UnknownChoice { parameter: usize, value: String },
}

impl fmt::Display for AnalysisParameterFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::DefinitionCount { actual } => write!(
                formatter,
                "Expected {ANALYSIS_PARAMETER_COUNT} parameter definitions, got {actual}."
            ),
            Self::InvalidLinePosition {
                parameter,
                position,
            } => write!(
                formatter,
                "Parameter {parameter} has invalid line position {position}."
            ),
            Self::MissingTemporaryRecord => {
                formatter.write_str("The structured reader did not return a temporary record.")
            }
            Self::InvalidInteger(value) => write!(formatter, "Invalid integer value: {value}"),
            Self::InvalidFloat(value) => write!(formatter, "Invalid floating-point value: {value}"),
            Self::InvalidChoiceIndex { parameter, index } => {
                write!(
                    formatter,
                    "Parameter {parameter} has invalid choice index {index}."
                )
            }
            Self::UnknownChoice { parameter, value } => {
                write!(
                    formatter,
                    "Parameter {parameter} has unknown choice: {value}"
                )
            }
        }
    }
}

impl std::error::Error for AnalysisParameterFileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::DefinitionCount { .. }
            | Self::InvalidLinePosition { .. }
            | Self::MissingTemporaryRecord
            | Self::InvalidInteger(_)
            | Self::InvalidFloat(_)
            | Self::InvalidChoiceIndex { .. }
            | Self::UnknownChoice { .. } => None,
        }
    }
}

impl From<io::Error> for AnalysisParameterFileError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

/// Ports Ghidra function `FUN_014ae370` at `0x014AE370`.
///
/// Format zero maps to [`AnalysisParameterFormat::Structured`]. It supplies
/// the recovered PRM metadata to a format adapter and records a nonzero final
/// status. Other format values map to a positional text table. The standard
/// library supplies the text file and buffered I/O. A CSV crate was rejected
/// because this format uses fixed line positions and trailing typed tokens,
/// not CSV records. [`StructuredParameterCodec`] keeps structured file I/O
/// separate from the parameter-definition and application-state mappings.
///
/// # Errors
///
/// Returns the first definition, value, file, or format error. A text file can
/// contain partial output after an error; no rollback is attempted.
#[allow(clippy::too_many_arguments)]
pub fn save_analysis_parameter_file(
    path: impl AsRef<Path>,
    format: AnalysisParameterFormat,
    product_version: &str,
    native_record: &NativeAnalysisParameterRecord,
    definitions: &[AnalysisParameterDefinition],
    values: &[f64],
    structured_codec: &mut dyn StructuredParameterCodec,
    text_codec: &dyn AnalysisParameterTextCodec,
    status_recorder: &mut dyn AnalysisParameterStatusRecorder,
) -> Result<(), AnalysisParameterFileError> {
    match format {
        AnalysisParameterFormat::Structured => {
            let metadata = StructuredParameterMetadata::for_product_version(product_version);
            let status = structured_codec.write(path.as_ref(), &metadata, native_record)?;
            record_nonzero_status(status, status_recorder);
            Ok(())
        }
        AnalysisParameterFormat::Text => {
            let file = File::create(path)?;
            let mut output = BufWriter::new(file);
            write_analysis_parameter_text(&mut output, definitions, values, text_codec)?;
            output.flush().map_err(Into::into)
        }
    }
}

/// Ports Ghidra function `FUN_014aeb50` at `0x014AEB50`.
///
/// A structured temporary read replaces all 400 configuration bytes and the
/// comment before a nonzero reader status is recorded. A bound-context read is
/// applied by the structured adapter and does not copy to the supplied output.
/// Text input skips its heading, maps each remaining fixed line position to
/// the last matching one of 45 definitions, and updates only recognized shared
/// values. It does not reset unspecified values or change the native comment.
/// Standard buffered I/O is sufficient. Locale-aware number presentation stays
/// behind [`AnalysisParameterTextCodec`] instead of selecting a locale crate
/// without a recovered locale policy.
///
/// # Errors
///
/// Returns the first definition, parse, file, or format error. Values applied
/// before an error remain changed, matching the recovered non-atomic loader.
#[allow(clippy::too_many_arguments)]
pub fn load_analysis_parameter_file(
    path: impl AsRef<Path>,
    format: AnalysisParameterFormat,
    target: NativeAnalysisParameterTarget<'_>,
    definitions: &[AnalysisParameterDefinition],
    shared_values: &mut [f64],
    structured_codec: &mut dyn StructuredParameterCodec,
    text_codec: &dyn AnalysisParameterTextCodec,
    status_recorder: &mut dyn AnalysisParameterStatusRecorder,
) -> Result<(), AnalysisParameterFileError> {
    match format {
        AnalysisParameterFormat::Structured => {
            let mode = match target {
                NativeAnalysisParameterTarget::Replace(_) => StructuredReadMode::TemporaryRecord,
                NativeAnalysisParameterTarget::BoundContext => StructuredReadMode::BoundContext,
            };
            let result = structured_codec.read(path.as_ref(), mode)?;

            if let NativeAnalysisParameterTarget::Replace(output) = target {
                let record = result
                    .record
                    .ok_or(AnalysisParameterFileError::MissingTemporaryRecord)?;
                *output = record;
            }
            record_nonzero_status(result.status, status_recorder);
            Ok(())
        }
        AnalysisParameterFormat::Text => {
            let file = File::open(path)?;
            let input = BufReader::new(file);
            import_analysis_parameter_text(input, definitions, shared_values, text_codec)
        }
    }
}

/// Writes the recovered positional TXT representation.
///
/// # Errors
///
/// Returns the first definition, value, or output error.
pub fn write_analysis_parameter_text(
    mut output: impl Write,
    definitions: &[AnalysisParameterDefinition],
    values: &[f64],
    codec: &dyn AnalysisParameterTextCodec,
) -> Result<(), AnalysisParameterFileError> {
    validate_inputs(definitions, values)?;
    let mut lines = vec![String::new(); ANALYSIS_PARAMETER_COUNT + 1];
    TEXT_HEADING.clone_into(&mut lines[0]);

    for (parameter, definition) in definitions.iter().enumerate() {
        let token = format_value(parameter, definition, values[parameter], codec)?;
        lines[definition.line_position] = format!("{} {token}", definition.name);
    }

    for line in lines {
        writeln!(output, "{line}")?;
    }
    Ok(())
}

/// Imports the recovered positional TXT representation into shared values.
///
/// # Errors
///
/// Returns the first definition, input, or typed-value error.
pub fn import_analysis_parameter_text(
    input: impl BufRead,
    definitions: &[AnalysisParameterDefinition],
    shared_values: &mut [f64],
    codec: &dyn AnalysisParameterTextCodec,
) -> Result<(), AnalysisParameterFileError> {
    validate_inputs(definitions, shared_values)?;

    for (line_index, line) in input.lines().enumerate() {
        let line = line?;
        if line_index == 0 {
            continue;
        }
        let line_position = line_index;
        let Some(parameter) = definitions
            .iter()
            .rposition(|definition| definition.line_position == line_position)
        else {
            continue;
        };
        let token = trailing_token(&line);
        shared_values[parameter] = parse_value(parameter, &definitions[parameter], token, codec)?;
    }
    Ok(())
}

fn validate_inputs(
    definitions: &[AnalysisParameterDefinition],
    values: &[f64],
) -> Result<(), AnalysisParameterFileError> {
    if definitions.len() != ANALYSIS_PARAMETER_COUNT {
        return Err(AnalysisParameterFileError::DefinitionCount {
            actual: definitions.len(),
        });
    }
    if values.len() != ANALYSIS_PARAMETER_COUNT {
        return Err(AnalysisParameterFileError::DefinitionCount {
            actual: values.len(),
        });
    }
    for (parameter, definition) in definitions.iter().enumerate() {
        if !(1..=ANALYSIS_PARAMETER_COUNT).contains(&definition.line_position) {
            return Err(AnalysisParameterFileError::InvalidLinePosition {
                parameter,
                position: definition.line_position,
            });
        }
    }
    Ok(())
}

fn format_value(
    parameter: usize,
    definition: &AnalysisParameterDefinition,
    value: f64,
    codec: &dyn AnalysisParameterTextCodec,
) -> Result<String, AnalysisParameterFileError> {
    match &definition.kind {
        AnalysisParameterKind::Integer | AnalysisParameterKind::Boolean => {
            Ok(rounded_integer(value)?.to_string())
        }
        AnalysisParameterKind::Choice(choices) => {
            let index = rounded_integer(value)?;
            let index = usize::try_from(index)
                .map_err(|_| AnalysisParameterFileError::InvalidChoiceIndex { parameter, index })?;
            choices.get(index).cloned().ok_or_else(|| {
                AnalysisParameterFileError::InvalidChoiceIndex {
                    parameter,
                    index: i64::try_from(index).unwrap_or(i64::MAX),
                }
            })
        }
        AnalysisParameterKind::FloatingPoint => Ok(codec.format_float(value)),
    }
}

fn parse_value(
    parameter: usize,
    definition: &AnalysisParameterDefinition,
    token: &str,
    codec: &dyn AnalysisParameterTextCodec,
) -> Result<f64, AnalysisParameterFileError> {
    match &definition.kind {
        AnalysisParameterKind::Integer | AnalysisParameterKind::Boolean => token
            .parse::<i32>()
            .map(f64::from)
            .map_err(|_| AnalysisParameterFileError::InvalidInteger(token.to_owned())),
        AnalysisParameterKind::Choice(choices) => choices
            .iter()
            .rposition(|choice| choice == token)
            .map(|index| u32::try_from(index).map(f64::from))
            .transpose()
            .map_err(|_| AnalysisParameterFileError::UnknownChoice {
                parameter,
                value: token.to_owned(),
            })?
            .ok_or_else(|| AnalysisParameterFileError::UnknownChoice {
                parameter,
                value: token.to_owned(),
            }),
        AnalysisParameterKind::FloatingPoint => codec.parse_float(token),
    }
}

fn rounded_integer(value: f64) -> Result<i64, AnalysisParameterFileError> {
    let rounded = value.round().to_string();
    rounded
        .parse()
        .map_err(|_| AnalysisParameterFileError::InvalidInteger(rounded))
}

fn trailing_token(line: &str) -> &str {
    line.rsplit_once(' ').map_or(line, |(_, token)| token)
}

fn record_nonzero_status(status: u32, status_recorder: &mut dyn AnalysisParameterStatusRecorder) {
    if status != 0 {
        status_recorder.record_status(status);
    }
}

#[cfg(test)]
#[path = "analysis_parameter_file_tests.rs"]
mod analysis_parameter_file_tests;
