//! Map the TIARA JSON envelope and select the lowest lossless reader version.
use crate::{Error, Macro, codec::Record};
use tiara_circuit::schematic_document::Document;
use tiara_format_ports::{ExportMapper, ImportMapper};

const MAGIC: &str = "TIARA macro";
const VERSION: u32 = 59;

mod digital;

mod packages;

#[cfg(test)]
#[path = "native_fields_tests.rs"]
mod native_fields_tests;

#[cfg(test)]
#[path = "group_tests.rs"]
mod group_tests;

#[cfg(test)]
#[path = "design_tool_tests.rs"]
mod design_tool_tests;

pub struct Mapper;

impl ImportMapper<Record, Macro> for Mapper {
    type Error = Error;

    fn to_model(&self, record: &Record) -> Result<Macro, Error> {
        if record.format != MAGIC || record.version == 0 {
            return Err(Error::NotAMacro);
        }
        if record.version > VERSION {
            return Err(Error::FromALaterVersion(record.version));
        }
        let raw = record.circuit.as_ref().ok_or(Error::NotAMacro)?;
        let circuit: Document = serde_json::from_str(raw.get()).map_err(|_| Error::NotAMacro)?;
        let circuit = packages::restore(circuit, &record.package_selections)?;
        let digital_version = digital::version(&record.digital_models);
        if record.version < 26
            && (record.version >= 15 || digital_version >= 15)
            && digital_version != record.version
        {
            return Err(Error::NotAMacro);
        }
        let mut circuit = digital::restore(circuit, &record.digital_models, record.version)?;
        let legacy_labels = record.version < 43;
        if legacy_labels {
            circuit
                .upgrade_legacy_virtual_labels()
                .map_err(|_| Error::NotAMacro)?;
        }
        circuit
            .validate_macro_interfaces()
            .map_err(|_| Error::NotAMacro)?;
        circuit.validate_exam().map_err(|_| Error::NotAMacro)?;
        let required = minimum_version(&circuit, legacy_labels).max(digital_version);
        if !tiara_circuit::library_symbol::valid(&circuit)
            || !circuit.valid_groups()
            || !circuit.valid_virtual_labels()
            || !circuit.valid_text_appearances()
            || (required >= 10 && record.version < required)
            || (record.version >= 26 && required != record.version)
        {
            return Err(Error::NotAMacro);
        }
        Ok(Macro {
            name: record.name.clone(),
            label: record.label.clone(),
            parameters: record.parameters.clone(),
            circuit,
        })
    }
}

fn validate_native_fields(document: &Document) -> Result<(), Error> {
    use tiara_circuit::schematic_file::ComponentFault;
    for part in document.parts() {
        let fault = part
            .component_fault()
            .is_some_and(|mode| mode != ComponentFault::Normal);
        let fields = part
            .native_bom_parameters()
            .is_some_and(|values| values.iter().any(|v| !v.is_empty()));
        // Structured package selections have their own TSM representation.
        let unbound_module = part.native_package_selection().is_none()
            && part
                .native_module_name()
                .is_some_and(|name| !name.is_empty());
        if fault || fields || unbound_module {
            return Err(Error::Io(format!(
                "{}: save as a native .tsc circuit to preserve faults, Module Name and Bill of Materials parameters.",
                part.label
            )));
        }
        if let Some(body) = document.macro_body(part.id) {
            validate_native_fields(body)?;
        }
    }
    Ok(())
}

impl ExportMapper<Macro, Record> for Mapper {
    type Error = Error;

    fn to_record(&self, model: &Macro) -> Result<Record, Error> {
        model
            .circuit
            .validate_macro_interfaces()
            .map_err(|why| Error::Io(why.into()))?;
        model.circuit.validate_exam().map_err(Error::Io)?;
        if !model.circuit.valid_groups() {
            return Err(Error::Io("Invalid schematic groups".into()));
        }
        if !model.circuit.valid_virtual_labels() {
            return Err(Error::Io("Invalid virtual terminal or label".into()));
        }
        if !model.circuit.valid_text_appearances() {
            return Err(Error::Io("Invalid schematic text properties".into()));
        }
        if !tiara_circuit::library_symbol::valid(&model.circuit) {
            return Err(Error::Io(
                "Saved library symbol does not match its terminals".into(),
            ));
        }
        validate_native_fields(&model.circuit)?;
        let digital_models = digital::capture(&model.circuit)?;
        Ok(Record {
            format: MAGIC.into(),
            version: document_version(&model.circuit).max(digital::version(&digital_models)),
            package_selections: packages::capture(&model.circuit)?,
            digital_models,
            name: model.name.clone(),
            label: model.label.clone(),
            parameters: model.parameters.clone(),
            circuit: Some(
                serde_json::value::to_raw_value(&model.circuit)
                    .map_err(|err| Error::Io(err.to_string()))?,
            ),
        })
    }
}

fn library_version(drawing: Option<&tiara_circuit::library_symbol::Drawing>) -> u32 {
    match drawing {
        Some(body) if body.has_shared_pads() => 42,
        Some(body) if body.has_common_pad() => 40,
        Some(body) if body.repeated_pads().is_some_and(|pads| !pads.is_empty()) => 44,
        Some(body) if body.package.is_some() => 38,
        Some(body) if !body.bonds.is_empty() => 31,
        Some(body) if body.power.is_some() || !body.supplies.is_empty() => 30,
        Some(body) if body.pins.iter().any(|pin| !pin.functions.is_empty()) => 29,
        Some(body) if body.has_stacks() => 28,
        Some(_) => 27,
        None => 26,
    }
}

pub(super) fn document_version(document: &Document) -> u32 {
    minimum_version(document, false)
}

fn has_labeled_power_markers(document: &Document) -> bool {
    document.parts().iter().any(|part| {
        (part.kind != "GND" || !part.value.is_empty())
            && tiara_circuit::draft_symbols::power_marker(part)
    })
}

fn sheet_version(document: &Document, legacy_labels: bool) -> u32 {
    use tiara_circuit::macro_interface::Source;
    if document.exam().has_switch_settings() {
        return 59;
    }
    if document.has_draft_design() {
        return 58;
    }
    if !document.groups().is_empty() {
        return 57;
    }
    if has_labeled_power_markers(document) {
        return 54;
    }
    if document.native_macro_archive().is_some() {
        return 53;
    }
    if document
        .notes()
        .iter()
        .any(tiara_circuit::schematic_document::Note::is_python_script)
    {
        return 52;
    }
    match document.macro_interface().map(|i| &i.source) {
        Some(Source::Verilog { .. }) => return 51,
        Some(Source::Vhdl { .. }) => return 50,
        _ => {}
    }
    if !document.exam().is_empty() {
        49
    } else if document.block_modified_ms().is_some() {
        48
    } else if document
        .macro_interface()
        .is_some_and(|interface| interface.library.is_some())
    {
        47
    } else if document.macro_label() != "U" || !document.macro_parameters().is_empty() {
        46
    } else if document.is_kicad_project() {
        45
    } else if !legacy_labels && document.has_virtual_labels() {
        43
    } else if document
        .notes()
        .iter()
        .any(|note| note.appearance.is_some())
    {
        41
    } else if document.generator_matching() {
        39
    } else if document.has_virtual_labels() {
        33
    } else if document.macro_interface().is_some_and(|interface| {
        matches!(
            interface.source,
            tiara_circuit::macro_interface::Source::Spice { link: Some(_), .. }
        )
    }) {
        32
    } else if document.has_digital_models() {
        15
    } else if document
        .macro_interface()
        .is_some_and(|interface| interface.layout.is_some())
    {
        12
    } else if document.macro_interface().is_some_and(|interface| {
        matches!(
            interface.source,
            tiara_circuit::macro_interface::Source::Block { .. }
        )
    }) || document.parts().iter().any(|part| part.kind == "BlockPin")
    {
        11
    } else if document.macro_interface().is_some() {
        10
    } else if !document.title_blocks().is_empty() {
        9
    } else if document
        .notes()
        .iter()
        .any(|note| !note.text_format.is_plain())
    {
        8
    } else if document.has_spice_command_data() {
        7
    } else if document
        .notes()
        .iter()
        .any(tiara_circuit::schematic_document::Note::is_parameter_text)
    {
        6
    } else if !document.global_parameters().is_empty() {
        5
    } else {
        1
    }
}

fn minimum_version(document: &Document, legacy_labels: bool) -> u32 {
    let minimum = sheet_version(document, legacy_labels);
    document
        .parts()
        .iter()
        .map(|part| {
            let own =
                if let Some(tiara_circuit::device_catalogue::Symbol::Library { drawing, .. }) =
                    part.catalogue.as_ref().map(|id| &id.symbol)
                {
                    library_version(drawing.as_deref())
                } else if part.native_package_selection().is_some() {
                    14
                } else if part.native_tolerance_percent().is_some() {
                    13
                } else if document.native_component_class(part.id).is_some() {
                    4
                } else if part.registry.is_some()
                    || part.catalogue.as_ref().is_some_and(|identity| {
                        matches!(
                            identity.symbol,
                            tiara_circuit::device_catalogue::Symbol::Automatic(_)
                                | tiara_circuit::device_catalogue::Symbol::Macro(_)
                                | tiara_circuit::device_catalogue::Symbol::Component(_)
                        )
                    })
                {
                    3
                } else if part.catalogue.is_some() {
                    2
                } else {
                    1
                };
            own.max(
                document
                    .macro_body(part.id)
                    .map_or(1, |body| minimum_version(body, legacy_labels)),
            )
        })
        .max()
        .unwrap_or(minimum)
        .max(minimum)
}
