//! Device and tab placement. Keep references into the live sheet and runtime
//! bank so that routing never copies traces, recordings or focus requests.
use super::stream_state::Fields;
use js_sys::{Array, Object};
use serde::Deserialize;
use serde::de::value::{Error, StrDeserializer};
use wasm_bindgen::prelude::*;

macro_rules! record {
    ($($key:literal: $value:expr),+ $(,)?) => {{
        let result: JsValue = Object::new().into();
        $(result.put($key, $value);)+
        result
    }};
}

mod rack;
mod route;

fn tag<T: serde::de::DeserializeOwned>(value: &JsValue) -> Option<T> {
    let name = value.as_string()?;
    T::deserialize(StrDeserializer::<Error>::new(&name)).ok()
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Device {
    Voltmeter,
    Ammeter,
    Impedance,
    Lcr,
    Multimeter,
    Oscilloscope,
    Generator,
    Supply,
    Load,
    Pattern,
    Analyzer,
    Rf,
    Xy,
    Spectrum,
    Signal,
    Network,
}

impl Device {
    const fn quick(self) -> bool {
        matches!(
            self,
            Self::Voltmeter | Self::Ammeter | Self::Impedance | Self::Lcr
        )
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Voltmeter => "Voltmeter",
            Self::Ammeter => "Ammeter",
            Self::Impedance => "Impedance meter",
            Self::Lcr => "LCR meter",
            Self::Multimeter => "Multimeter",
            Self::Oscilloscope => "Oscilloscope",
            Self::Generator => "Function generator",
            Self::Supply => "Power supply",
            Self::Load => "Electronic load",
            Self::Pattern => "Digital generator",
            Self::Analyzer => "Logic analyzer",
            Self::Rf => "RF generator",
            Self::Xy => "XY recorder",
            Self::Spectrum => "Spectrum analyzer",
            Self::Signal => "Signal analyzer",
            Self::Network => "Network analyzer",
        }
    }

    fn label(self, tab: &JsValue, part: &JsValue) -> String {
        let title = self.title();
        let label = part.text("label");
        if !label.is_empty() {
            format!("{title} · {label}")
        } else if self == Self::Multimeter {
            format!("{title} {}", tab.field("slot").as_f64().unwrap_or_default())
        } else {
            title.to_owned()
        }
    }
}

fn part_by_id(sheet: &JsValue, id: &JsValue) -> JsValue {
    if id.is_undefined() {
        return JsValue::UNDEFINED;
    }
    sheet
        .items("parts")
        .iter()
        .find(|part| part.field("id") == *id)
        .unwrap_or(JsValue::UNDEFINED)
}

#[wasm_bindgen]
pub fn instrument_open_command(sheet: &JsValue, instrument: &JsValue) -> JsValue {
    let owner = sheet.field("interactiveOwner");
    if !owner.is_truthy() {
        return JsValue::UNDEFINED;
    }
    let part = part_by_id(sheet, &instrument.field("id"));
    record! {
        "type":"OpenInstrumentCommand",
        "owner":owner,
        "documentId":sheet.field("documentId"),
        "instrument":instrument.clone(),
        "kind":part.field("kind"),
    }
}

fn temporary_meter(tab: &JsValue) -> bool {
    tab.field("id").is_undefined()
        && tag::<Device>(&tab.field("device")) == Some(Device::Multimeter)
}

#[wasm_bindgen]
pub fn instrument_placement(sheet: &JsValue, all: &Array) -> JsValue {
    let owner = sheet.field("interactiveOwner");
    let tabs = Array::new();
    let sessions = Array::new();
    let single_meter = all
        .iter()
        .filter(|tab| tab.field("owner") == owner && temporary_meter(tab))
        .take(2)
        .count()
        == 1;
    for tab in all.iter() {
        let Some(device) = tag::<Device>(&tab.field("device")) else {
            continue;
        };
        let active = tab.field("owner") == owner;
        let part = if active {
            tabs.push(&tab);
            part_by_id(sheet, &tab.field("id"))
        } else {
            JsValue::UNDEFINED
        };
        let close = record! {
            "type":"CloseInstrumentCommand",
            "owner":tab.field("owner"),
            "session":tab.field("session"),
        };
        let row = record! {
            "active":active,
            "label":device.label(&tab,&part),
            "quick":device.quick(),
            "close":close,
        };
        if single_meter && temporary_meter(&tab) {
            let slot = if tab.field("slot") == 1 { 2 } else { 1 };
            row.put("add", record! {"device":tab.field("device"),"slot":slot});
        }
        row.put("tab", tab);
        sessions.push(&row);
    }
    record! {"tabs":tabs,"sessions":sessions}
}
