//! Reading native TINA circuit files.
//!
//! A `.TSC` file is an OBSS container. Its circuit payload is a stream of
//! typed records and can be stored directly or compressed with zlib. This
//! module reads that native form. It does not put a different format under the
//! `.tsc` extension.

use std::collections::BTreeSet;
use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};

use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
pub(crate) use tiara_format_tsc::Record as NativeRecord;
use tiara_format_tsc::{
    Container as NativeContainer, Descriptor, EMBEDDED_CIRCUIT_TAG, embedded_range,
    parse_record_prefix,
};
use tiara_obss::END_TAG as END_RECORD_TAG;

use crate::schematic_document::{Document, Id, Note, Part, Point, Rotation, Sheet, Wire, WireKind};
use crate::stock_components::{FLAGGED_MACRO_PIN_TAG, MACRO_PIN_TAG};

#[path = "schematic_file_ac_transfer.rs"]
mod ac_transfer;
#[path = "schematic_file_ac_views.rs"]
mod ac_views;
#[path = "schematic_file_serial.rs"]
mod serial;
pub use serial::SerialSequence;
#[path = "schematic_file_adder.rs"]
pub(crate) mod adder;
#[path = "schematic_file_round_trip.rs"]
mod checked;
#[path = "schematic_file_clipboard.rs"]
mod clipboard;
#[cfg(test)]
#[path = "schematic_file_control_tests.rs"]
mod control_tests;
#[path = "schematic_file_design.rs"]
mod design;
pub(crate) use design::{read_design, write_design};
#[path = "schematic_file_digital.rs"]
pub mod digital;
#[path = "schematic_file_digital_create.rs"]
pub(crate) mod digital_create;
#[path = "schematic_file_draft_export.rs"]
mod draft_export;
pub use draft_export::export_circuit;
#[path = "schematic_file_curves.rs"]
mod curves;
#[path = "schematic_file_header.rs"]
mod header;
#[path = "schematic_file_impedance.rs"]
mod impedance;
pub use impedance::is_meter as is_impedance_meter_tag;
#[path = "schematic_file_initial_condition.rs"]
pub(crate) mod initial_condition;
#[path = "schematic_file_markers.rs"]
mod markers;
#[path = "schematic_file_mcu.rs"]
mod mcu;
#[path = "schematic_file_module_name.rs"]
pub(crate) mod module_name;
#[path = "schematic_file_multiplier.rs"]
pub(crate) mod multiplier;
#[path = "schematic_file_macro.rs"]
pub(crate) mod native_macro;
pub use mcu::NativeMcu;
#[path = "schematic_file_operating_point.rs"]
mod operating_point;
#[path = "schematic_file_parameter_steps.rs"]
pub(crate) mod parameter_steps;
#[path = "schematic_file_parameters.rs"]
pub(crate) mod parameters;
#[path = "schematic_file_passives.rs"]
pub(crate) mod passives;
#[path = "pcb_only_macro.rs"]
pub mod pcb_only_macro;
#[path = "schematic_file_pictures.rs"]
mod pictures;
#[path = "schematic_file_potentiometer.rs"]
pub(crate) mod potentiometer;
#[path = "schematic_file_precision.rs"]
mod precision;
#[path = "schematic_file_properties.rs"]
mod properties;
#[path = "schematic_file_sources.rs"]
pub(crate) mod sources;
#[path = "schematic_file_speaker.rs"]
pub(crate) mod speaker;
#[path = "schematic_file_stock.rs"]
mod stock;
#[path = "schematic_file_text.rs"]
pub(crate) mod texts;
#[path = "schematic_file_title_blocks.rs"]
mod title_blocks;
#[path = "schematic_file_transient.rs"]
mod transient;
#[path = "schematic_file_wire_ids.rs"]
mod wire_ids;
#[path = "schematic_file_wire_junctions.rs"]
mod wire_junctions;

pub use ac_transfer::{
    AcTransferSetup, AcTransferSetupEdit, ac_transfer_setup, prepare_ac_transfer_setup,
};
pub use ac_views::{AcDiagram, ac_transfer_diagrams};
pub use clipboard::{CLIPBOARD_FORMAT_NAME, decode_clipboard, encode_clipboard};
pub use passives::StorageStartup;
pub use pictures::{EmbeddedPicture, PictureAppearance, PictureContent, PictureProperties};
pub(crate) use sources::GeneratorWaveform;
pub use sources::{
    GeneratorSignal, GeneratorSignalKind, Pwl, PwlOptions, decode_pwl_text, encode_pwl_text,
};
pub use texts::{EQUATION_CLIPBOARD_FORMAT, encode_equation_clipboard};
pub use transient::{
    SavedTransientInitialState, TransientIntegration, TransientIntegrationMethod, TransientSetup,
    TransientSetupEdit, prepare_transient_setup, transient_setup,
};

/// Saved electrical state of a two-terminal native part. The property
/// belongs to the component, independently of its nominal value or signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum ComponentFault {
    #[default]
    Normal = 0,
    Open = 1,
    Short = 2,
}

impl TryFrom<u8> for ComponentFault {
    type Error = &'static str;

    fn try_from(mode: u8) -> Result<Self, Self::Error> {
        match mode {
            0 => Ok(Self::Normal),
            1 => Ok(Self::Open),
            2 => Ok(Self::Short),
            _ => Err("its component fault state is unsupported"),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum NativeLinearModel {
    InitialVoltage(initial_condition::Model),
    Passive(passives::Model),
    Potentiometer(potentiometer::Model),
    DcSource(sources::Model),
    Generator(sources::Model),
    Speaker(speaker::Model),
    Multiplier(multiplier::Model),
    Adder(adder::Model),
}

/// What a circuit is called, without the dot.
pub const EXTENSION: &str = "tsc";

/// What the file picker calls the kind, as the original's own dialog does.
pub const FILTER_NAME: &str = "TINA Circuit";

const MAGIC: &[u8; 7] = &tiara_obss::MAGIC;
const WIRE_RECORD_TAG: u16 = 0x0100;
const FIRST_COMPONENT_TAG: u16 = 0x0203;
const GROUND_RECORD_TAG: u16 = 0x0203;
const FIRST_ANALYSIS_TAG: u16 = 0xf000;
/// Native coordinate units in one schematic grid square.
pub const NATIVE_UNITS_PER_GRID_SQUARE: i32 = 8;
const CURRENT_WIRE_VERSION: u16 = 0x17;
pub const MACRO_RECORD_TAG: u16 = 0x023a;
const MAX_MACRO_DEPTH: usize = 32;

type EncodedOriginalRecords = (
    Vec<NativeRecord>,
    BTreeSet<u32>,
    Option<NativeRecord>,
    Vec<u32>,
);

struct NativeComponent {
    body_offset: Option<usize>,
    kind: String,
    at: Point,
    rotation: Rotation,
    mirrored: bool,
    label: String,
    value: String,
}

/// What can go wrong on the way to or from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The file could not be read. The text is the system's own.
    Io(String),
    /// The file is not a native TINA circuit container.
    NotACircuit,
    /// The circuit descriptor is a native version that is not understood.
    UnsupportedCircuitVersion(String),
    /// The native record stream is damaged.
    Corrupt(String),
    /// Changed native records cannot yet be written safely.
    NativeWriteUnsupported,
    /// The original parameter-definition record encoding is not verified.
    NativeGlobalParametersUnsupported,
    /// No native encoding is verified for the Generator matching option.
    NativeGeneratorMatchingUnsupported,
    /// The native command-list and subtype-4 text encodings are not verified.
    NativeSpiceCommandsUnsupported,
    /// A verified native stock symbol has no installed geometry or pins.
    NativeSymbolUnavailable(String),
    /// Ground does not have the normal native caption/transform header.
    NativeGroundEditUnsupported,
    /// A native passive value edit must supply a finite numeric value.
    NativePassiveValueUnsupported,
    /// An edited native value did not evaluate in the circuit's parameter scope.
    NativeValueExpression(String),
    /// A native sweep target cannot be safely preserved by an edit.
    NativeParameterSteps(String),
    /// The legacy passive record stores a number without expression text.
    NativePassiveDecimalRequired,
    /// A native DC source edit must supply a finite numeric value.
    NativeDcValueUnsupported,
    /// The legacy DC source record stores a number without expression text.
    NativeDcDecimalRequired,
    /// A known modern component has an incomplete or unsupported header.
    UnsupportedComponentHeader(u16, u16),
    /// An object or its saved settings have no checked clipboard representation.
    UnsupportedClipboardRecord(u16, u16),
    /// A TIARA selection contains objects that cannot yet be exchanged with TINA.
    UnsupportedClipboardSelection,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NativeGeneratorMatchingUnsupported => {
                write!(f, "Generator matching requires a TIARA draft (.tsm).")
            }
            Self::NativeSpiceCommandsUnsupported => {
                write!(f, "Native SPICE command encoding is not supported yet")
            }
            Self::NativeGlobalParametersUnsupported => write!(
                f,
                "These global parameter edits cannot be stored in the native circuit"
            ),
            Self::Io(what) | Self::Corrupt(what) => write!(f, "{what}"),
            Self::NotACircuit => write!(f, "this is not a native TINA circuit"),
            Self::UnsupportedClipboardRecord(tag, version) => write!(
                f,
                "TINA clipboard record 0x{tag:04X} revision 0x{version:04X} is not supported"
            ),
            Self::UnsupportedClipboardSelection => {
                write!(
                    f,
                    "This selection contains objects that cannot be copied to the TINA clipboard"
                )
            }
            Self::UnsupportedCircuitVersion(version) => {
                write!(f, "TINA circuit version {version} is not supported")
            }
            Self::NativeWriteUnsupported => write!(
                f,
                "this change has no safe native TINA representation; the source file was not changed"
            ),
            Self::NativeSymbolUnavailable(kind) => {
                write!(f, "Installed native {kind} symbol unavailable")
            }
            Self::NativeGroundEditUnsupported => write!(
                f,
                "Native Ground caption, value, rotation and mirroring changes are not supported yet"
            ),
            Self::NativePassiveValueUnsupported => {
                write!(f, "Enter a finite numeric value for the native component")
            }
            Self::NativeValueExpression(reason) | Self::NativeParameterSteps(reason) => {
                write!(f, "{reason}")
            }
            Self::NativePassiveDecimalRequired => {
                write!(
                    f,
                    "This TSC version stores the component value as a plain decimal"
                )
            }
            Self::NativeDcValueUnsupported => {
                write!(
                    f,
                    "Enter a finite numeric voltage or current for the native DC source"
                )
            }
            Self::NativeDcDecimalRequired => {
                write!(
                    f,
                    "This TSC version stores the DC source value as a plain decimal"
                )
            }
            Self::UnsupportedComponentHeader(tag, version) => write!(
                f,
                "Native component 0x{tag:04X} version 0x{version:04X} has an incomplete or unsupported header"
            ),
        }
    }
}

impl std::error::Error for Error {}

impl From<tiara_format_tsc::Error> for Error {
    fn from(error: tiara_format_tsc::Error) -> Self {
        use tiara_format_tsc::Error as Codec;
        match error {
            Codec::NotACircuit => Self::NotACircuit,
            Codec::UnsupportedCircuitVersion(v) => Self::UnsupportedCircuitVersion(v),
            Codec::Io(message) => Self::Io(message),
            Codec::Corrupt(message) => Self::Corrupt(message),
            Codec::RecordTooLarge => Self::NativeWriteUnsupported,
        }
    }
}

/// Convert the native OBSS circuit records to or from a schematic document.
#[derive(Debug, Clone, Copy)]
pub struct Tsc;

/// Storage policy for the outer TSC record stream. Embedded circuits have
/// no version descriptor and always keep their native representation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TscCompression {
    /// Keep the source format for round trips and use zlib for new circuits.
    #[default]
    Preserve,
    Raw,
    Zlib,
}

impl ImportMapper<NativeContainer, Document> for Tsc {
    type Error = Error;
    fn to_model(&self, container: &NativeContainer) -> Result<Document, Error> {
        let source = encode_container(container)?;
        project_container(container, &source, None)
    }
}

impl Import<Document> for Tsc {
    type Error = Error;
    fn import(&self, source: &[u8]) -> Result<Document, Error> {
        decode_with_symbols(source, None)
    }
}

impl ExportMapper<Document, NativeContainer> for Tsc {
    type Error = Error;
    fn to_record(&self, document: &Document) -> Result<NativeContainer, Error> {
        validate_export(document)?;
        let (container, ids) = map_with_ids(document)?;
        let reopened = self.to_model(&container)?;
        checked::validate(document, &reopened, &ids)?;
        Ok(container)
    }
}

impl Export<Document> for Tsc {
    type Error = Error;
    fn export(&self, document: &Document, output: &mut dyn Write) -> Result<(), Error> {
        TscCompression::Preserve.export(document, output)
    }
}

impl Export<Document> for TscCompression {
    type Error = Error;
    fn export(&self, document: &Document, output: &mut dyn Write) -> Result<(), Error> {
        let (source, _) = checked::encode_as(document, *self)?;
        output.write_all(&source)?;
        Ok(())
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

/// Reads a native TINA circuit.
///
/// # Errors
///
/// Returns [`Error::Io`] if the file cannot be read, [`Error::NotACircuit`]
/// if it is not an OBSS circuit, [`Error::UnsupportedCircuitVersion`] for an
/// unknown circuit descriptor, and [`Error::Corrupt`] for invalid native
/// records. Known modern components with incomplete headers return
/// [`Error::UnsupportedComponentHeader`] instead of being silently omitted.
pub fn read(path: &Path) -> Result<Document, Error> {
    decode(&std::fs::read(path)?)
}

/// Creates an empty native circuit with its default analysis settings in memory.
///
/// # Errors
/// Reports an invalid default native container.
pub fn new_document() -> Result<Document, Error> {
    decode(&encode(&Document::default())?)
}

fn decode(source: &[u8]) -> Result<Document, Error> {
    Tsc.import(source)
}

/// Reads native classes and initializes verified stock library pins.
/// This does not change source bytes or create an editor action.
///
/// # Errors
/// Returns the same native file and format errors as [`read`]. Classes with
/// neither a library drawing nor a verified TIARA drawing remain without pins.
/// Source labels never select a stock class.
pub fn read_with_symbols(
    path: &Path,
    symbols: &mut crate::symbol_library::SymbolLibrary,
) -> Result<Document, Error> {
    read_bytes_with_symbols(&std::fs::read(path)?, symbols)
}

/// Read a native circuit from memory with the same pin mapping as [`read_with_symbols`].
///
/// # Errors
/// Reports invalid or unsupported native records as [`read_with_symbols`] does.
pub fn read_bytes_with_symbols(
    source: &[u8],
    symbols: &mut crate::symbol_library::SymbolLibrary,
) -> Result<Document, Error> {
    decode_with_symbols(source, Some(symbols))
}

/// Read a captured wizard source. The draft mapper keeps an inert copy of
/// the entire input, including records that have no editable representation.
///
/// # Errors
/// Refuses undecodable circuits and ambiguous native terminal layouts.
pub fn read_macro_source(source: &[u8]) -> Result<Document, String> {
    let mut document = decode_macro_source(source, false)?;
    document.archive_macro_source();
    Ok(document)
}

/// Rebuild the electrical models skipped by the editable draft serializer.
/// A standalone analysis setting must never silently change the parent deck.
pub(crate) fn macro_simulation_source(source: &[u8]) -> Result<Document, String> {
    decode_macro_source(source, true)
}

fn decode_macro_source(source: &[u8], simulation: bool) -> Result<Document, String> {
    let container = decode_container(source).map_err(|why| why.to_string())?;
    if simulation {
        let settings = operating_point::read_run_settings(&container.records, false)?;
        if settings.shunt_conductance != 0. {
            return Err("A native macro has a nonzero shunt conductance.".into());
        }
        if header::parameter_rows(&container.records).is_none() {
            return Err("The native macro global parameter assignments are invalid.".into());
        }
    }
    for record in &container.records {
        if simulation && record.tag == WIRE_RECORD_TAG {
            let (points, _) = wire_point_data(&record.data).map_err(|why| why.to_string())?;
            if points
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| !native_point_on_grid(p, 0))
            {
                return Err("A native macro wire is off the connection grid.".into());
            }
        }
        // FUN_019a39e0 creates a different class for DDB flag 4. Never omit
        // one of these terminals or silently turn it into a scalar port.
        if record.tag == FLAGGED_MACRO_PIN_TAG {
            return Err(
                "This circuit contains a flagged Macro Pin (0x0297) that TIARA cannot map.".into(),
            );
        }
        if record.tag == MACRO_PIN_TAG
            && (!native_point_on_grid(&record.data, 0)
                || !component_label(record.version, &record.data).is_some_and(|(label, end)| {
                    !label.contains(char::REPLACEMENT_CHARACTER)
                        && has_component_body_pose(record.tag, record.version, &record.data[end..])
                }))
        {
            return Err(
                "A native Macro Pin has an unsupported label, position or orientation.".into(),
            );
        }
    }
    project_container(
        &container,
        source,
        Some(&mut crate::symbol_library::SymbolLibrary::default()),
    )
    .map_err(|why| why.to_string())
}

/// Checks the saved TSC mode and circuit parameters for a single DC operating point.
///
/// # Errors
/// Reports unavailable source bytes, an invalid layout, or a saved setting
/// that requires additional native simulation support.
pub fn validate_operating_point_settings(document: &Document) -> Result<(), String> {
    operating_point_settings(document).map(|_| ())
}

pub use operating_point::{NATIVE_CONFIGURATION_SIZE, NativeAnalysisParameterRecord};

/// Reads the native circuit's analysis parameters over the built-in defaults.
///
/// # Errors
/// Reports an unavailable source, a duplicate record, or an invalid configuration layout.
pub fn analysis_parameters(
    document: &Document,
    defaults: &NativeAnalysisParameterRecord,
) -> Result<NativeAnalysisParameterRecord, String> {
    if document.native_source().is_none() {
        return Ok(document
            .draft_analysis_parameters
            .as_ref()
            .unwrap_or(defaults)
            .clone());
    }
    operating_point::configuration(current_analysis_parameter_record(document)?, defaults)
}

/// Applies a parameter record to the current circuit as one undoable edit.
///
/// # Errors
/// Reports an invalid source or a value that the native file would discard.
pub fn set_analysis_parameters(
    sheet: &mut Sheet,
    parameters: NativeAnalysisParameterRecord,
    defaults: &NativeAnalysisParameterRecord,
) -> Result<(), String> {
    if analysis_parameters(sheet.document(), defaults)? == parameters {
        return Ok(());
    }
    if sheet.document().native_source().is_some() {
        let record = operating_point::encode_configuration(&parameters, defaults)?;
        sheet.set_native_analysis_records([record]);
    } else {
        sheet.set_draft_analysis_parameters(parameters);
    }
    Ok(())
}

fn current_analysis_parameter_record(document: &Document) -> Result<Option<&NativeRecord>, String> {
    saved_analysis_record(
        document,
        operating_point::ANALYSIS_PARAMETERS_TAG,
        "analysis parameter",
    )
}

/// Read the live parameter slot so a pending edit changes every compiled
/// passive, without requiring the user to save and reopen the circuit.
pub(crate) fn ambient_temperature(document: &Document) -> Result<f64, String> {
    if document.native_source().is_none() {
        return Ok(27.);
    }
    current_analysis_parameter_record(document)?.map_or(Ok(27.), operating_point::ambient)
}

fn current_run_settings(
    document: &Document,
    records: &[NativeRecord],
    allow_parameter_steps: bool,
) -> Result<operating_point::Settings, String> {
    let records = records
        .iter()
        .filter(|record| record.tag != operating_point::ANALYSIS_PARAMETERS_TAG)
        .chain(current_analysis_parameter_record(document)?);
    operating_point::read_run_settings(records, allow_parameter_steps)
}

pub(crate) fn operating_point_settings(
    document: &Document,
) -> Result<operating_point::Settings, String> {
    single_run_settings(document, None)
}

/// Visible SPICE annotation on a native sheet. This is a draft source only.
/// The separate command list may have been cleared while retaining the text.
///
/// # Errors
/// Refuses ambiguous or formatted annotations that cannot be read as plain rows.
pub fn spice_command_text(document: &Document) -> Result<Option<&str>, String> {
    let mut notes = document.notes().iter().filter(|note| {
        note.native_text
            .as_ref()
            .is_some_and(|text| text.mode == operating_point::SPICE_COMMAND_NOTE)
    });
    let Some(note) = notes.next() else {
        return Ok(None);
    };
    if notes.next().is_some() {
        return Err("The native circuit has multiple SPICE command notes.".into());
    }
    if !note.text_format.is_plain() {
        return Err("Formatted native SPICE command text cannot be used as a draft.".into());
    }
    Ok(Some(&note.text))
}

pub(crate) fn spice_command_settings(
    document: &Document,
) -> Result<operating_point::Settings, String> {
    single_run_settings(document, spice_command_text(document)?)
}

fn single_run_settings(
    document: &Document,
    command_text: Option<&str>,
) -> Result<operating_point::Settings, String> {
    let source = document
        .native_source()
        .ok_or("The native circuit settings are unavailable.")?;
    // Execute must see pending edits and newly placed notes. Validate the
    // current representation before exempting exactly one attachment.
    let mut container = if command_text.is_some() && document.is_modified() {
        Tsc.to_record(document)
    } else {
        decode_container(source)
    }
    .map_err(|error| error.to_string())?;
    if let Some(text) = command_text {
        // Only Execute supplies its own directives. Exempt the one decoded
        // attachment from preflight on this temporary copy. Any additional
        // or unrecognized command record still goes through validate_text.
        let index = container
            .records
            .iter()
            .position(|record| {
                texts::project(record).is_some_and(|note| {
                    note.native.mode == operating_point::SPICE_COMMAND_NOTE
                        && note.text_format.is_plain()
                        && note.text == text
                })
            })
            .ok_or("The native SPICE command note no longer matches the original circuit.")?;
        container.records.remove(index);
    }
    let settings = current_run_settings(document, &container.records, false)?;
    if header::parameter_rows(&container.records).is_none() {
        return Err("The native global parameter assignments are invalid.".into());
    }
    Ok(settings)
}

/// Whether the active native circuit has an editable assignment list.
#[must_use]
pub fn can_edit_global_parameters(document: &Document) -> bool {
    document.native_source().is_some_and(|source| {
        let container = if read_u16(source, 11) == Some(EMBEDDED_CIRCUIT_TAG) {
            decode_embedded_container(source)
        } else {
            decode_container(source)
        };
        container.is_ok_and(|container| header::parameter_rows(&container.records).is_some())
    })
}

/// Checks complete native encoding without writing a file or a checkpoint.
///
/// # Errors
/// Returns the same representation errors as [`write`].
pub fn validate_write(sheet: &Sheet) -> Result<(), Error> {
    checked::encode(&sheet.project_document()).map(|_| ())
}

/// Places a stock part with verified native identity and terminal geometry.
/// The caller must validate the complete candidate before accepting it.
///
/// # Errors
/// Refuses unknown native record schemas, invalid values and unavailable symbols.
pub fn place_stock(
    sheet: &mut Sheet,
    symbols: &mut crate::symbol_library::SymbolLibrary,
    kind: &str,
    at: Point,
    value: &str,
) -> Result<Id, Error> {
    let tag = crate::stock_components::code_for_name(kind)
        .and_then(|code| code.checked_add(0x201))
        .ok_or(Error::NativeWriteUnsupported)?;
    let kind =
        crate::stock_components::kind_for_native_tag(tag).ok_or(Error::NativeWriteUnsupported)?;
    if tag != GROUND_RECORD_TAG {
        stock::footprint(tag).ok_or(Error::NativeWriteUnsupported)?;
    }
    let drawing = symbols
        .native_drawing(tag)
        .filter(|drawing| !drawing.pins.is_empty())
        .ok_or_else(|| Error::NativeSymbolUnavailable(kind.to_owned()))?;
    let value = stock::initial_value(tag, value);
    if tag == speaker::TAG {
        speaker::validate(value, sheet.document()).map_err(Error::NativeValueExpression)?;
    }
    let package = if tag == crate::stock_components::VOLTMETER_TAG {
        let body = stock::body(tag, "", 0, false, value, |_| Ok(0.0), None)?;
        Some(properties::package(stock::VERSION, &body).ok_or(Error::NativeWriteUnsupported)?)
    } else {
        None
    };
    let properties = if package.is_some() {
        None
    } else if tag == GROUND_RECORD_TAG {
        if !value.is_empty() {
            return Err(Error::NativeGroundEditUnsupported);
        }
        None
    } else {
        Some(new_stock_properties(tag, value)?)
    };
    let id = if tag == GROUND_RECORD_TAG {
        sheet.place_with_pins(
            kind,
            at,
            Rotation::None,
            false,
            String::new(),
            drawing.pins.clone(),
        )
    } else {
        let designator = match tag {
            crate::stock_components::NODESET_1_TAG => Some("NS"),
            speaker::TAG => Some("SP"),
            crate::stock_components::CHARGED_CAPACITOR_TAG => Some("C"),
            crate::stock_components::ENERGY_STORING_INDUCTOR_TAG => Some("L"),
            _ => None,
        };
        sheet.place_pinned_with_designator(kind, at, drawing.pins.clone(), value, designator)
    };
    sheet.load_native_identity(id, tag, drawing.pins, true);
    if parameters::tag_supported(tag) {
        sheet.load_bom_parameters(id, <[String; 4]>::default());
        sheet.load_module(id, module_name::Module::stock(tag));
    }
    if let Some(package) = package {
        sheet.load_native_package(id, package);
    } else {
        sheet.load_stock_footprint(id, tag);
    }
    if let Some((model, fields)) = properties {
        sheet.load_native_properties(id, Ok(model), fields);
    }
    Ok(id)
}

fn decode_with_symbols(
    source: &[u8],
    symbols: Option<&mut crate::symbol_library::SymbolLibrary>,
) -> Result<Document, Error> {
    project_container(&decode_container(source)?, source, symbols)
}

fn project_container(
    container: &NativeContainer,
    source: &[u8],
    symbols: Option<&mut crate::symbol_library::SymbolLibrary>,
) -> Result<Document, Error> {
    let mut document = decode_records_at_depth(&container.records, 0, symbols)?;
    document.retain_native_source(source);
    Ok(document)
}

fn decode_container(source: &[u8]) -> Result<NativeContainer, Error> {
    Ok(tiara_format_tsc::decode(source)?)
}

fn decode_records_at_depth(
    records: &[NativeRecord],
    depth: usize,
    mut symbols: Option<&mut crate::symbol_library::SymbolLibrary>,
) -> Result<Document, Error> {
    if depth > MAX_MACRO_DEPTH {
        return Err(Error::Corrupt("the macro hierarchy is too deep".to_owned()));
    }
    let mut sheet = Sheet::default();
    let mut opaque_text_records = 0;
    for record in records {
        if record.tag == END_RECORD_TAG {
            break;
        }
        if record.tag == WIRE_RECORD_TAG {
            let points = wire_points(&record.data)?;
            // Even an unnamed tap may bend. Preserve its group so only the
            // first and last points can select a bus, never its corners.
            let name = wire_ids::read(record).or_else(|| {
                (points.windows(2).filter(|p| p[0] != p[1]).nth(1).is_some())
                    .then(|| (String::new(), false))
            });
            sheet.load_path(&points, name, wire_ids::kind(record));
        } else if let Some(kind) = markers::kind(record.tag) {
            let marker = markers::decode(record, kind)?;
            sheet.load_analysis_marker(
                kind,
                marker.at,
                marker.text,
                marker.marker,
                marker.on_grid,
                marker.has_caption,
            );
        } else if record.tag == texts::TAG {
            if let Some(note) = texts::project(record) {
                sheet.load_native_text(note.at, note.text, note.text_format, note.native);
            } else {
                opaque_text_records += 1;
            }
        } else if record.tag == pictures::TAG {
            let (anchor, image) = pictures::decode(record)?;
            sheet.load_picture(anchor, image);
        } else if let Some(data) = title_blocks::project(record) {
            sheet.load_title_block(data);
        } else if (FIRST_COMPONENT_TAG..FIRST_ANALYSIS_TAG).contains(&record.tag) {
            load_component_record(&mut sheet, record, depth, symbols.as_deref_mut())?;
        }
    }

    sheet.clear_selection();
    sheet.mark_saved();
    let mut document = sheet.document().clone();
    document.opaque_native_text_records = opaque_text_records;
    document.saved_curves = curves::read(records);
    if let Some(rows) = header::parameter_rows(records) {
        document.load_global_parameter_rows(rows);
    }
    document.native_analysis_records = records
        .iter()
        .filter(|record| is_managed_analysis_record(record.tag))
        .cloned()
        .collect();
    Ok(document)
}

const fn is_managed_analysis_record(tag: u16) -> bool {
    matches!(
        tag,
        ac_transfer::TAG
            | ac_views::TAG
            | transient::TRANSIENT_SETUP_TAG
            | operating_point::ANALYSIS_PARAMETERS_TAG
            | operating_point::DESIGN_PARAMETERS_TAG
            | serial::TAG
    )
}

fn saved_analysis_record<'a>(
    document: &'a Document,
    tag: u16,
    name: &str,
) -> Result<Option<&'a NativeRecord>, String> {
    if document.native_source().is_none() {
        return Err("The native circuit settings are unavailable.".into());
    }
    let mut records = document
        .native_analysis_records
        .iter()
        .filter(|record| record.tag == tag);
    let record = records.next();
    if records.next().is_some() {
        return Err(format!(
            "The circuit contains multiple native {name} setup records."
        ));
    }
    Ok(record)
}

fn wire_points(data: &[u8]) -> Result<Vec<Point>, Error> {
    let (points, _) = wire_point_data(data)?;
    points
        .as_chunks::<4>()
        .0
        .iter()
        .map(|point| native_point(point, 0))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| Error::Corrupt("a TSC wire contains an invalid point".to_owned()))
}

fn wire_point_data(data: &[u8]) -> Result<(&[u8], &[u8]), Error> {
    let count = read_u16(data, 8)
        .ok_or_else(|| Error::Corrupt("a TSC wire has no point count".to_owned()))?
        as usize;
    let points_end = 10_usize
        .checked_add(count.saturating_mul(4))
        .filter(|end| *end <= data.len())
        .ok_or_else(|| Error::Corrupt("a TSC wire has an incomplete point list".to_owned()))?;
    Ok((&data[10..points_end], &data[points_end..]))
}

fn embedded_body(
    record: &NativeRecord,
    depth: usize,
    symbols: Option<&mut crate::symbol_library::SymbolLibrary>,
) -> Result<Option<Document>, Error> {
    let Some(range) = embedded_range(&record.data)? else {
        return Ok(None);
    };
    let source = &record.data[range];
    let container = decode_embedded_container(source)?;
    let mut inner = decode_records_at_depth(&container.records, depth + 1, symbols)?;
    inner.retain_native_source(source);
    Ok(Some(inner))
}

const fn has_native_properties(tag: u16) -> bool {
    passives::is_passive(tag)
        || tag == potentiometer::TAG
        || sources::is_source(tag)
        || tag == speaker::TAG
        || tag == multiplier::TAG
        || tag == adder::TAG
        || initial_condition::is_single_node_voltage(tag)
}

fn load_component_record(
    sheet: &mut Sheet,
    record: &NativeRecord,
    depth: usize,
    mut symbols: Option<&mut crate::symbol_library::SymbolLibrary>,
) -> Result<(), Error> {
    let Some(component) = decode_component(record.tag, record.version, &record.data) else {
        if record.version >= 0x44
            && (crate::stock_components::kind_for_native_tag(record.tag).is_some()
                || record.tag == MACRO_RECORD_TAG)
        {
            return Err(Error::UnsupportedComponentHeader(
                record.tag,
                record.version,
            ));
        }
        return Ok(());
    };
    let body = component
        .body_offset
        .and_then(|offset| record.data.get(offset..));
    let properties = if has_native_properties(record.tag) {
        let body = body.ok_or(Error::UnsupportedComponentHeader(
            record.tag,
            record.version,
        ))?;
        Some(if stock::is_legacy(record.tag, record.version, body) {
            match new_stock_properties(record.tag, &component.value) {
                Ok((model, fields)) => (Ok(model), fields),
                Err(_) => (
                    Err("its earlier TIARA stock properties are invalid"),
                    passives::Fields::default(),
                ),
            }
        } else {
            read_native_properties(record.tag, record.version, body)
        })
    } else {
        None
    };
    let id = sheet.load_part(
        component.kind,
        component.at,
        component.rotation,
        component.mirrored,
        component.label,
        component.value,
    );
    let pins = symbols
        .as_deref_mut()
        .and_then(|library| library.native_drawing(record.tag))
        .or_else(|| {
            matches!(
                record.tag,
                MACRO_PIN_TAG | digital::BUS_OUTPUT | digital::SN74190
            )
            .then(|| crate::symbol_library::native_fallback(record.tag).cloned())
            .flatten()
        })
        .map_or_else(Vec::new, |drawing| drawing.pins);
    let verified = native_point_on_grid(&record.data, 0)
        && (record.tag != MACRO_PIN_TAG
            || body.is_some_and(|b| has_component_body_pose(MACRO_PIN_TAG, record.version, b)));
    sheet.load_native_identity(id, record.tag, pins, verified);
    if let Some(module) =
        body.and_then(|bytes| properties::module(record.tag, record.version, bytes))
    {
        sheet.load_module(id, module);
    }
    if let Some(values) =
        body.and_then(|bytes| parameters::parameters(record.tag, record.version, bytes))
    {
        sheet.load_bom_parameters(id, values);
    }
    if record.tag == MACRO_RECORD_TAG {
        let nested = embedded_body(record, depth, symbols)?;
        if let Some(bytes) = body
            && let Some(instance) = native_macro::read(record.version, bytes, nested.as_ref())
        {
            sheet.load_native_macro(id, instance);
        }
        if let Some(inner) = nested {
            sheet.load_macro_body(id, inner);
        }
        return Ok(());
    }
    if let Some(package) = body.and_then(|bytes| properties::package(record.version, bytes)) {
        sheet.load_native_package(id, package);
    } else if record.version == stock::VERSION
        && body.is_some_and(|bytes| stock::is_owned(record.tag, record.version, bytes))
    {
        sheet.load_stock_footprint(id, record.tag);
    }
    if digital::known_class(record.tag) {
        sheet.load_native_digital(id, digital::decode(record));
    }
    if let Some((model, fields)) = properties {
        sheet.load_native_properties(id, model, fields);
    }
    Ok(())
}

fn read_native_properties(
    tag: u16,
    version: u16,
    body: &[u8],
) -> (Result<NativeLinearModel, &'static str>, passives::Fields) {
    const INACTIVE: &str = "its saved component activation is disabled";
    let inactive = properties::inactive(version, body);
    if passives::is_passive(tag) {
        let (model, fields) = passives::read(tag, version, body);
        let model = if inactive {
            Err(INACTIVE)
        } else {
            model.map(NativeLinearModel::Passive)
        };
        return (model, fields);
    }

    let model = if inactive {
        Err(INACTIVE)
    } else if tag == potentiometer::TAG {
        potentiometer::read(version, body).map(NativeLinearModel::Potentiometer)
    } else if sources::is_generator(tag) {
        sources::read_model(tag, version, body).map(NativeLinearModel::Generator)
    } else if sources::is_source(tag) {
        sources::read_model(tag, version, body).map(NativeLinearModel::DcSource)
    } else if tag == speaker::TAG {
        speaker::read_model(version, body).map(NativeLinearModel::Speaker)
    } else if tag == multiplier::TAG {
        multiplier::read(version, body).map(NativeLinearModel::Multiplier)
    } else if tag == adder::TAG {
        adder::read(version, body).map(NativeLinearModel::Adder)
    } else if initial_condition::is_single_node_voltage(tag) {
        initial_condition::read_model(tag, version, body).map(NativeLinearModel::InitialVoltage)
    } else {
        Err("its native electrical model is unsupported")
    };
    (model, passives::Fields::default())
}

fn new_stock_properties(
    tag: u16,
    value: &str,
) -> Result<(NativeLinearModel, passives::Fields), Error> {
    let body = stock::body(tag, "", 0, false, value, |_| Ok(0.0), None)?;
    let (model, fields) = read_native_properties(tag, stock::VERSION, &body);
    Ok((model.map_err(|_| Error::NativeWriteUnsupported)?, fields))
}

fn decode_embedded_container(source: &[u8]) -> Result<NativeContainer, Error> {
    Ok(tiara_format_tsc::decode_embedded(source)?)
}

fn decode_component(tag: u16, version: u16, data: &[u8]) -> Option<NativeComponent> {
    let at = native_point(data, 0)?;
    if tag == GROUND_RECORD_TAG {
        // Ground bypasses the normal caption block. Bytes at the normal
        // transform/count offsets belong to opaque common metadata instead.
        // Project the canonical symbol until its actual transform is recovered.
        data.get(..10)?;
        return Some(NativeComponent {
            body_offset: None,
            kind: "GND".to_owned(),
            at,
            rotation: Rotation::None,
            mirrored: false,
            label: String::new(),
            value: String::new(),
        });
    }
    let orientation = data.get(8).copied()?;
    let (label, after_label) = component_label(version, data)?;
    let (rotation, mirrored) = if let Some((direction, mirrored)) =
        component_body_pose(tag, version, &data[after_label..])
    {
        (Rotation::ALL[usize::from(direction)], mirrored)
    } else {
        (
            Rotation::ALL[usize::from(orientation & 3)],
            orientation & 4 != 0,
        )
    };
    let kind = component_kind(tag, &label);
    let value = component_value(tag, version, data, after_label);
    Some(NativeComponent {
        body_offset: Some(after_label),
        kind,
        at,
        rotation,
        mirrored,
        label,
        value,
    })
}

// FUN_01cf7770 reads the body direction and mirror after the caption.
// FUN_01cf1450 applies its counterclockwise frame to the installed drawing.
fn component_body_pose(tag: u16, version: u16, body: &[u8]) -> Option<(u8, bool)> {
    if !has_component_body_pose(tag, version, body) {
        return None;
    }
    Some((reverse_quarter_turn(body[0])?, body[1] != 0))
}

fn has_component_body_pose(tag: u16, version: u16, body: &[u8]) -> bool {
    if tag == MACRO_RECORD_TAG {
        return native_macro::wrapper(version, body).is_some();
    }
    if tag == MACRO_PIN_TAG {
        return matches!(body, [0..=3, 0..=1, ..]);
    }
    // The 7408 caption has the same direction in TC-01030600 and
    // TC-01030700. The gate bodies point in opposite directions.
    if digital::has_gate_header(tag, version)
        || digital::has_single_terminal_header(tag, version)
        || digital::has_two_pin_source_header(tag, version)
        || (tag == digital::SN74190 && matches!(version, 0x42 | 0x44))
    {
        return properties::scalar_offset(version, body).is_some();
    }
    // The byte before the caption orients text, not the device. These
    // classes use the direction and mirror in the common property header.
    if matches!(
        tag,
        crate::stock_components::VOLTMETER_TAG
            | multiplier::TAG
            | adder::TAG
            | crate::stock_components::VOLTAGE_TAP_TAG
            | crate::stock_components::CURRENT_ARROW_TAG
            | crate::stock_components::OP_AMP_TAG
            | crate::symbol_library::LATCH_TAG
            | crate::symbol_library::JK_FLIP_FLOP_TAG
            | crate::symbol_library::D_FLIP_FLOP_TAG
    ) {
        return (0x34..=0x47).contains(&version)
            && properties::scalar_offset(version, body).is_some();
    }
    !stock::is_legacy(tag, version, body) && nominal_offset(tag, version, body).is_some()
}

fn reverse_quarter_turn(index: u8) -> Option<u8> {
    [0, 3, 2, 1].get(usize::from(index)).copied()
}

fn component_label(version: u16, data: &[u8]) -> Option<(String, usize)> {
    if version >= 0x44 {
        let length = usize::try_from(read_u32(data, 9)?).ok()?;
        let start = 13_usize;
        let end = start.checked_add(length.checked_mul(2)?)?;
        let encoded = data.get(start..end)?;
        let units = encoded
            .as_chunks::<2>()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes([unit[0], unit[1]]))
            .collect::<Vec<_>>();
        Some((String::from_utf16_lossy(&units), end))
    } else {
        let length = usize::from(*data.get(9)?);
        let start = 10_usize;
        let end = start.checked_add(length)?;
        let encoded = data.get(start..end)?;
        Some((latin1(encoded).trim_end_matches('\0').to_owned(), end))
    }
}

pub(crate) use stock::passive_owner;

pub(crate) fn supports_module_name(tag: u16) -> bool {
    parameters::tag_supported(tag)
}

/// Ground has no package header. For digital and other label-derived kinds
/// the class itself is authoritative, even after a caption change.
pub(crate) fn supports_package(tag: u16, kind: &str) -> bool {
    (FIRST_COMPONENT_TAG..FIRST_ANALYSIS_TAG).contains(&tag)
        && tag != GROUND_RECORD_TAG
        // Earlier TSM files derived probe and op-amp kinds from editable captions.
        // Their retained native class identifies the package owner.
        && (matches!(tag, crate::stock_components::JUMPER_TAG
            | crate::stock_components::VOLTAGE_TAP_TAG
            | crate::stock_components::CURRENT_ARROW_TAG
            | crate::stock_components::OP_AMP_TAG)
            || crate::stock_components::kind_for_native_tag(tag).is_none_or(|name| name == kind))
}

fn component_kind(tag: u16, label: &str) -> String {
    if tag == adder::TAG {
        return "Adder".into();
    }
    if tag == multiplier::TAG {
        return "Multiplier".into();
    }
    if tag == potentiometer::TAG {
        return "POT".into();
    }
    if tag == crate::symbol_library::LATCH_TAG {
        return "DLatch".into();
    }
    if tag == digital::SN74190 {
        return "SN74190".into();
    }
    if tag == crate::symbol_library::JK_FLIP_FLOP_TAG {
        return "JKFlipFlop".into();
    }
    if tag == crate::symbol_library::D_FLIP_FLOP_TAG {
        return "DFlipFlop".into();
    }
    if matches!(tag, digital::LOGIC_INDICATOR | digital::LOGIC_INDICATOR_2) {
        return "LogicIndicator".into();
    }
    if tag == digital::DIGITAL_SUPPLY {
        return "DigitalSupply".into();
    }
    if tag == digital::HIGH_LOW_SWITCH {
        return "HighLowSwitch".into();
    }
    if tag == digital::FPGA_PIN {
        return "FpgaPin".into();
    }
    if tag == digital::BUS_OUTPUT {
        return "BusOutput".into();
    }
    if tag == digital::DIGITAL_LOW {
        return "DigitalLow".into();
    }
    if tag == digital::DIGITAL_HIGH {
        return "DigitalHigh".into();
    }
    if tag == digital::SINGLE_CLOCK {
        return "Clock".into();
    }
    if matches!(tag, digital::PULSE | digital::SINGLE_PULSE) {
        return "PSG".into();
    }
    let known = crate::stock_components::kind_for_native_tag(tag);
    if let Some(known) = known {
        if tag == crate::stock_components::JUMPER_TAG && !label.is_empty() {
            return label.to_owned();
        }
        return known.to_owned();
    }

    let prefix = label
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect::<String>();
    if prefix.is_empty() {
        format!("TSC-{tag:04X}")
    } else {
        prefix
    }
}

fn component_value(tag: u16, version: u16, data: &[u8], after_label: usize) -> String {
    if impedance::is_meter(tag) {
        return impedance::frequency(tag, version, &data[after_label..])
            .map_or_else(String::new, |(_, scalar)| scalar.display_text());
    }
    if tag == speaker::TAG {
        let body = &data[after_label..];
        return speaker::nominal_offset(version, body)
            .and_then(|at| properties::NominalValue::read(version, &body[at..]))
            .map_or_else(String::new, |value| value.display_text());
    }
    if !supports_component_value(tag) {
        return String::new();
    }

    let remaining = data.get(after_label..).unwrap_or_default();
    if stock::is_legacy(tag, version, remaining) {
        return printable_strings(remaining)
            .find(|candidate| is_component_value(candidate))
            .unwrap_or_default();
    }
    if let Some(at) = nominal_offset(tag, version, remaining) {
        return properties::NominalValue::read(version, &remaining[at..]).map_or_else(
            String::new,
            |value| {
                if value.has_explicit_empty_expression()
                    && stock::uses_stock_nominal(tag, version, remaining)
                {
                    String::new()
                } else {
                    value.display_text()
                }
            },
        );
    }
    printable_strings(remaining)
        .find(|candidate| is_component_value(candidate))
        .unwrap_or_default()
}

fn nominal_offset(tag: u16, version: u16, body: &[u8]) -> Option<usize> {
    if tag == speaker::TAG {
        return speaker::nominal_offset(version, body);
    }
    passives::nominal_offset(tag, version, body)
        .or_else(|| potentiometer::nominal_offset(tag, version, body))
        .or_else(|| sources::nominal_offset(tag, version, body))
        .or_else(|| initial_condition::nominal_offset(tag, version, body))
}

fn printable_strings(data: &[u8]) -> impl Iterator<Item = String> + '_ {
    data.split(|byte| *byte == 0).filter_map(|bytes| {
        if bytes.is_empty()
            || bytes.len() > 24
            || !bytes.iter().all(|byte| (0x20..=0x7e).contains(byte))
        {
            return None;
        }
        Some(String::from_utf8_lossy(bytes).into_owned())
    })
}

fn is_component_value(candidate: &str) -> bool {
    candidate
        .chars()
        .any(|character| character.is_ascii_digit())
        && candidate.len() <= stock::NOMINAL_TEXT_LIMIT
        && candidate.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '.' | '+' | '-' | '%' | '/' | '*')
        })
}

fn native_point(data: &[u8], at: usize) -> Option<Point> {
    let x = i32::from(read_i16(data, at)?) / NATIVE_UNITS_PER_GRID_SQUARE;
    let y = i32::from(read_i16(data, at + 2)?) / NATIVE_UNITS_PER_GRID_SQUARE;
    Some(Point::new(x, y))
}

fn native_point_on_grid(data: &[u8], at: usize) -> bool {
    [at, at + 2].into_iter().all(|coordinate| {
        read_i16(data, coordinate)
            .is_some_and(|value| i32::from(value) % NATIVE_UNITS_PER_GRID_SQUARE == 0)
    })
}

fn read_obss_string(data: &[u8], at: &mut usize) -> Result<String, Error> {
    Ok(tiara_format_tsc::read_obss_string(data, at)?)
}

fn latin1(data: &[u8]) -> String {
    data.iter().map(|byte| char::from(*byte)).collect()
}

fn read_i16(data: &[u8], at: usize) -> Option<i16> {
    let bytes: [u8; 2] = data.get(at..at + 2)?.try_into().ok()?;
    Some(i16::from_le_bytes(bytes))
}

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    let bytes: [u8; 2] = data.get(at..at + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes))
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(at..at + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

fn encode(document: &Document) -> Result<Vec<u8>, Error> {
    encode_with_ids(document, TscCompression::Preserve).map(|(source, _)| source)
}

fn encode_with_ids(
    document: &Document,
    compression: TscCompression,
) -> Result<(Vec<u8>, Vec<u32>), Error> {
    validate_export(document)?;
    if compression == TscCompression::Preserve
        && !document.is_modified()
        && let Some(source) = document.native_source()
    {
        return Ok((source.to_vec(), document.native_ids().to_vec()));
    }
    let (mut container, ids) = map_with_ids(document)?;
    if let Some(descriptor) = &mut container.descriptor {
        match compression {
            TscCompression::Preserve => {}
            TscCompression::Raw => descriptor.flags &= !1,
            TscCompression::Zlib => descriptor.flags |= 1,
        }
    }
    Ok((encode_container(&container)?, ids))
}

fn validate_export(document: &Document) -> Result<(), Error> {
    if document.generator_matching() {
        return Err(Error::NativeGeneratorMatchingUnsupported);
    }
    if document.has_virtual_labels()
        || document.draft_sequence.is_some()
        || document.draft_design.is_some()
    {
        return Err(Error::NativeWriteUnsupported);
    }
    if !document.spice_commands().is_empty()
        || document.notes().iter().any(|note| {
            note.is_spice_command_text()
                && (document.native_source().is_none()
                    || note
                        .native_text
                        .as_ref()
                        .is_none_or(|native| native.mode != texts::SPICE_COMMAND))
        })
    {
        return Err(Error::NativeSpiceCommandsUnsupported);
    }
    if !document.global_parameters().objects.is_empty()
        || (document.native_source().is_none() && !document.global_parameters().rows.is_empty())
        || document.notes().iter().any(|note| {
            note.is_parameter_text()
                && (document.native_source().is_none()
                    || (document.global_parameters().rows.is_empty()
                        && document.native_paste_record(note.id).is_some())
                    || note
                        .native_text
                        .as_ref()
                        .is_none_or(|native| native.mode != texts::GLOBAL_PARAMETERS))
        })
    {
        return Err(Error::NativeGlobalParametersUnsupported);
    }
    Ok(())
}

fn map_with_ids(document: &Document) -> Result<(NativeContainer, Vec<u32>), Error> {
    let mut container = if let Some(source) = document.native_source() {
        if read_u16(source, 11) == Some(EMBEDDED_CIRCUIT_TAG) {
            decode_embedded_container(source)?
        } else {
            decode_container(source)?
        }
    } else {
        empty_container()
    };
    if !document.is_modified() && document.native_source().is_some() {
        return Ok((container, document.native_ids().to_vec()));
    }
    if !document.shapes().is_empty() {
        return Err(Error::NativeWriteUnsupported);
    }
    if document.native_source().is_some() {
        // An embedded circuit may already display parameters without local
        // definitions. Preserve it, but never orphan a note by clearing its header.
        let rows = &document.global_parameters().rows;
        if rows.is_empty()
            && document.notes().iter().any(Note::is_parameter_text)
            && header::parameter_rows(&container.records).is_some_and(|old| !old.is_empty())
        {
            return Err(Error::NativeGlobalParametersUnsupported);
        }
        header::update(&mut container.records, rows)?;
    }
    curves::update(&mut container.records, &document.saved_curves)?;
    let mut new_records = Vec::new();
    let (mut encoded, original_ids, end_record, mut encoded_ids) =
        encode_original_records(&container.records, document, &mut new_records)?;
    append_new_records(
        &mut encoded,
        document,
        &original_ids,
        &mut encoded_ids,
        &mut new_records,
    )?;
    wire_junctions::split_added(&container.records, &mut encoded, &mut new_records)?;
    wire_ids::assign_internal_ids(&mut encoded, &new_records);
    parameter_steps::remap(&container.records, &mut encoded, document, &encoded_ids)?;
    if let Some(record) = end_record {
        encoded.push(record);
    } else if document.native_source().is_none() {
        encoded.push(NativeRecord {
            tag: END_RECORD_TAG,
            version: 0,
            data: Vec::new(),
        });
    }
    container.records = encoded;
    Ok((container, encoded_ids))
}

pub(crate) fn source_records(
    document: &Document,
    ids: &BTreeSet<u32>,
) -> Result<Vec<(u32, NativeRecord)>, Error> {
    let Some(source) = document.native_source() else {
        return Ok(Vec::new());
    };
    let container = if read_u16(source, 11) == Some(EMBEDDED_CIRCUIT_TAG) {
        decode_embedded_container(source)?
    } else {
        decode_container(source)?
    };
    selection_templates(container.records, document, Some(ids))
}

fn selection_templates(
    source: Vec<NativeRecord>,
    document: &Document,
    ids: Option<&BTreeSet<u32>>,
) -> Result<Vec<(u32, NativeRecord)>, Error> {
    let mut records = Vec::new();
    let mut index = 1;
    for record in source {
        if record.tag == WIRE_RECORD_TAG {
            let points = wire_points(&record.data)?;
            let mut verified = false;
            for (segment, edge) in points.windows(2).enumerate() {
                if edge[0] == edge[1] {
                    continue;
                }
                let id = document.native_id(index);
                index += 1;
                if ids.is_none_or(|ids| ids.contains(&id)) {
                    if !verified {
                        precision::require_visible_edges(&record, &points)?;
                        verified = true;
                    }
                    records.push((id, isolate_wire_segment(&record, segment)?));
                }
            }
        } else if is_projected_native_object(&record) {
            let id = document.native_id(index);
            index += 1;
            if record.tag != pictures::TAG
                && record.tag != title_blocks::TAG
                && ids.is_none_or(|ids| ids.contains(&id))
            {
                records.push((id, record));
            }
        }
    }
    Ok(records)
}

fn is_projected_native_object(record: &NativeRecord) -> bool {
    record.tag == pictures::TAG
        || title_blocks::project(record).is_some()
        || markers::kind(record.tag).is_some()
        || (record.tag == texts::TAG && texts::project(record).is_some())
        || ((FIRST_COMPONENT_TAG..FIRST_ANALYSIS_TAG).contains(&record.tag)
            && decode_component(record.tag, record.version, &record.data).is_some())
}

fn isolate_wire_segment(record: &NativeRecord, segment: usize) -> Result<NativeRecord, Error> {
    let (points, tail) = wire_point_data(&record.data)?;
    let at = segment * 4;
    let segment = points
        .get(at..at + 8)
        .ok_or(Error::NativeWriteUnsupported)?;
    wire_record_with_points(record, segment, tail)
}

fn wire_record_with_points(
    record: &NativeRecord,
    points: &[u8],
    tail: &[u8],
) -> Result<NativeRecord, Error> {
    let count = u16::try_from(points.len() / 4).map_err(|_| Error::NativeWriteUnsupported)?;
    let mut data = Vec::with_capacity(10 + points.len() + tail.len());
    data.extend(&points[..4]);
    data.extend(&points[points.len() - 4..]);
    data.extend(count.to_le_bytes());
    data.extend(points);
    data.extend(tail);
    Ok(NativeRecord {
        tag: record.tag,
        version: record.version,
        data,
    })
}

pub(crate) fn wire_template_on_grid(record: &NativeRecord) -> Result<bool, Error> {
    let (points, _) = wire_point_data(&record.data)?;
    Ok((0..points.len())
        .step_by(4)
        .all(|at| native_point_on_grid(points, at)))
}

/// Grid-rounded vertices cannot prove that a tap actually reaches a bus.
pub(crate) fn off_grid_wires(document: &Document) -> Result<BTreeSet<u32>, Error> {
    let ids = document
        .wires()
        .iter()
        .map(|wire| wire.id.number())
        .collect();
    let mut rounded = BTreeSet::new();
    for (id, record) in source_records(document, &ids)? {
        if !wire_template_on_grid(&record)? {
            rounded.insert(id);
        }
    }
    for wire in document.wires() {
        if let Some(record) = document.native_paste_record(wire.id)
            && !wire_template_on_grid(record)?
        {
            rounded.insert(wire.id.number());
        }
    }
    Ok(rounded)
}

pub(crate) fn same_wire_metadata(left: &NativeRecord, right: &NativeRecord) -> Result<bool, Error> {
    fn metadata(record: &NativeRecord) -> Result<(&[u8], &[u8]), Error> {
        let (_, tail) = wire_point_data(&record.data)?;
        let Some(identity) = wire_ids::internal_field(record) else {
            return Ok((tail, &[]));
        };
        let offset = record.data.len() - tail.len();
        Ok((
            &tail[..identity.start - offset],
            &record.data[identity.end..],
        ))
    }

    Ok(left.version == right.version && metadata(left)? == metadata(right)?)
}

pub(crate) fn place_clipboard_component(
    template: &NativeRecord,
    part: &mut Part,
) -> Result<NativeRecord, Error> {
    let mut record = template.clone();
    part.at = shift_native_point(&mut record.data, 0, part.at)?;
    Ok(record)
}

pub(crate) fn place_clipboard_wire(
    template: &NativeRecord,
    wire: &mut Wire,
) -> Result<NativeRecord, Error> {
    let mut record = template.clone();
    if read_u16(&record.data, 8) != Some(2) {
        return Err(Error::NativeWriteUnsupported);
    }
    wire.from = shift_native_point(&mut record.data, 10, wire.from)?;
    wire.to = shift_native_point(&mut record.data, 14, wire.to)?;
    record.data.copy_within(10..18, 0);
    validate_wire_state(template, wire)?;
    Ok(record)
}

pub(crate) fn place_clipboard_note(
    template: &NativeRecord,
    note: &mut Note,
) -> Result<NativeRecord, Error> {
    if template.tag == texts::TAG {
        return texts::duplicate(template, note);
    }
    let kind = markers::kind(template.tag).ok_or(Error::NativeWriteUnsupported)?;
    let record = markers::update(template, kind, note)?;
    let placed = markers::decode(&record, kind)?;
    note.at = placed.at;
    note.marker = Some(placed.marker);
    Ok(record)
}

// Shift the stored eighth-grid coordinates, retaining the fractional part
// even when crossing zero changes the editor's truncated grid projection.
fn shift_native_point(data: &mut [u8], at: usize, target: Point) -> Result<Point, Error> {
    let prior = native_point(data, at).ok_or(Error::NativeWriteUnsupported)?;
    for (offset, start, end) in [(at, prior.x, target.x), (at + 2, prior.y, target.y)] {
        let raw = read_i16(data, offset).ok_or(Error::NativeWriteUnsupported)?;
        let delta = (i64::from(end) - i64::from(start)) * i64::from(NATIVE_UNITS_PER_GRID_SQUARE);
        let coordinate =
            i16::try_from(i64::from(raw) + delta).map_err(|_| Error::NativeWriteUnsupported)?;
        data[offset..offset + 2].copy_from_slice(&coordinate.to_le_bytes());
    }
    native_point(data, at).ok_or(Error::NativeWriteUnsupported)
}

fn encode_original_records(
    records: &[NativeRecord],
    document: &Document,
    new_records: &mut Vec<usize>,
) -> Result<EncodedOriginalRecords, Error> {
    let mut encoded = Vec::new();
    let mut original_ids = BTreeSet::new();
    let mut next_id = 1_u32;
    let mut end_record = None;
    let mut encoded_ids = Vec::new();
    let mut analysis_records = document.native_analysis_records.iter();

    for record in records {
        if record.tag == END_RECORD_TAG {
            end_record = Some(record.clone());
            continue;
        }

        if is_managed_analysis_record(record.tag) {
            encoded.extend(analysis_records.next().cloned());
        } else if record.tag == WIRE_RECORD_TAG {
            encode_original_wire_record(
                &mut encoded,
                record,
                document,
                &mut original_ids,
                &mut next_id,
                &mut encoded_ids,
                new_records,
            )?;
        } else if let Some(kind) = markers::kind(record.tag) {
            let id = document.native_id(next_id);
            next_id += 1;
            original_ids.insert(id);
            if let Some(note) = document.notes().iter().find(|note| note.id.number() == id) {
                encoded.push(markers::update(record, kind, note)?);
                encoded_ids.push(id);
            }
        } else if record.tag == texts::TAG && texts::project(record).is_some() {
            let id = document.native_id(next_id);
            next_id += 1;
            original_ids.insert(id);
            if let Some(note) = document.notes().iter().find(|note| note.id.number() == id) {
                encoded.push(texts::rewrite(record, note)?);
                encoded_ids.push(id);
            }
        } else if record.tag == pictures::TAG {
            let id = document.native_id(next_id);
            next_id += 1;
            original_ids.insert(id);
            if let Some(picture) = document
                .pictures()
                .iter()
                .find(|picture| picture.id.number() == id)
            {
                encoded.push(pictures::encode(picture));
                encoded_ids.push(id);
            }
        } else if title_blocks::project(record).is_some() {
            let id = document.native_id(next_id);
            next_id += 1;
            original_ids.insert(id);
            if let Some(block) = document
                .title_blocks()
                .iter()
                .find(|block| block.id.number() == id)
            {
                encoded.push(title_blocks::encode(&block.data)?);
                encoded_ids.push(id);
            }
        } else if (FIRST_COMPONENT_TAG..FIRST_ANALYSIS_TAG).contains(&record.tag) {
            encode_original_component_record(
                &mut encoded,
                record,
                document,
                &mut original_ids,
                &mut next_id,
                &mut encoded_ids,
            )?;
        } else {
            encoded.push(record.clone());
        }
    }
    encoded.extend(analysis_records.cloned());
    Ok((encoded, original_ids, end_record, encoded_ids))
}

fn append_new_records(
    encoded: &mut Vec<NativeRecord>,
    document: &Document,
    original_ids: &BTreeSet<u32>,
    encoded_ids: &mut Vec<u32>,
    new_records: &mut Vec<usize>,
) -> Result<(), Error> {
    let first_new_component = encoded.len();
    for part in document
        .parts()
        .iter()
        .filter(|part| !original_ids.contains(&part.id.number()))
    {
        let record = if let Some(template) = document.native_paste_record(part.id) {
            let original = decode_component(template.tag, template.version, &template.data)
                .ok_or(Error::NativeWriteUnsupported)?;
            encode_preserved_component(template, &original, part, document)?
        } else {
            if document.macro_body(part.id).is_some() {
                return Err(Error::NativeWriteUnsupported);
            }
            encode_new_component(part, document)?
        };
        if document
            .native_component_class(part.id)
            .is_some_and(|class| class != record.tag)
        {
            return Err(Error::NativeWriteUnsupported);
        }
        if record.tag == GROUND_RECORD_TAG && record.version == stock::VERSION {
            new_records.push(encoded.len());
        }
        encoded.push(record);
        encoded_ids.push(part.id.number());
    }
    wire_ids::reserve_stock_ids(encoded, first_new_component);
    let first_new_wire = encoded.len();
    let mut previous_group = None;
    for wire in document
        .wires()
        .iter()
        .filter(|wire| !original_ids.contains(&wire.id.number()))
    {
        let record = if let Some(template) = document.native_paste_record(wire.id) {
            encode_wire_segment(template, wire)?
        } else {
            encode_new_wire(wire)?
        };
        append_wire_segment(encoded, &mut previous_group, wire, record);
        encoded_ids.push(wire.id.number());
    }
    new_records.extend(first_new_wire..encoded.len());
    for note in document
        .notes()
        .iter()
        .filter(|note| !original_ids.contains(&note.id.number()))
    {
        encoded.push(
            if let Some(template) = document.native_paste_record(note.id) {
                if template.tag == texts::TAG {
                    texts::rewrite(template, note)?
                } else {
                    let kind = markers::kind(template.tag).ok_or(Error::NativeWriteUnsupported)?;
                    markers::update(template, kind, note)?
                }
            } else {
                markers::create(note)?
            },
        );
        encoded_ids.push(note.id.number());
    }
    for block in document
        .title_blocks()
        .iter()
        .filter(|block| !original_ids.contains(&block.id.number()))
    {
        encoded.push(title_blocks::encode(&block.data)?);
        encoded_ids.push(block.id.number());
    }
    for picture in document
        .pictures()
        .iter()
        .filter(|picture| !original_ids.contains(&picture.id.number()))
    {
        encoded.push(pictures::encode(picture));
        encoded_ids.push(picture.id.number());
    }
    Ok(())
}

fn encode_original_component_record(
    encoded: &mut Vec<NativeRecord>,
    record: &NativeRecord,
    document: &Document,
    original_ids: &mut BTreeSet<u32>,
    next_id: &mut u32,
    encoded_ids: &mut Vec<u32>,
) -> Result<(), Error> {
    let Some(original) = decode_component(record.tag, record.version, &record.data) else {
        encoded.push(record.clone());
        return Ok(());
    };
    let id = document.native_id(*next_id);
    *next_id += 1;
    original_ids.insert(id);
    let Some(part) = document.parts().iter().find(|part| part.id.number() == id) else {
        return Ok(());
    };
    encoded.push(encode_preserved_component(
        record, &original, part, document,
    )?);
    encoded_ids.push(id);
    Ok(())
}

fn encode_preserved_component(
    record: &NativeRecord,
    original: &NativeComponent,
    part: &Part,
    document: &Document,
) -> Result<NativeRecord, Error> {
    validate_part_state(part)?;
    let unchanged = part.kind == original.kind
        && part.at == original.at
        && part.rotation == original.rotation
        && part.mirrored == original.mirrored
        && part.label == original.label
        && part.value == original.value;
    if part.kind != original.kind {
        return Err(Error::NativeWriteUnsupported);
    }
    let legacy = record.version == stock::LEGACY_VERSION
        && stock::footprint(record.tag).is_some()
        && component_label(record.version, &record.data).is_some_and(|(_, at)| {
            stock::is_legacy(record.tag, record.version, &record.data[at..])
        });
    if legacy {
        let changed_signal = part
            .native_generator_signal_bytes()
            .is_some_and(|signal| signal != stock::default_signal());
        let changed_startup = part
            .native_storage_startup()
            .is_some_and(|startup| !startup.enabled || startup.value != "0");
        let changed_fault = part
            .editable_fault()
            .is_some_and(|fault| fault != ComponentFault::Normal);
        return if unchanged && !changed_signal && !changed_startup && !changed_fault {
            Ok(record.clone())
        } else {
            // The upgraded body owns the pose. Preserve the native anchor,
            // reserved fields and caption orientation in the outer header.
            let mut upgraded = encode_new_component(part, document)?;
            wire_ids::restore_stock_id(record, &mut upgraded);
            upgraded.data[..9].copy_from_slice(&record.data[..9]);
            precision::move_point(&mut upgraded.data, 0, part.at)?;
            Ok(upgraded)
        };
    }
    let mut changed = if unchanged {
        record.clone()
    } else {
        encode_component_from_template(record, part, document)?
    };
    if let Some(bytes) = part.native_generator_signal_bytes() {
        let (_, after_label) =
            component_label(changed.version, &changed.data).ok_or(Error::NativeWriteUnsupported)?;
        let range = sources::editable_signal_range(
            changed.tag,
            changed.version,
            &changed.data[after_label..],
        )
        .ok_or(Error::NativeWriteUnsupported)?;
        let range = after_label + range.start..after_label + range.end;
        if changed.data[range.clone()] != *bytes {
            changed.data.splice(range, bytes.iter().copied());
        }
    }
    mcu::write(&mut changed, part)?;
    encode_storage_startup(&mut changed, part)?;
    passives::write_fault(&mut changed, part)?;
    speaker::write_channel(&mut changed, part)?;
    if let Some(high) = part.native_switch_high() {
        digital::write_switch(&mut changed, high)?;
    }
    if let Some(sequence) = part.native_pulse_sequence() {
        digital::write_sequence(&mut changed, sequence)?;
    }
    if let Some(body) = document.macro_body(part.id) {
        if changed.tag != MACRO_RECORD_TAG {
            return Err(Error::NativeWriteUnsupported);
        }
        let range = embedded_range(&changed.data)?.ok_or(Error::NativeWriteUnsupported)?;
        if let Some(instance) = &part.native_macro {
            // The caption can grow independently of the macro payload. Rebase
            // the verified edit date on its current end, before the body size.
            let (_, start) = component_label(changed.version, &changed.data)
                .ok_or(Error::NativeWriteUnsupported)?;
            changed.data[..range.start - 4]
                .get_mut(start + instance.date_offset..start + instance.date_offset + 8)
                .ok_or(Error::NativeWriteUnsupported)?
                .copy_from_slice(&instance.edited);
        }
        let source = encode(body)?;
        // Body edits retain the native embedded container shape. A standalone
        // TSC container has a different descriptor and cannot replace it.
        decode_embedded_container(&source).map_err(|_| Error::NativeWriteUnsupported)?;
        let size = u32::try_from(source.len()).map_err(|_| Error::NativeWriteUnsupported)?;
        changed.data[range.start - 4..range.start].copy_from_slice(&size.to_le_bytes());
        changed.data.splice(range, source);
    }
    properties::write_package(&mut changed, part)?;
    encode_bom_parameters(&mut changed, part)?;
    Ok(changed)
}

fn encode_bom_parameters(record: &mut NativeRecord, part: &Part) -> Result<(), Error> {
    let Some(values) = part.native_bom_parameters() else {
        return Ok(());
    };
    // Locate the table again after any label, package or component edits.
    parameters::write_parameters(record, values)
}

fn encode_storage_startup(record: &mut NativeRecord, part: &Part) -> Result<(), Error> {
    let Some(bytes) = part.native_storage_startup_bytes() else {
        return Ok(());
    };
    let (_, after_label) =
        component_label(record.version, &record.data).ok_or(Error::NativeWriteUnsupported)?;
    let range = passives::startup_range(record.tag, record.version, &record.data[after_label..])
        .ok_or(Error::NativeWriteUnsupported)?;
    let range = after_label + range.start..after_label + range.end;
    if record.data[range.clone()] != *bytes {
        record.data.splice(range, bytes.iter().copied());
    }
    Ok(())
}

fn encode_original_wire_record(
    encoded: &mut Vec<NativeRecord>,
    record: &NativeRecord,
    document: &Document,
    original_ids: &mut BTreeSet<u32>,
    next_id: &mut u32,
    encoded_ids: &mut Vec<u32>,
    new_records: &mut Vec<usize>,
) -> Result<(), Error> {
    let points = wire_points(&record.data)?;
    let original_segments = points
        .windows(2)
        .enumerate()
        .filter(|(_, segment)| segment[0] != segment[1])
        .collect::<Vec<_>>();
    if original_segments.is_empty() {
        encoded.push(record.clone());
        return Ok(());
    }

    let mut current = Vec::new();
    let mut unchanged = true;
    for (index, segment) in original_segments {
        let id = document.native_id(*next_id);
        *next_id += 1;
        original_ids.insert(id);
        let wire = document.wires().iter().find(|wire| wire.id.number() == id);
        if let Some(wire) = wire {
            validate_wire_state(record, wire)?;
            unchanged &= wire.from == segment[0]
                && wire.to == segment[1]
                && current.first().is_none_or(|(_, previous): &(_, &Wire)| {
                    previous.identifier == wire.identifier
                });
            current.push((index, wire));
            encoded_ids.push(id);
        } else {
            unchanged = false;
        }
    }
    if unchanged {
        let mut record = record.clone();
        wire_ids::apply(
            &mut record,
            current
                .first()
                .and_then(|(_, wire)| wire.identifier.as_ref()),
        )?;
        encoded.push(record);
    } else if !wire_template_on_grid(record)?
        && let Some(moved) = precision::rigid_wire(record, &points, &current)?
    {
        encoded.push(moved);
    } else {
        let first = encoded.len();
        let mut previous_group = None;
        for (index, wire) in current {
            let segment = isolate_wire_segment(record, index)?;
            append_wire_segment(
                encoded,
                &mut previous_group,
                wire,
                encode_wire_segment(&segment, wire)?,
            );
        }
        // Only the first surviving record retains the source identity when
        // one native polyline is rewritten as multiple records.
        new_records.extend(first + 1..encoded.len());
    }
    Ok(())
}

const fn validate_part_state(part: &Part) -> Result<(), Error> {
    if part.hidden || part.locked || part.catalogue.is_some() || part.registry.is_some() {
        return Err(Error::NativeWriteUnsupported);
    }
    Ok(())
}

fn validate_wire_state(template: &NativeRecord, wire: &Wire) -> Result<(), Error> {
    if wire.kind != wire_ids::kind(template) {
        return Err(Error::NativeWriteUnsupported);
    }
    Ok(())
}

fn encode_component_from_template(
    record: &NativeRecord,
    part: &Part,
    document: &Document,
) -> Result<NativeRecord, Error> {
    validate_part_state(part)?;
    let mut data = record.data.clone();
    let original =
        decode_component(record.tag, record.version, &data).ok_or(Error::NativeWriteUnsupported)?;
    if part.at != original.at {
        precision::move_point(&mut data, 0, part.at)?;
    }
    if record.tag == GROUND_RECORD_TAG {
        validate_ground_state(part)?;
        return Ok(NativeRecord {
            tag: record.tag,
            version: record.version,
            data,
        });
    }
    let after_label = if part.label == original.label {
        component_label(record.version, &data)
            .ok_or(Error::NativeWriteUnsupported)?
            .1
    } else {
        replace_component_label(record.version, &mut data, part.label.as_str())?
    };
    // Older caption-only macros use the existing outer rotation flags.
    // A recognized package envelope instead needs a verified body pose.
    if record.tag == MACRO_RECORD_TAG
        && part.native_macro.is_none()
        && properties::prefix(record.version, &data[after_label..]).is_some()
        && (part.rotation != original.rotation || part.mirrored != original.mirrored)
    {
        return Err(Error::NativeWriteUnsupported);
    }
    if has_component_body_pose(record.tag, record.version, &data[after_label..]) {
        if (part.rotation != original.rotation || part.mirrored != original.mirrored)
            && component_body_pose(record.tag, record.version, &data[after_label..]).is_none()
        {
            return Err(Error::NativeWriteUnsupported);
        }
        if part.rotation != original.rotation {
            data[after_label] =
                reverse_quarter_turn(orientation(part) & 3).ok_or(Error::NativeWriteUnsupported)?;
        }
        if part.mirrored != original.mirrored {
            data[after_label + 1] = u8::from(part.mirrored);
        }
    } else {
        let flags = data.get_mut(8).ok_or(Error::NativeWriteUnsupported)?;
        *flags = (*flags & !7) | orientation(part);
    }
    if part.value != original.value {
        if record.tag == speaker::TAG {
            speaker::read_model(record.version, &data[after_label..])
                .map_err(|_| Error::NativeWriteUnsupported)?;
            speaker::validate(&part.value, document).map_err(Error::NativeValueExpression)?;
        }
        replace_component_value(
            record.tag,
            record.version,
            &mut data,
            after_label,
            &part.value,
            |expression| {
                crate::global_parameters::Bindings::new(&document.global_parameters().rows)
                    .map_err(|error| error.to_string())?
                    .evaluate(expression)
                    .map_err(|error| format!("{}: {error}", part.label))
            },
        )?;
    }

    Ok(NativeRecord {
        tag: record.tag,
        version: record.version,
        data,
    })
}

fn replace_component_value(
    tag: u16,
    version: u16,
    data: &mut Vec<u8>,
    after_label: usize,
    value: &str,
    evaluate: impl FnOnce(&str) -> Result<f64, String>,
) -> Result<(), Error> {
    if impedance::is_meter(tag) {
        let (offset, _) = impedance::frequency(tag, version, &data[after_label..])
            .ok_or(Error::NativeWriteUnsupported)?;
        if !value.is_ascii() || properties::numeric_value(value).is_none_or(|hz| hz <= 0.0) {
            return Err(Error::NativeValueExpression(
                "Enter a positive, finite impedance test frequency in Hz".into(),
            ));
        }
        return properties::replace(version, data, after_label + offset, value, evaluate);
    }
    if !supports_component_value(tag) {
        return value
            .is_empty()
            .then_some(())
            .ok_or(Error::NativeWriteUnsupported);
    }
    if !value.is_ascii() {
        return Err(Error::NativeWriteUnsupported);
    }
    if let Some(at) = nominal_offset(tag, version, &data[after_label..]) {
        let owned = stock::uses_stock_nominal(tag, version, &data[after_label..]);
        if owned && value.len() > stock::NOMINAL_TEXT_LIMIT {
            return Err(Error::NativeWriteUnsupported);
        }
        if owned && value.is_empty() {
            return properties::clear_expression(version, data, after_label + at);
        }
        return properties::replace(version, data, after_label + at, value, evaluate).map_err(
            |error| match (
                sources::is_source(tag),
                if owned {
                    stock::value_error(error)
                } else {
                    error
                },
            ) {
                (true, Error::NativePassiveValueUnsupported) => Error::NativeDcValueUnsupported,
                (true, Error::NativePassiveDecimalRequired) => Error::NativeDcDecimalRequired,
                (_, error) => error,
            },
        );
    }
    if let Some(range) = component_value_range(tag, data, after_label) {
        data.splice(range, value.bytes());
    } else if !value.is_empty() {
        data.extend_from_slice(value.as_bytes());
        data.push(0);
    }
    Ok(())
}

fn encode_new_component(part: &Part, document: &Document) -> Result<NativeRecord, Error> {
    validate_part_state(part)?;
    if let Some(Ok(device)) = &part.native_digital {
        let mut record = digital_create::record(part, device)?;
        properties::write_package(&mut record, part)?;
        encode_bom_parameters(&mut record, part)?;
        return Ok(record);
    }
    let tag = crate::stock_components::code_for_name(&part.kind)
        .and_then(|code| code.checked_add(0x201))
        .filter(|&tag| {
            crate::stock_components::kind_for_native_tag(tag) == Some(part.kind.as_str())
        })
        .ok_or(Error::NativeWriteUnsupported)?;
    if tag == GROUND_RECORD_TAG {
        validate_ground_state(part)?;
        let mut data = vec![0; 4];
        write_native_point(&mut data, 0, part.at)?;
        data.extend(stock::ground_body());
        return Ok(NativeRecord {
            tag,
            version: stock::VERSION,
            data,
        });
    }
    let mut data = vec![0; 13];
    if tag == speaker::TAG {
        speaker::validate(&part.value, document).map_err(Error::NativeValueExpression)?;
    }
    write_native_point(&mut data, 0, part.at)?;
    replace_component_label(stock::VERSION, &mut data, &part.label)?;
    let direction =
        reverse_quarter_turn(orientation(part) & 3).ok_or(Error::NativeWriteUnsupported)?;
    data.extend(stock::body(
        tag,
        &format!("T_TIARA_{:016X}", part.id.number()),
        direction,
        part.mirrored,
        &part.value,
        |expression| {
            crate::global_parameters::Bindings::new(&document.global_parameters().rows)
                .map_err(|error| error.to_string())?
                .evaluate(expression)
                .map_err(|error| format!("{}: {error}", part.label))
        },
        part.native_generator_signal_bytes(),
    )?);
    let mut record = NativeRecord {
        tag,
        version: stock::VERSION,
        data,
    };
    encode_storage_startup(&mut record, part)?;
    passives::write_fault(&mut record, part)?;
    speaker::write_channel(&mut record, part)?;
    properties::write_package(&mut record, part)?;
    encode_bom_parameters(&mut record, part)?;
    Ok(record)
}

fn validate_ground_state(part: &Part) -> Result<(), Error> {
    if part.label.is_empty()
        && part.value.is_empty()
        && part.rotation == Rotation::None
        && !part.mirrored
    {
        Ok(())
    } else {
        Err(Error::NativeGroundEditUnsupported)
    }
}

fn encode_wire_from_template(record: &NativeRecord, wire: &Wire) -> Result<NativeRecord, Error> {
    validate_wire_state(record, wire)?;
    let count = usize::from(read_u16(&record.data, 8).ok_or(Error::NativeWriteUnsupported)?);
    let tail_at = 10_usize
        .checked_add(count.checked_mul(4).ok_or(Error::NativeWriteUnsupported)?)
        .filter(|at| *at <= record.data.len())
        .ok_or(Error::NativeWriteUnsupported)?;
    if !wire_template_on_grid(record)? {
        let points = wire_points(&record.data)?;
        return precision::rigid_wire(record, &points, &[(0, wire)])?
            .ok_or(Error::NativeWriteUnsupported);
    }
    let mut encoded = encode_wire_data(wire)?;
    encoded.extend_from_slice(&record.data[tail_at..]);
    Ok(NativeRecord {
        tag: WIRE_RECORD_TAG,
        version: record.version,
        data: encoded,
    })
}

fn encode_wire_segment(template: &NativeRecord, wire: &Wire) -> Result<NativeRecord, Error> {
    validate_wire_state(template, wire)?;
    let mut record = if wire_points(&template.data)? == [wire.from, wire.to] {
        template.clone()
    } else {
        encode_wire_from_template(template, wire)?
    };
    wire_ids::apply(&mut record, wire.identifier.as_ref())?;
    Ok(record)
}

fn append_wire_segment(
    records: &mut Vec<NativeRecord>,
    previous_group: &mut Option<Id>,
    wire: &Wire,
    record: NativeRecord,
) {
    let group = wire.identifier.as_ref().map(|id| id.group);
    if group.is_some()
        && group == *previous_group
        && let Some(previous) = records.last_mut()
        && join_wire_segments(previous, &record)
    {
        return;
    }
    *previous_group = group;
    records.push(record);
}

fn join_wire_segments(previous: &mut NativeRecord, next: &NativeRecord) -> bool {
    let Some(count) = read_u16(&previous.data, 8).filter(|&count| count < 0x7fff) else {
        return false;
    };
    let end = 10 + usize::from(count) * 4;
    if previous.version != next.version
        || previous.data.get(end..).is_none()
        || previous.data.get(end..) != next.data.get(18..)
        || previous.data.get(end - 4..end) != next.data.get(10..14)
    {
        return false;
    }
    let Some(endpoint) = next.data.get(14..18) else {
        return false;
    };
    previous.data[4..8].copy_from_slice(endpoint);
    previous.data[8..10].copy_from_slice(&(count + 1).to_le_bytes());
    previous.data.splice(end..end, endpoint.iter().copied());
    true
}

fn encode_new_wire(wire: &Wire) -> Result<NativeRecord, Error> {
    let mut record = NativeRecord {
        tag: WIRE_RECORD_TAG,
        version: CURRENT_WIRE_VERSION,
        data: encode_wire_data(wire)?,
    };
    record.data.extend(wire_ids::EMPTY_TAIL);
    wire_ids::apply(&mut record, wire.identifier.as_ref())?;
    if wire.kind == WireKind::Bus {
        wire_ids::mark_bus(&mut record)?;
    }
    Ok(record)
}

fn encode_wire_data(wire: &Wire) -> Result<Vec<u8>, Error> {
    let mut data = vec![0; 18];
    write_native_point(&mut data, 0, wire.from)?;
    write_native_point(&mut data, 4, wire.to)?;
    data[8..10].copy_from_slice(&2_u16.to_le_bytes());
    write_native_point(&mut data, 10, wire.from)?;
    write_native_point(&mut data, 14, wire.to)?;
    Ok(data)
}

fn replace_component_label(version: u16, data: &mut Vec<u8>, label: &str) -> Result<usize, Error> {
    let (_, old_end) = component_label(version, data).ok_or(Error::NativeWriteUnsupported)?;
    let (start, encoded) = if version >= 0x44 {
        let units = label.encode_utf16().collect::<Vec<_>>();
        let length = i32::try_from(units.len()).map_err(|_| Error::NativeWriteUnsupported)?;
        data[9..13].copy_from_slice(&length.to_le_bytes());
        let encoded = units
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        (13, encoded)
    } else {
        let mut encoded = label
            .chars()
            .map(|character| u8::try_from(u32::from(character)))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| Error::NativeWriteUnsupported)?;
        encoded.push(0);
        data[9] = u8::try_from(encoded.len()).map_err(|_| Error::NativeWriteUnsupported)?;
        (10, encoded)
    };
    let new_end = start + encoded.len();
    data.splice(start..old_end, encoded);
    Ok(new_end)
}

fn component_value_range(
    tag: u16,
    data: &[u8],
    after_label: usize,
) -> Option<std::ops::Range<usize>> {
    if !supports_component_value(tag) {
        return None;
    }
    let remaining = data.get(after_label..)?;
    let mut start = 0;
    while start < remaining.len() {
        let end = remaining[start..]
            .iter()
            .position(|byte| *byte == 0)
            .map_or(remaining.len(), |offset| start + offset);
        let candidate = remaining.get(start..end)?;
        if !candidate.is_empty()
            && candidate.len() <= 24
            && candidate.iter().all(|byte| (0x20..=0x7e).contains(byte))
        {
            let text = std::str::from_utf8(candidate).ok()?;
            if is_component_value(text) {
                return Some(after_label + start..after_label + end);
            }
        }
        start = end.saturating_add(1);
    }
    None
}

/// Native classes for which the component writer accepts a nominal value.
/// Impedance meters use a separate layout-specific frequency property.
#[must_use]
pub const fn supports_component_value(tag: u16) -> bool {
    passives::is_passive(tag)
        || tag == speaker::TAG
        || initial_condition::is_single_node_voltage(tag)
        || matches!(tag, 0x020a..=0x0211 | 0x0225 | 0x0244)
}

/// Whether editing this passive must preserve a binary-only nominal field.
/// Newly created stock parts and upgraded TIARA templates retain expressions.
#[must_use]
pub fn numeric_only_passive(document: &Document, part: &Part) -> bool {
    if !document
        .native_component_class(part.id)
        .is_some_and(passives::is_passive)
    {
        return false;
    }
    let numeric = |record: &NativeRecord| {
        if record.version >= properties::EXPRESSION_VERSION {
            return false;
        }
        let Some((_, end)) = component_label(record.version, &record.data) else {
            return false;
        };
        let body = &record.data[end..];
        !stock::is_legacy(record.tag, record.version, body)
            && passives::nominal_offset(record.tag, record.version, body)
                .and_then(|offset| properties::NominalValue::read(record.version, &body[offset..]))
                .is_some()
    };
    if let Some(record) = document.native_paste_record(part.id) {
        return numeric(record);
    }
    let ids = BTreeSet::from([part.id.number()]);
    source_records(document, &ids)
        .is_ok_and(|records| records.iter().any(|(_, record)| numeric(record)))
}

fn orientation(part: &Part) -> u8 {
    let rotation = match part.rotation.degrees() {
        0 => 0,
        90 => 1,
        180 => 2,
        270 => 3,
        _ => unreachable!("Rotation only contains quarter turns"),
    };
    rotation | u8::from(part.mirrored) << 2
}

fn write_native_point(data: &mut [u8], at: usize, point: Point) -> Result<(), Error> {
    let x = point
        .x
        .checked_mul(NATIVE_UNITS_PER_GRID_SQUARE)
        .and_then(|value| i16::try_from(value).ok())
        .ok_or(Error::NativeWriteUnsupported)?;
    let y = point
        .y
        .checked_mul(NATIVE_UNITS_PER_GRID_SQUARE)
        .and_then(|value| i16::try_from(value).ok())
        .ok_or(Error::NativeWriteUnsupported)?;
    data.get_mut(at..at + 2)
        .ok_or(Error::NativeWriteUnsupported)?
        .copy_from_slice(&x.to_le_bytes());
    data.get_mut(at + 2..at + 4)
        .ok_or(Error::NativeWriteUnsupported)?
        .copy_from_slice(&y.to_le_bytes());
    Ok(())
}

fn empty_container() -> NativeContainer {
    NativeContainer::new(Some(Descriptor::default()), vec![header::empty_circuit()])
}

fn encode_obss_string(value: &str) -> Vec<u8> {
    let mut encoded = value.as_bytes().to_vec();
    encoded.push(0);
    let mut stored = vec![u8::try_from(encoded.len()).unwrap_or(0)];
    stored.extend(encoded);
    stored
}

fn encode_container(container: &NativeContainer) -> Result<Vec<u8>, Error> {
    Ok(tiara_format_tsc::encode(container)?)
}

/// Writes a native TSC file.
///
/// Unchanged loaded documents retain their source bytes exactly. Changed
/// documents rewrite supported part, wire, text, analysis marker, picture and
/// analysis setup records while retaining other records. Encoding finishes
/// before opening the target, so an unsupported change cannot damage a file.
///
/// # Errors
///
/// Returns [`Error::NativeWriteUnsupported`] when the document contains a
/// change that has no verified native representation, or [`Error::Io`] if the
/// destination cannot be created or written.
pub fn write(path: &Path, sheet: &mut Sheet) -> Result<(), Error> {
    write_with_compression(path, sheet, TscCompression::Preserve)
}

/// Save using the requested storage even if the circuit itself is unchanged.
/// Validate the final bytes before atomically replacing the destination.
///
/// # Errors
/// Returns the same validation and I/O errors as [`write`].
pub fn write_with_compression(
    path: &Path,
    sheet: &mut Sheet,
    compression: TscCompression,
) -> Result<(), Error> {
    let (source, ids) = checked::encode_as(&sheet.project_document(), compression)?;
    crate::atomic_file::write(path, &source)?;
    sheet.retain_native_source(&source, &ids);
    sheet.mark_saved();
    Ok(())
}

/// The path with the circuit extension on it, where it has none of its own.
#[must_use]
pub fn with_extension(path: &Path) -> PathBuf {
    if path.extension().is_some() {
        return path.to_path_buf();
    }
    path.with_extension(EXTENSION)
}

#[cfg(test)]
#[path = "schematic_file_tests.rs"]
mod schematic_file_tests;
#[cfg(test)]
#[path = "schematic_file_xml_translation_tests.rs"]
mod xml_translation_tests;
