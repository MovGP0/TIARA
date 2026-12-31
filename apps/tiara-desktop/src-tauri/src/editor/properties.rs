//! The main-reference label/value dialog, with a Rust-owned edit session.

use std::path::Path;
#[cfg(any(feature = "desktop", test))]
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_file::digital::{PulseLevel, PulseSequence};
use tiara_circuit::schematic_file::{ComponentFault, GeneratorSignal, StorageStartup};
use tiara_circuit::spice_netlist::SpeakerChannel;
use tiara_circuit::{schematic_document::Document, schematic_file, spice_netlist};
use tiara_formats::numeric_format::{format_display_value, parse_engineering_number};
use tiara_simulation::digital_solver::timing::picoseconds;
use tiara_simulation::generator_preview::{self, GeneratorPreview};

use super::{Editor, Part, Snapshot, selected_unlocked_component};

#[cfg(any(feature = "desktop", test))]
mod pulse_files;
#[cfg(feature = "desktop")]
pub use pulse_files::PsgSourceFile;

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

pub(super) fn validate_component_field(field: &str, text: &str) -> Result<(), String> {
    if text.len() > 256 || text.contains(['\r', '\n', '\0']) {
        return Err(format!("Use one component {field} of at most 256 bytes."));
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct ComponentProperties {
    pub session: String,
    pub part: Part,
    pub value_editor: ValueEditor,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generator_signal: Option<GeneratorSignal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_source_unit: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage_startup: Option<StorageStartup>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage_startup_can_disable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault: Option<ComponentFault>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bom_parameters: Option<[String; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bom_headings: Option<tiara_core::bill_of_materials::ParameterHeadings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub module_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub module_name_editable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digital_pulse: Option<PulseDraft>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub switch_high: Option<bool>,
    /// Omitted for non-speakers and unrecognized records. "none" is an
    /// editable speaker whose resistance is active but has no audio output.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker_io: Option<SpeakerIo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digital_pulse_error: Option<&'static str>,
    /// Only present for native impedance meters. False means an unknown layout.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impedance_frequency_editable: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpeakerIo {
    None,
    Mono,
    Left,
    Right,
}

impl From<Option<SpeakerChannel>> for SpeakerIo {
    fn from(channel: Option<SpeakerChannel>) -> Self {
        match channel {
            None => Self::None,
            Some(SpeakerChannel::Mono) => Self::Mono,
            Some(SpeakerChannel::Left) => Self::Left,
            Some(SpeakerChannel::Right) => Self::Right,
        }
    }
}

impl SpeakerIo {
    const fn channel(self) -> Option<SpeakerChannel> {
        match self {
            Self::None => None,
            Self::Mono => Some(SpeakerChannel::Mono),
            Self::Left => Some(SpeakerChannel::Left),
            Self::Right => Some(SpeakerChannel::Right),
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ValueEditor {
    Plain,
    ReadOnly,
    NumericPassive,
    DiodeModel,
    Potentiometer { resistance: String, wiper: String },
}

// A rename or change of waveform can remove a variable that existed in
// the preview. Check the candidate sheet before accepting the edit.
fn validate_program(
    document: &Document,
    id: tiara_circuit::schematic_document::Id,
    signal: Option<&GeneratorSignal>,
) -> Result<(), String> {
    if let Some(signal) = signal
        && signal.kind == schematic_file::GeneratorSignalKind::Program
    {
        let part = document
            .parts()
            .iter()
            .find(|p| p.id == id)
            .ok_or("The generator is unavailable.")?;
        generator_preview::preview(document, id, &part.value, signal)?;
    }
    Ok(())
}

fn draft_track(document: &Document, part: &Part) -> bool {
    document.native_component_class(part.id).is_none() && spice_netlist::is_potentiometer(part)
}

fn value_editor(document: &Document, part: &Part, native: bool) -> ValueEditor {
    if native {
        if let Some(tag) = document.native_component_class(part.id) {
            if part.native_speaker_channel().is_some() {
                return ValueEditor::Plain;
            }
            if schematic_file::numeric_only_passive(document, part) {
                return ValueEditor::NumericPassive;
            }
            if !(schematic_file::supports_component_value(tag)
                || schematic_file::is_impedance_meter_tag(tag) && !part.value.is_empty())
            {
                return ValueEditor::ReadOnly;
            }
        }
    } else if draft_track(document, part) {
        let (resistance, wiper) =
            spice_netlist::draft_potentiometer_fields(&part.value).unwrap_or((&part.value, None));
        return ValueEditor::Potentiometer {
            resistance: resistance.into(),
            wiper: wiper.unwrap_or_default().into(),
        };
    } else if part.kind == "D" && part.catalogue.is_none() && part.registry.is_none() {
        return ValueEditor::DiodeModel;
    }
    ValueEditor::Plain
}

// The v16 Measurement Units table distinguishes M from m. Numeric-only
// records reopen as the shortest decimal for the exact saved binary64.
fn legacy_passive(text: &str) -> Result<String, String> {
    let text = text.trim();
    let numeric = if text.ends_with(['p', 'n', 'u', 'm', 'k', 'M', 'G', 'T']) {
        parse_engineering_number(text).ok()
    } else {
        text.parse::<f64>().ok()
    };
    let number = numeric.filter(|n| n.is_finite()).ok_or(
        "Enter a finite number with an optional p, n, u, m, k, M, G or T suffix directly after the number.",
    )?;
    Ok(number.to_string())
}

pub(super) fn edited_value(
    document: &Document,
    part: &Part,
    native: bool,
    value: String,
) -> Result<String, String> {
    if value == part.value {
        return Ok(value);
    }
    if !native && tiara_circuit::draft_symbols::power_marker(part) {
        if value.is_empty()
            || value.trim() != value
            || value.chars().any(char::is_control)
            || value.contains("${")
        {
            return Err(
                "Enter a net name without surrounding spaces, control characters or substitutions."
                    .into(),
            );
        }
        if part.kind == "GND" && value == "GND" {
            return Ok(String::new());
        }
    }
    match value_editor(document, part, native) {
        ValueEditor::NumericPassive => return legacy_passive(&value),
        ValueEditor::ReadOnly if part.kind == "GND" => {
            return Err(schematic_file::Error::NativeGroundEditUnsupported.to_string());
        }
        ValueEditor::ReadOnly => {
            return Err(format!("{} has no editable native value.", part.label));
        }
        ValueEditor::Potentiometer { .. } => {
            spice_netlist::validate_draft_potentiometer(document, &value)?;
        }
        ValueEditor::DiodeModel if value.contains(char::is_whitespace) => {
            return Err("Enter a single diode model name without spaces.".into());
        }
        ValueEditor::Plain | ValueEditor::DiodeModel => (),
    }
    Ok(value)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PulseRow {
    pub time: String,
    pub level: PulseLevel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PulseDraft {
    pub rows: Vec<PulseRow>,
    pub repeat_from: u32,
}

fn display_pulse(rows: &[(f64, PulseLevel)]) -> Vec<PulseRow> {
    rows.iter()
        .map(|&(seconds, level)| {
            let display = format_display_value(seconds, 9);
            // Editing another row must not quantize this one through the display.
            let time = if parse_engineering_number(&display)
                .is_ok_and(|value| value.to_bits() == seconds.to_bits())
            {
                display
            } else {
                seconds.to_string()
            };
            PulseRow { time, level }
        })
        .collect()
}

#[allow(
    clippy::float_cmp,
    reason = "Different physical times cannot share a digital tick"
)]
fn parse_pulse(rows: &[PulseRow]) -> Result<Vec<(f64, PulseLevel)>, String> {
    if rows.is_empty() {
        return Err("The pulse sequence needs an initial level at zero.".into());
    }
    let mut previous = None;
    let mut values = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let number = index + 1;
        validate_component_field("time", &row.time)
            .map_err(|why| format!("Row {number}: {why}"))?;
        let time = parse_engineering_number(&row.time)
            .map_err(|_| format!("Row {number}: enter a time in seconds, such as 200u."))?;
        let tick = picoseconds(time).map_err(|why| format!("Row {number}: {why}"))?;
        if index == 0 && time != 0.0 {
            return Err("Row 1: the initial level must start at zero.".into());
        }
        if let Some((last_time, last_tick)) = previous {
            if time < last_time {
                return Err(format!("Row {number}: time cannot go backwards."));
            }
            if time != last_time && tick == last_tick {
                return Err(format!(
                    "Row {number}: distinct times must resolve to different picoseconds."
                ));
            }
        }
        values.push((time, row.level));
        previous = Some((time, tick));
    }
    Ok(values)
}

#[derive(Debug, Serialize)]
#[cfg(any(feature = "desktop", test))]
pub struct PwlSourceFile {
    pub name: String,
    pub text: String,
}

#[cfg(any(feature = "desktop", test))]
#[derive(Debug, Serialize)]
pub struct WavSourceFile {
    pub path: String,
    pub absolute: bool,
}

/// Mutually exclusive controls share the same label, material fields and undo step.
#[derive(Clone, Copy)]
pub enum PropertyEdit<'a> {
    Analog {
        signal: Option<&'a GeneratorSignal>,
        startup: Option<&'a StorageStartup>,
        fault: Option<ComponentFault>,
    },
    Speaker(SpeakerIo),
    Switch(bool),
    Pulse(&'a PulseDraft),
}

#[derive(Debug)]
pub(super) struct Session {
    token: String,
    part: Part,
    #[cfg(any(feature = "desktop", test))]
    waveform_file: Option<PathBuf>,
}

impl Editor {
    /// Opens the reference Properties dialog for one selected component.
    ///
    /// # Errors
    /// Refuses missing, locked and multiple selections without changing history.
    pub fn component_properties(&mut self, id: u32) -> Result<ComponentProperties, String> {
        let part = selected_unlocked_component(self.sheet.document(), id)?.clone();
        let token = format!(
            "properties:{}",
            NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
        );
        self.properties = Some(Session {
            token: token.clone(),
            part: part.clone(),
            #[cfg(any(feature = "desktop", test))]
            waveform_file: None,
        });
        let storage_startup = self
            .native_file
            .then(|| part.native_storage_startup())
            .flatten();
        let bom_parameters = part
            .native_bom_parameters()
            .filter(|_| self.native_file)
            .cloned();
        let module_name = part
            .native_module_name()
            .filter(|_| self.native_file)
            .map(str::to_owned);
        Ok(ComponentProperties {
            session: token,
            value_editor: value_editor(self.sheet.document(), &part, self.native_file),
            fault: part.editable_fault().filter(|_| self.native_file),
            bom_headings: bom_parameters.as_ref().map(|_| self.bom_headings.clone()),
            bom_parameters,
            module_name_editable: module_name.as_ref().map(|_| {
                part.module_name_editable() && !self.sheet.document().has_package_units(&part)
            }),
            module_name,
            switch_high: part.native_switch_high().filter(|_| self.native_file),
            speaker_io: part
                .native_speaker_channel()
                .filter(|_| self.native_file)
                .map(SpeakerIo::from),
            digital_pulse: part
                .native_pulse_sequence()
                .filter(|_| self.native_file)
                .map(|sequence| PulseDraft {
                    rows: display_pulse(&sequence.rows),
                    repeat_from: sequence.repeat_from,
                }),
            digital_pulse_error: part.native_pulse_error().filter(|_| self.native_file),
            impedance_frequency_editable: self
                .sheet
                .document()
                .native_component_class(part.id)
                .filter(|&tag| {
                    self.native_file && tiara_circuit::schematic_file::is_impedance_meter_tag(tag)
                })
                .map(|_| !part.value.is_empty()),
            draft_source_unit: self.draft_source_unit(&part),
            generator_signal: self
                .native_file
                .then(|| part.native_generator_signal())
                .flatten(),
            storage_startup_can_disable: storage_startup
                .as_ref()
                .map(|_| part.native_storage_startup_can_disable()),
            storage_startup,
            part,
        })
    }

    /// Applies label and value together, using the native writer's checks.
    ///
    /// # Errors
    /// Keeps the document and session unchanged on stale state or invalid input.
    pub fn apply_component_properties(
        &mut self,
        session: &str,
        label: String,
        value: String,
    ) -> Result<Snapshot, String> {
        self.apply_component_properties_with_signal(session, label, value, None)
    }

    /// Applies a component edit including the optional native generator signal.
    ///
    /// # Errors
    /// Keeps the session open and the document intact when any field is invalid.
    pub fn apply_component_properties_with_signal(
        &mut self,
        session: &str,
        label: String,
        value: String,
        generator_signal: Option<&GeneratorSignal>,
    ) -> Result<Snapshot, String> {
        self.apply_component_properties_with_parameters(
            session,
            label,
            value,
            generator_signal,
            None,
        )
    }

    /// Applies changes to Properties, including an optional native startup field.
    ///
    /// # Errors
    /// Keeps the session open and the document intact when any field is invalid.
    pub fn apply_component_properties_with_parameters(
        &mut self,
        session: &str,
        label: String,
        value: String,
        generator_signal: Option<&GeneratorSignal>,
        storage_startup: Option<&StorageStartup>,
    ) -> Result<Snapshot, String> {
        self.apply_component_properties_with_fault(
            session,
            label,
            value,
            generator_signal,
            storage_startup,
            None,
        )
    }

    /// Commits the optional passive fault alongside the other fields in one undo step.
    ///
    /// # Errors
    /// Rejects stale sessions, incompatible controls and invalid native values.
    pub fn apply_component_properties_with_fault(
        &mut self,
        session: &str,
        label: String,
        value: String,
        generator_signal: Option<&GeneratorSignal>,
        storage_startup: Option<&StorageStartup>,
        fault: Option<ComponentFault>,
    ) -> Result<Snapshot, String> {
        self.apply_properties(
            session,
            label,
            value,
            PropertyEdit::Analog {
                signal: generator_signal,
                startup: storage_startup,
                fault,
            },
            None,
            None,
        )
    }

    pub(crate) fn apply_properties(
        &mut self,
        session: &str,
        label: String,
        value: String,
        edit: PropertyEdit<'_>,
        bom_parameters: Option<[String; 4]>,
        module_name: Option<&str>,
    ) -> Result<Snapshot, String> {
        let current = self.current_properties_part(session)?;
        validate_component_field("label", &label)?;
        let materials = bom_parameters.is_some() || module_name.is_some();
        if !matches!(edit, PropertyEdit::Analog { .. }) || materials {
            selected_unlocked_component(self.sheet.document(), current.id.number())?;
            if !self.native_file {
                return Err("Edit native component fields in a .TSC circuit.".into());
            }
        }
        let mut candidate = self.sheet.clone();
        let id = current.id;
        match edit {
            PropertyEdit::Speaker(io) => {
                if current.native_speaker_channel().is_none() {
                    return Err("Select an editable native speaker.".into());
                }
                validate_component_field("value", &value)?;
                if !candidate.set_speaker_properties(id, label, value, io.channel())? {
                    return Err("The speaker properties cannot be changed.".into());
                }
            }
            PropertyEdit::Switch(high) => {
                if current.native_switch_high().is_none() || value != current.value {
                    return Err("Select an editable native high/low switch.".into());
                }
                candidate.set_switch_state(id, label, high)?;
            }
            PropertyEdit::Pulse(draft) => {
                if current.native_pulse().is_none() || value != current.value {
                    return Err("Select an editable native digital pulse generator.".into());
                }
                candidate.set_pulse_sequence(
                    id,
                    label,
                    PulseSequence {
                        rows: parse_pulse(&draft.rows)?,
                        repeat_from: draft.repeat_from,
                    },
                )?;
            }
            PropertyEdit::Analog {
                signal: generator_signal,
                startup: storage_startup,
                fault,
            } => {
                validate_component_field("value", &value)?;
                if generator_signal.is_some() && !self.native_file {
                    return Err("Edit native generator signals in a .TSC circuit.".into());
                }
                if storage_startup.is_some() && !self.native_file {
                    return Err("Edit native startup values in a .TSC circuit.".into());
                }
                let value = edited_value(self.sheet.document(), current, self.native_file, value)?;
                let applied = if let Some(mode) = fault {
                    if !self.native_file
                        || generator_signal.is_some()
                        || current.editable_fault().is_none()
                    {
                        return Err(
                            "Select an editable resistor, capacitor or inductor in a .TSC circuit."
                                .into(),
                        );
                    }
                    candidate.set_passive_properties(
                        current.id,
                        label,
                        value,
                        storage_startup,
                        mode,
                    )?
                } else {
                    // FUN_011244a0 replaces the active waveform payload. Build it on
                    // the candidate so a failed draft leaves the old source intact.
                    candidate.set_properties_with_parameters_in(
                        current.id,
                        label,
                        value,
                        generator_signal,
                        storage_startup,
                        self.path.as_deref().and_then(Path::parent),
                    )?
                };
                if !applied {
                    return Err("The component properties cannot be changed.".into());
                }
                validate_program(candidate.document(), id, generator_signal)?;
            }
        }
        if materials
            && !candidate.apply_material_properties(&self.sheet, id, bom_parameters, module_name)?
        {
            return Err("The component's material fields cannot be changed.".into());
        }
        let accepted = self.accept_sheet(candidate, false)?;
        self.properties = None;
        Ok(accepted)
    }

    /// Apply a speaker's resistance, output routing and caption together.
    ///
    /// # Errors
    /// Rejects stale sessions, invalid loads and incompatible native records.
    pub fn apply_speaker_properties(
        &mut self,
        session: &str,
        label: String,
        value: String,
        io: SpeakerIo,
    ) -> Result<Snapshot, String> {
        self.apply_properties(session, label, value, PropertyEdit::Speaker(io), None, None)
    }

    /// Save a native switch level with its caption in a single undo step.
    ///
    /// # Errors
    /// Rejects stale sessions, incompatible edits and non-switch devices.
    pub fn apply_switch_properties(
        &mut self,
        session: &str,
        label: String,
        value: &str,
        high: bool,
    ) -> Result<Snapshot, String> {
        self.apply_properties(
            session,
            label,
            value.to_owned(),
            PropertyEdit::Switch(high),
            None,
            None,
        )
    }

    /// Accept an edited digital stimulus and caption as one undoable change.
    ///
    /// # Errors
    /// Keeps the session open on a stale selection, invalid time or unsupported record.
    pub fn apply_pulse_properties(
        &mut self,
        session: &str,
        label: String,
        value: &str,
        draft: &PulseDraft,
    ) -> Result<Snapshot, String> {
        self.apply_properties(
            session,
            label,
            value.to_owned(),
            PropertyEdit::Pulse(draft),
            None,
            None,
        )
    }

    fn draft_source_unit(&self, part: &Part) -> Option<&'static str> {
        if self.native_file || part.registry.is_some() || part.catalogue.is_some() {
            return None;
        }
        match part.kind.as_str() {
            "V" | "VS" | "VG" => Some("V"),
            "I" | "IS" | "IG" => Some("A"),
            _ => None,
        }
    }

    /// Preview a draft voltage or current card without accepting the edit.
    ///
    /// # Errors
    /// Rejects stale sessions, incompatible components or invalid parameters.
    pub fn preview_draft_source(
        &self,
        session: &str,
        value: &str,
        duration: &str,
    ) -> Result<GeneratorPreview, String> {
        let part = self.current_properties_part(session)?;
        let unit = self
            .draft_source_unit(part)
            .ok_or("Select a draft voltage or current source.")?;
        validate_component_field("value", value)?;
        validate_component_field("duration", duration)?;
        generator_preview::draft_source(unit, value, duration)
    }

    /// Samples a draft signal without applying any Properties changes.
    ///
    /// # Errors
    /// Rejects stale sessions, invalid fields or signals unavailable in this circuit.
    pub fn preview_component_signal(
        &self,
        session: &str,
        bias: &str,
        signal: &GeneratorSignal,
    ) -> Result<GeneratorPreview, String> {
        let part = self.current_properties_part(session)?;
        if !self.native_file {
            return Err("Edit native generator signals in a .TSC circuit.".into());
        }
        let directory = self.path.as_deref().and_then(Path::parent);
        generator_preview::preview_in(self.sheet.document(), part.id, bias, signal, directory)
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn wav_source_directory(&self, session: &str) -> Result<Option<&Path>, String> {
        let part = self.current_properties_part(session)?;
        if !self.native_file || part.native_generator_signal().is_none() {
            return Err("Select an editable native generator to open a WAV file.".into());
        }
        // A missing circuit drive or directory must never fall back to the
        // process working directory when choosing or converting a WAV link.
        Ok(self
            .path
            .as_deref()
            .filter(|path| path.is_absolute())
            .and_then(Path::parent))
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn check_signal_session(&self, session: &str) -> Result<(), String> {
        let part = self.current_properties_part(session)?;
        if !self.native_file || part.native_generator_signal().is_none() {
            return Err("Select an editable native generator to test a signal.".into());
        }
        Ok(())
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn read_wav_audio(
        &self,
        session: &str,
        path: &str,
        absolute: bool,
    ) -> Result<Vec<u8>, String> {
        let part = self.current_properties_part(session)?;
        if !self.native_file {
            return Err("Play native WAV sources in a .TSC circuit.".into());
        }
        let directory = self.path.as_deref().and_then(Path::parent);
        part.native_generator_wav_audio(path, absolute, directory)
            .map_err(|why| format!("{}: {why}", part.label))
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn load_wav_file(
        &self,
        session: &str,
        path: &Path,
        absolute: bool,
    ) -> Result<WavSourceFile, String> {
        let directory = self.wav_source_directory(session)?;
        let bytes = std::fs::read(path)
            .map_err(|why| format!("Cannot open WAV file {}: {why}", path.display()))?;
        tiara_formats::wav_audio::PcmWave::read(&bytes)
            .map_err(|why| format!("Cannot open WAV file {}: {why}", path.display()))?;
        let full = std::path::absolute(path).map_err(|why| why.to_string())?;
        let relative = if absolute {
            None
        } else {
            directory
                .and_then(|directory| std::path::absolute(directory).ok())
                .and_then(|directory| relative_wav_path(&directory, &full))
        };
        Ok(WavSourceFile {
            absolute: relative.is_none(),
            path: wav_path_text(relative.unwrap_or(full))?,
        })
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn convert_wav_path(
        &self,
        session: &str,
        path: &str,
        absolute: bool,
    ) -> Result<String, String> {
        let directory = self.wav_source_directory(session)?;
        // FUN_01127b00 changes only a linked file name in the open draft.
        if matches!(path, "" | "<embedded>") {
            return Ok(path.to_owned());
        }
        #[cfg(not(windows))]
        let path = &path.replace('\\', "/");
        let path = Path::new(path);
        let directory = directory.ok_or("A relative WAV path needs the circuit directory.")?;
        let directory = std::path::absolute(directory).map_err(|why| why.to_string())?;
        if path.is_absolute() == absolute {
            return wav_path_text(path.to_path_buf());
        }
        if absolute {
            if matches!(
                path.components().next(),
                Some(std::path::Component::Prefix(_))
            ) {
                return Err("Choose a WAV file with a complete drive path.".into());
            }
            return wav_path_text(
                std::path::absolute(directory.join(path)).map_err(|why| why.to_string())?,
            );
        }
        let full = std::path::absolute(path).map_err(|why| why.to_string())?;
        let relative = relative_wav_path(&directory, &full).ok_or(
            "The WAV file and the circuit must be on the same drive to use a relative path.",
        )?;
        wav_path_text(relative)
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn pwl_file_paths(
        &self,
        session: &str,
    ) -> Result<(Option<PathBuf>, Option<PathBuf>), String> {
        let part = self.current_properties_part(session)?;
        if !self.native_file || part.native_generator_signal().is_none() {
            return Err("Select an editable native generator to open a PWL file.".into());
        }
        Ok(self.waveform_paths())
    }

    #[cfg(any(feature = "desktop", test))]
    fn waveform_paths(&self) -> (Option<PathBuf>, Option<PathBuf>) {
        let file = self
            .properties
            .as_ref()
            .and_then(|pending| pending.waveform_file.clone());
        let directory = file
            .as_deref()
            .or(self.path.as_deref())
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        (file, directory)
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn load_pwl_file(
        &mut self,
        session: &str,
        path: &Path,
    ) -> Result<PwlSourceFile, String> {
        self.pwl_file_paths(session)?;
        let bytes = std::fs::read(path)
            .map_err(|why| format!("Cannot open PWL file {}: {why}", path.display()))?;
        let name = self.remember_waveform_file(path.to_path_buf());
        let text = tiara_circuit::schematic_file::decode_pwl_text(&bytes).into_owned();
        Ok(PwlSourceFile { name, text })
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn save_pwl_file(
        &mut self,
        session: &str,
        path: &Path,
        text: &str,
        repeat_entire: bool,
    ) -> Result<String, String> {
        self.pwl_file_paths(session)?;
        let path = if path.extension().is_none() {
            path.with_extension("pwl")
        } else if super::has_extension(path, "pwl") {
            path.to_path_buf()
        } else {
            return Err("Choose a .pwl waveform filename.".into());
        };
        let bytes = tiara_circuit::schematic_file::encode_pwl_text(text, repeat_entire)?;
        tiara_formats::atomic_file::write(&path, &bytes)
            .map_err(|why| format!("Cannot save PWL file {}: {why}", path.display()))?;
        Ok(self.remember_waveform_file(path))
    }

    #[cfg(any(feature = "desktop", test))]
    fn remember_waveform_file(&mut self, path: PathBuf) -> String {
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        if let Some(pending) = &mut self.properties {
            pending.waveform_file = Some(path);
        }
        name
    }

    fn current_properties_part(&self, session: &str) -> Result<&Part, String> {
        let pending = self
            .properties
            .as_ref()
            .filter(|pending| pending.token == session)
            .ok_or("This Properties session is no longer active.")?;
        self.sheet
            .document()
            .parts()
            .iter()
            .find(|part| *part == &pending.part)
            .filter(|part| !part.locked)
            .ok_or_else(|| {
                "The component changed while Properties was open. Close and reopen Properties."
                    .into()
            })
    }

    /// Cancels this session only. A late cancellation cannot close a newer one.
    pub fn cancel_component_properties(&mut self, session: &str) {
        if self
            .properties
            .as_ref()
            .is_some_and(|pending| pending.token == session)
        {
            self.properties = None;
        }
    }
}

#[cfg(any(feature = "desktop", test))]
fn wav_path_text(path: PathBuf) -> Result<String, String> {
    path.into_os_string()
        .into_string()
        .map_err(|_| "The WAV path contains invalid text.".into())
}

#[cfg(any(feature = "desktop", test))]
fn relative_wav_path(directory: &Path, file: &Path) -> Option<PathBuf> {
    use std::path::Component;

    let shared = directory
        .components()
        .zip(file.components())
        .take_while(|(a, b)| {
            a == b || (cfg!(windows) && a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
        })
        .count();
    let mut result = PathBuf::new();
    for component in directory.components().skip(shared) {
        match component {
            Component::Normal(_) => result.push(".."),
            _ => return None,
        }
    }
    result.extend(file.components().skip(shared));
    result.is_relative().then_some(result)
}
