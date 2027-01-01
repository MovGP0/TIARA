use super::{array, get, number, set, text};
use js_sys::{Array, Object};
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

fn bus_inputs(condition: &JsValue, source: &JsValue) -> Array {
    let output = Array::new();
    if text(&get(condition, "on"), "event") == "observe" {
        output.push(source);
    }
    let bus = get(condition, "bus");
    let channel = |input: &JsValue| {
        if input.is_truthy() {
            output.push(&get(input, "channel"));
        }
    };
    match text(&bus, "protocol").as_str() {
        "parallel" => {
            for bit in array(&get(&bus, "bits")).iter() {
                channel(&bit);
            }
            channel(&get(&bus, "clock"));
        }
        "uart" | "can" => channel(&get(&bus, "input")),
        "spi" | "i2c" => {
            channel(&get(&bus, "clock"));
            channel(&get(&bus, "data"));
            channel(&get(&bus, "select"));
        }
        _ => {}
    }
    output
}

#[wasm_bindgen]
pub fn scope_trigger_inputs(trigger: &JsValue) -> Array {
    let source = get(trigger, "source");
    let condition = get(trigger, "condition");
    match text(&condition, "kind").as_str() {
        "bus" => bus_inputs(&condition, &source),
        "pattern" => array(&get(&condition, "bits"))
            .iter()
            .enumerate()
            .filter(|(_, bit)| bit != "ignore")
            .map(|(i, _)| JsValue::from(i as f64))
            .collect(),
        "delay" => Array::of2(&source, &get(&condition, "other")),
        "setupHold" => Array::of2(&source, &get(&condition, "data")),
        _ => Array::of1(&source),
    }
}

#[wasm_bindgen]
pub fn scope_inputs(settings: &JsValue, channels: &JsValue) -> JsValue {
    let channels = array(channels);
    let sources = scope_trigger_inputs(&get(settings, "trigger"));
    let wired = |index: f64| {
        channels
            .iter()
            .any(|c| number(&c, "number").total_cmp(&(index + 1.)).is_eq())
    };
    let connected = array(&get(settings, "channels"))
        .iter()
        .enumerate()
        .any(|(i, c)| get(&c, "enabled").is_truthy() && wired(i as f64));
    let triggered = sources.length() > 0 && sources.iter().all(|i| i.as_f64().is_some_and(wired));
    let result = Object::new();
    set(&result, "connected", connected);
    set(&result, "triggered", triggered);
    result.into()
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Protocol {
    Parallel,
    Uart,
    Spi,
    I2c,
    Can,
}

fn bus(protocol: Protocol) -> Value {
    let input = |channel: i32| json!({"channel":channel,"threshold":1.65});
    match protocol {
        Protocol::Parallel => {
            json!({"protocol":"parallel","clock":null,"edge":"rising","bits":[input(0),input(1),null,null]})
        }
        Protocol::Uart => {
            json!({"protocol":"uart","input":input(0),"tx":false,"inverted":false,"baud":9600,"width":8,"lsb":true,"parity":"none","stop":1})
        }
        Protocol::I2c => json!({"protocol":"i2c","clock":input(0),"data":input(1)}),
        Protocol::Spi => {
            json!({"protocol":"spi","clock":input(0),"data":input(1),"select":input(2),"activeLow":true,"idle":0.001,"edge":"rising","width":8,"lsb":false})
        }
        Protocol::Can => {
            json!({"protocol":"can","input":input(0),"signal":"transceiver","baud":50000,"position":0.75})
        }
    }
}

#[wasm_bindgen]
pub fn scope_new_bus(protocol: &str) -> Result<String, JsError> {
    Ok(bus(serde_json::from_value(protocol.into())?).to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Edge,
    Pulse,
    Slope,
    Pattern,
    Timeout,
    Runt,
    Window,
    Delay,
    SetupHold,
    Nth,
    Video,
    Bus,
}

#[wasm_bindgen]
pub fn scope_new_condition(kind: &str, source: u32, time: f64) -> Result<String, JsError> {
    let timing = json!({"test":"less","upper":time});
    let next = (source + 1) % 4;
    let condition = match serde_json::from_value(kind.into())? {
        Kind::Edge => json!({"kind":kind}),
        Kind::Pulse => json!({"kind":kind,"timing":timing}),
        Kind::Slope => json!({"kind":kind,"low":0.3,"high":2.7,"timing":timing}),
        Kind::Pattern => {
            json!({"kind":kind,"bits":["high","ignore","ignore","ignore"],"levels":[1.65,1.65,1.65,1.65],"timing":null})
        }
        Kind::Timeout => json!({"kind":kind,"seconds":time}),
        Kind::Runt => json!({"kind":kind,"low":0.3,"high":2.7,"timing":null}),
        Kind::Window => json!({"kind":kind,"low":0.3,"high":2.7,"event":"enter","seconds":time}),
        Kind::Delay => json!({"kind":kind,"other":next,"level":0,"edge":"rising","timing":timing}),
        Kind::SetupHold => json!({"kind":kind,"data":next,"level":0,"setup":time,"hold":time}),
        Kind::Nth => json!({"kind":kind,"idle":time,"count":2}),
        Kind::Video => json!({"kind":kind,"standard":"ntsc","rate":30,"sync":"all","line":1}),
        Kind::Bus => json!({"kind":kind,"bus":bus(Protocol::Parallel),"on":{"event":"observe"}}),
    };
    Ok(condition.to_string())
}
