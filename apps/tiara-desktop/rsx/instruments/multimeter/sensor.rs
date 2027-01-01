use super::{Reading, References, decimal, sensor as curves};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsValue;

#[derive(Clone, Default, Deserialize, Serialize)]
struct Pair {
    input: String,
    quantity: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct Draft {
    name: String,
    unit: String,
    pairs: Vec<Pair>,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            name: String::new(),
            unit: String::new(),
            pairs: vec![Pair::default(); 2],
        }
    }
}

#[derive(Deserialize)]
struct Snapshot {
    owner: u32,
    refs: References,
    reading: Option<Reading>,
}

struct Editor {
    key: String,
    list: Vec<Draft>,
    draft: Draft,
    edit: bool,
    failure: String,
    unreadable: bool,
}

impl Editor {
    fn storage(key: &str) -> Result<(web_sys::Storage, String), JsValue> {
        let storage = web_sys::window()
            .ok_or(JsValue::NULL)?
            .local_storage()?
            .ok_or(JsValue::NULL)?;
        let data = storage.get_item(key)?.unwrap_or_else(|| "[]".into());
        Ok((storage, data))
    }

    fn new(snapshot: &Snapshot) -> Self {
        let key = format!(
            "tiara.bench.sensor.v1.{}.{}",
            snapshot.owner,
            snapshot.refs.mode.value()
        );
        let list = Self::storage(&key).ok().and_then(|(_, data)| {
            curves::sensor_profiles(&data).ok()?;
            serde_json::from_str(&data).ok()
        });
        let mut editor = Self {
            key,
            unreadable: list.is_none(),
            list: list.unwrap_or_default(),
            draft: Draft::default(),
            edit: true,
            failure: String::new(),
        };
        editor.recall(&snapshot.refs.sensor);
        editor
    }

    fn recall(&mut self, name: &str) {
        let item = self.list.iter().find(|curve| curve.name == name);
        self.edit = item.is_none();
        self.draft = item.cloned().unwrap_or_default();
        self.failure.clear();
    }

    fn save(&mut self, editing: &str) -> Result<String, JsValue> {
        // Refresh the library before updating it to retain changes from another window.
        let (storage, data) = Self::storage(&self.key)?;
        let draft = serde_json::to_string(&self.draft).map_err(wasm_bindgen::JsError::from)?;
        let next = curves::sensor_save(&data, &draft, editing)?;
        let list = serde_json::from_str(&next).map_err(wasm_bindgen::JsError::from)?;
        storage.set_item(&self.key, &next)?;
        self.list = list;
        self.failure.clear();
        self.edit = false;
        self.unreadable = false;
        Ok(self.draft.name.trim().into())
    }

    fn apply(&mut self, command: SensorCommand, selected: &str) -> Option<String> {
        match command {
            SensorCommand::RecallCommand { name } => {
                self.recall(&name);
                return Some(name);
            }
            SensorCommand::NameCommand { value } => self.draft.name = value,
            SensorCommand::UnitCommand { value } => self.draft.unit = value,
            SensorCommand::PairCommand {
                index,
                column,
                value,
            } => {
                let pair = self.draft.pairs.get_mut(index)?;
                match column {
                    Column::Input => pair.input = value,
                    Column::Quantity => pair.quantity = value,
                }
            }
            SensorCommand::RemoveCommand { index } => {
                if index < self.draft.pairs.len() && self.draft.pairs.len() > 2 {
                    self.draft.pairs.remove(index);
                }
            }
            SensorCommand::AddCommand => self.draft.pairs.push(Pair::default()),
            SensorCommand::SaveCommand => match self.save(selected) {
                Ok(name) => return Some(name),
                Err(why) => {
                    self.failure = js_sys::Reflect::get(&why, &"message".into())
                        .ok()
                        .and_then(|v| v.as_string())
                        .unwrap_or_else(|| "Unable to save this sensor.".into());
                }
            },
            SensorCommand::CancelCommand => {
                self.recall(selected);
                return Some(selected.into());
            }
            SensorCommand::EditCommand => self.edit = true,
        }
        None
    }
}

enum Column {
    Input,
    Quantity,
}

enum SensorCommand {
    RecallCommand {
        name: String,
    },
    NameCommand {
        value: String,
    },
    UnitCommand {
        value: String,
    },
    PairCommand {
        index: usize,
        column: Column,
        value: String,
    },
    RemoveCommand {
        index: usize,
    },
    AddCommand,
    SaveCommand,
    CancelCommand,
    EditCommand,
}
#[derive(Serialize)]
struct SelectionCommand {
    refs: References,
}

crate::instrument_view!(SensorConversion, Snapshot, SelectionCommand, sensor);

fn sensor(snapshot: &Snapshot, emit: Callback<SelectionCommand>) -> Element {
    let mut editor = use_signal(|| Editor::new(snapshot));
    let refs = snapshot.refs.clone();
    let send = use_callback(move |command| {
        let selection = editor.write().apply(command, &refs.sensor);
        if let Some(sensor) = selection {
            emit.call(SelectionCommand {
                refs: References {
                    sensor,
                    ..refs.clone()
                },
            });
        }
    });
    let view = editor.read();
    let draft = &view.draft;
    let selected = &snapshot.refs.sensor;
    let active = view.list.iter().any(|curve| curve.name == *selected);
    let mode = snapshot.refs.mode;
    let unit = mode.unit();
    let input = snapshot
        .reading
        .as_ref()
        .and_then(|reading| reading.sample(mode));
    let points = curves::calibration(&serde_json::to_value(draft).unwrap_or_default());
    let invalid = points.is_err() || view.unreadable;
    let error = if view.unreadable {
        "Cannot read this meter’s saved sensors."
    } else if !view.failure.is_empty() || !view.edit {
        &view.failure
    } else {
        points.as_ref().err().copied().unwrap_or_default()
    };
    let reading = match (input, points) {
        (Some(input), Ok(points)) => curves::interpolate(&points, input).map_or_else(
            || "Outside curve".into(),
            |result| {
                let rounded = js_sys::Number::from(result)
                    .to_precision(6)
                    .map_or(result, |n| super::numeric(&String::from(n)));
                format!("{} {}", decimal(rounded), draft.unit.trim())
            },
        ),
        _ => "—".into(),
    };
    rsx! {
        strong {aria_label:"Sensor reading","{reading}"}
        label {"Saved sensor"
            select {value:"{selected}",onchange:move |e|send.call(SensorCommand::RecallCommand{name:e.value()}),
                option {value:"","New sensor"}
                for name in view.list.iter().map(|curve| &curve.name) {option {value:"{name}",selected:name==selected,"{name}"}}
            }
        }
        if view.edit {
            small {"Linear interpolation · preview"}
            label {"Sensor name" input {maxlength:"48",value:"{draft.name}",oninput:move |e|send.call(SensorCommand::NameCommand{value:e.value()})}}
            label {"Output unit" input {placeholder:"°C",value:"{draft.unit}",oninput:move |e|send.call(SensorCommand::UnitCommand{value:e.value()})}}
            div {class:"dmm-pairs",
                span {"Measured ({unit})"} span {"Quantity"} span {}
                for (index,pair) in draft.pairs.iter().enumerate(){
                    div {
                        input {r#type:"number",step:"any",aria_label:"Measured {index+1}",value:"{pair.input}",
                            oninput:move |e|send.call(SensorCommand::PairCommand{index,column:Column::Input,value:e.value()})}
                        input {r#type:"number",step:"any",aria_label:"Quantity {index+1}",value:"{pair.quantity}",
                            oninput:move |e|send.call(SensorCommand::PairCommand{index,column:Column::Quantity,value:e.value()})}
                        button {r#type:"button",aria_label:"Remove pair {index+1}",disabled:draft.pairs.len()<=2,
                            onclick:move |_|send.call(SensorCommand::RemoveCommand{index}),"×"}
                    }
                }
            }
            button {r#type:"button",class:"vi-key",onclick:move |_|send.call(SensorCommand::AddCommand),"Add pair"}
            div {
                button {r#type:"button",class:"vi-key",disabled:invalid,onclick:move |_|send.call(SensorCommand::SaveCommand),"Save"}
                if active {button {r#type:"button",class:"vi-key",onclick:move |_|send.call(SensorCommand::CancelCommand),"Cancel"}}
            }
            small {class:"dmm-sensor-help","DCV, DCI and two-wire Ω only. Frequency, four-wire, thermocouple and nonlinear conversion are unavailable."}
        }else{button {r#type:"button",class:"vi-key",onclick:move |_|send.call(SensorCommand::EditCommand),"Edit sensor"}}
        if !error.is_empty() {small {role:"alert","{error}"}}
    }
}
