use super::{Device, Fields, tag};
use js_sys::{Array, Object};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
enum InstrumentMessage {
    CircuitChangedEvent,
    SelectInstrumentCommand,
    CloseInstrumentCommand,
    OpenInstrumentCommand,
}

fn keep(tab: &JsValue, sheet: &JsValue) -> bool {
    if tab.field("owner") != sheet.field("interactiveOwner") {
        let document = tab.field("documentId");
        return document != sheet.field("documentId")
            && sheet
                .items("documents")
                .iter()
                .any(|doc| doc.field("id") == document);
    }
    let id = tab.field("id");
    if id.is_undefined() {
        return true;
    }
    let kind = tab.field("kind");
    if kind.is_truthy()
        && !sheet
            .items("parts")
            .iter()
            .any(|part| part.field("id") == id && part.field("kind") == kind)
    {
        return false;
    }
    let device = tab.field("device");
    match tag::<Device>(&device) {
        Some(Device::Voltmeter | Device::Ammeter) => sheet
            .items("quickMeters")
            .iter()
            .any(|meter| meter.field("id") == id && meter.field("device") == device),
        Some(Device::Impedance | Device::Lcr) => sheet
            .items("impedanceMeters")
            .iter()
            .any(|meter| meter.field("id") == id),
        _ => kind.is_truthy(),
    }
}

fn open(tabs: &Array, message: &JsValue) -> Array {
    let instrument = message.field("instrument");
    let owner = message.field("owner");
    let device = instrument.field("device");
    let id = instrument.field("id");
    let requested = instrument.field("slot");
    let mut order = 0.0_f64;
    let mut slots = Vec::new();
    let mut existing = None;
    for tab in tabs.iter() {
        order = order.max(tab.field("order").as_f64().unwrap_or_default());
        if tab.field("owner") != owner || tab.field("device") != device {
            continue;
        }
        let slot = tab.field("slot");
        slots.push(slot.as_f64().unwrap_or_default());
        if existing.is_none()
            && tab.field("id") == id
            && (!requested.is_truthy() || requested == slot)
        {
            existing = Some(tab);
        }
    }
    if let Some(selected) = existing {
        // Only a new focus object is needed. Keep the existing session and order.
        let next: Array = tabs.iter().filter(|tab| *tab != selected).collect();
        next.push(&selected.copy_fields());
        return next;
    }
    let mut slot = requested.as_f64().unwrap_or(1.0);
    while slots.contains(&slot) {
        slot += 1.0;
    }
    let next = tabs.slice(0, tabs.length());
    next.push(&record! {
        "device":device,
        "id":id,
        "owner":owner,
        "documentId":message.field("documentId"),
        "session":message.field("session"),
        "slot":slot,
        "kind":message.field("kind"),
        "order":order+1.0,
    });
    next
}

#[wasm_bindgen]
pub fn instrument_route(tabs: &Array, message: &JsValue) -> Array {
    let matches = |tab: &JsValue| {
        tab.field("owner") == message.field("owner")
            && tab.field("session") == message.field("session")
    };
    match tag(&message.field("type")) {
        Some(InstrumentMessage::CircuitChangedEvent) => {
            let sheet = message.field("sheet");
            let next: Array = tabs.iter().filter(|tab| keep(tab, &sheet)).collect();
            if next.length() == tabs.length() {
                tabs.clone()
            } else {
                next
            }
        }
        Some(InstrumentMessage::SelectInstrumentCommand) => {
            let Some(selected) = tabs.iter().find(matches) else {
                return tabs.clone();
            };
            let next: Array = tabs.iter().filter(|tab| *tab != selected).collect();
            next.push(&selected);
            next
        }
        Some(InstrumentMessage::CloseInstrumentCommand) => {
            tabs.iter().filter(|tab| !matches(tab)).collect()
        }
        Some(InstrumentMessage::OpenInstrumentCommand) => open(tabs, message),
        None => tabs.clone(),
    }
}
