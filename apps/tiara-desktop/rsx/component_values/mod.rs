//! One draft per properties session. The host owns the native dialog and
//! nested editors. Their replies update this draft without replacing it.
mod fields;
mod pulse;

use crate::{component_fields::Rail, signal_editor::Draft as GeneratorSignal};
use dioxus::prelude::*;
use pulse::{Pulse, Row, Sequence};
use serde::{Deserialize, Serialize};

crate::instrument_view!(ComponentValues, Snapshot, PropertyCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    properties: Properties,
    rail: Option<Rail>,
    headings: Vec<String>,
    levels: Vec<(String, String)>,
    hint: String,
    event: Option<(u32, PropertyEvent)>,
}

#[derive(Deserialize)]
enum PropertyEvent {
    Submit,
    Draft(String),
    Signal(GeneratorSignal),
    Loaded { rows: Vec<Row>, name: String },
    Saved(String),
}

#[derive(Serialize)]
enum PropertyCommand {
    Submit(Box<Changes>),
    Error(&'static str),
    Changed {
        focus: Option<usize>,
    },
    Load,
    Save(Vec<Row>),
    Signal {
        signal: GeneratorSignal,
        bias: String,
        unit: &'static str,
    },
    Draft {
        value: String,
        unit: String,
    },
}

#[derive(Deserialize)]
struct Properties {
    part: Part,
    value_editor: Option<ValueEditor>,
    generator_signal: Option<GeneratorSignal>,
    storage_startup: Option<Startup>,
    storage_startup_can_disable: Option<bool>,
    fault: Option<String>,
    bom_parameters: Option<Vec<String>>,
    module_name: Option<String>,
    module_name_editable: Option<bool>,
    digital_pulse: Option<Pulse>,
    switch_high: Option<bool>,
    speaker_io: Option<String>,
    digital_pulse_error: Option<String>,
    impedance_frequency_editable: Option<bool>,
    draft_source_unit: Option<String>,
}

#[derive(Deserialize)]
struct Part {
    label: String,
    value: String,
    kind: String,
    catalogue: Option<Catalogue>,
}

#[derive(Deserialize)]
struct Catalogue {
    name: String,
    catalogue: String,
}

#[derive(Deserialize, Clone)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum ValueEditor {
    Plain,
    ReadOnly,
    NumericPassive,
    DiodeModel,
    Potentiometer { resistance: String, wiper: String },
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Eq)]
struct Startup {
    enabled: bool,
    value: String,
}

struct Draft {
    revision: u32,
    label: String,
    value: String,
    editor: Option<ValueEditor>,
    signal: Option<GeneratorSignal>,
    startup: Option<Startup>,
    pulse: Option<Sequence>,
    switch_high: Option<bool>,
    speaker_io: Option<String>,
    fault: Option<String>,
    bom_parameters: Option<Vec<String>>,
    module_name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Changes {
    label: String,
    value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    signal: Option<GeneratorSignal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    startup: Option<Startup>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pulse: Option<Pulse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    switch_high: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    speaker_io: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fault: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bom_parameters: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    module_name: Option<String>,
}

fn changed<T: PartialEq + Clone>(draft: Option<&T>, original: Option<&T>) -> Option<T> {
    draft.filter(|item| Some(*item) != original).cloned()
}

impl Draft {
    fn new(snapshot: &Snapshot) -> Self {
        let properties = &snapshot.properties;
        let part = &properties.part;
        let value = if part.value.is_empty() {
            snapshot
                .rail
                .as_ref()
                .map_or_else(String::new, |rail| rail.label.clone())
        } else {
            part.value.clone()
        };
        Self {
            revision: 0,
            label: part.label.clone(),
            value,
            editor: properties.value_editor.clone(),
            signal: properties.generator_signal.clone(),
            startup: properties.storage_startup.clone(),
            pulse: properties.digital_pulse.as_ref().map(Sequence::new),
            switch_high: properties.switch_high,
            speaker_io: properties.speaker_io.clone(),
            fault: properties.fault.clone(),
            bom_parameters: properties.bom_parameters.clone(),
            module_name: properties.module_name.clone(),
        }
    }

    fn edited_value(&self, source: &Properties) -> Result<String, &'static str> {
        if let (
            Some(ValueEditor::Potentiometer { resistance, wiper }),
            Some(ValueEditor::Potentiometer {
                resistance: original,
                wiper: position,
            }),
        ) = (&self.editor, &source.value_editor)
            && (resistance != original || wiper != position)
        {
            let resistance = resistance.trim();
            let wiper = wiper.trim();
            if resistance.is_empty()
                || resistance.ends_with('%')
                || wiper.contains('%')
                || wiper.contains(char::is_whitespace)
            {
                return Err(
                    "Enter a resistance and an optional wiper percentage without the % sign.",
                );
            }
            return Ok(if wiper.is_empty() {
                resistance.to_owned()
            } else {
                format!("{resistance} {wiper}%")
            });
        }
        // Retain original expressions, including a potentiometer's implicit 50%.
        Ok(self.value.clone())
    }

    fn submit(&self, source: &Properties) -> Result<Changes, &'static str> {
        let pulse = match (&self.pulse, &source.digital_pulse) {
            (Some(pulse), Some(original)) => pulse.changes(original)?,
            _ => None,
        };
        Ok(Changes {
            label: self.label.clone(),
            value: self.edited_value(source)?,
            signal: changed(self.signal.as_ref(), source.generator_signal.as_ref()),
            startup: changed(self.startup.as_ref(), source.storage_startup.as_ref()),
            pulse,
            switch_high: self.switch_high,
            speaker_io: self.speaker_io.clone(),
            fault: changed(self.fault.as_ref(), source.fault.as_ref()),
            bom_parameters: changed(self.bom_parameters.as_ref(), source.bom_parameters.as_ref()),
            module_name: changed(self.module_name.as_ref(), source.module_name.as_ref()),
        })
    }

    fn apply(&mut self, source: &Properties, event: &PropertyEvent) -> PropertyCommand {
        match event {
            PropertyEvent::Submit => {
                return match self.submit(source) {
                    Ok(result) => PropertyCommand::Submit(Box::new(result)),
                    Err(message) => PropertyCommand::Error(message),
                };
            }
            PropertyEvent::Draft(text) => self.value.clone_from(text),
            PropertyEvent::Signal(signal) => self.signal = Some(signal.clone()),
            PropertyEvent::Loaded { rows, name } => {
                if let Some(pulse) = &mut self.pulse {
                    pulse.rows.clone_from(rows);
                    pulse.file_name.clone_from(name);
                }
            }
            PropertyEvent::Saved(name) => {
                if let Some(pulse) = &mut self.pulse {
                    pulse.file_name.clone_from(name);
                }
            }
        }
        PropertyCommand::Changed { focus: None }
    }
}

#[derive(Clone, Copy)]
struct Editor {
    draft: Signal<Draft>,
    send: Callback<PropertyCommand>,
}

impl Editor {
    fn edit(mut self, change: impl FnOnce(&mut Draft)) {
        change(&mut self.draft.write());
        self.send.call(PropertyCommand::Changed { focus: None });
    }
}

fn render(view: &Snapshot, send: Callback<PropertyCommand>) -> Element {
    let mut draft = use_signal(|| Draft::new(view));
    let revision = draft.peek().revision;
    if let Some((id, event)) = &view.event
        && revision != *id
    {
        let command = {
            let mut active = draft.write();
            active.revision = *id;
            active.apply(&view.properties, event)
        };
        send.call(command);
    }
    let editor = Editor { draft, send };
    let current = draft.read();
    fields::render(view, &current, editor)
}
