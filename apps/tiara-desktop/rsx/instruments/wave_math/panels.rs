//! Build compact Dioxus snapshots. Capture arrays stay outside the JSON bridge.
use super::{
    array, get, index,
    monitor::{monitor_gate_seconds, monitor_voltage},
    number,
    search::{
        scope_find, scope_from_trigger, scope_to_trigger, scope_track_cursor, scope_valid_timing,
    },
    session::scope_paired,
    text,
};
use crate::instruments::{measure_math::scope_quantity_unit, units};
use js_sys::Array;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

fn formatted(value: f64, unit: &str) -> String {
    if !value.is_finite() {
        return "—".into();
    }
    if matches!(unit, "°" | "%") {
        format!("{}{unit}", units::reading(value, ""))
    } else {
        units::reading(value, unit)
    }
}

fn name(i: u32) -> String {
    if i < 4 {
        format!("CH{}", i + 1)
    } else {
        format!("Math{}", i - 3)
    }
}

fn unit(traces: &Array, i: u32) -> String {
    get(&traces.get(i), "unit")
        .as_string()
        .unwrap_or_else(|| "V".into())
}

fn source(label: &str, value: u32, traces: Option<&Array>, field: &str) -> Value {
    let options = (0..if traces.is_some() { 8 } else { 4 })
        .map(|i| {
            (
                name(i),
                i >= 4 && traces.is_none_or(|t| !t.get(i).is_truthy()),
            )
        })
        .collect::<Vec<_>>();
    json!({"view":"AnalysisSource","field":field,"snapshot":{"label":label,"value":value,"options":options}})
}

fn entry(label: &str, value: f64, unit: &str, field: &str, limits: &Value) -> Value {
    json!({"view":"AnalysisEntry","field":field,"snapshot":{"label":label,"value":value,"unit":unit,"limits":limits}})
}

fn thresholds(model: &JsValue, traces: &Array, i: u32) -> Value {
    let levels = get(&get(model, "levels"), &i.to_string());
    let label = unit(traces, i);
    let percent = get(&levels, "percent").is_truthy();
    let method = text(&levels, "method");
    let relative = if percent { "%" } else { &label };
    let mut lower = json!({"below":number(&levels,"middle")});
    let mut upper = json!({"above":number(&levels,"middle")});
    if percent {
        lower["min"] = json!(0);
        upper["max"] = json!(100);
    }
    let middle = json!({"above":number(&levels,"lower"),"below":number(&levels,"upper")});
    let field = |key: &str, title: &str, symbol: &str, limits: &Value| {
        entry(title, number(&levels, key), symbol, key, limits)
    };
    json!({"view":"AnalysisThresholds","source":i,
        "snapshot":{"source":name(i),"label":label,"percent":percent,"method":method},
        "slots":{
            "lower":field("lower","Lower",relative,&lower),
            "middle":field("middle","Middle",relative,&middle),
            "upper":field("upper","Upper",relative,&upper),
            "base":field("base","Base",&label,&json!({"below":number(&levels,"top")})),
            "top":field("top","Top",&label,&json!({"above":number(&levels,"base")}))
        }
    })
}

fn arrow(direction: &str) -> &'static str {
    if direction == "rising" { "↑" } else { "↓" }
}

fn reading(row: &JsValue, traces: &Array, names: &JsValue) -> Value {
    let choice = get(row, "choice");
    let key = text(&choice, "key");
    let left = index(&choice, "a");
    let symbol = scope_quantity_unit(&key, &unit(traces, left));
    let fmt = |v: f64| formatted(v, &symbol);
    let edges = if scope_paired(&key) {
        format!(
            "{} {}{}",
            arrow(&text(&choice, "first")),
            name(index(&choice, "b")),
            arrow(&text(&choice, "second"))
        )
    } else {
        String::new()
    };
    let title = format!("{} · {}{edges}", text(names, &key), name(left));
    let data = get(&get(row, "stats"), "result");
    let stats=data.is_truthy().then(||json!({
        "count":index(&data,"count"),"min":fmt(number(&data,"min")),"max":fmt(number(&data,"max")),
        "mean":fmt(number(&data,"mean")),"deviation":fmt(number(&data,"ac"))
    }));
    json!({"title":title,"value":fmt(number(row,"value")),"data":stats})
}

fn measurements(
    model: &JsValue,
    traces: &Array,
    rows: &Array,
    zoom: bool,
    names: &JsValue,
) -> Value {
    let choice = get(model, "choice");
    let key = text(&choice, "key");
    let pair = scope_paired(&key);
    let left = index(&choice, "a");
    let right = index(&choice, "b");
    let added = rows.iter().any(|row| {
        let previous = get(&row, "choice");
        ["key", "a", "b", "first", "second"]
            .iter()
            .take(if pair { 5 } else { 2 })
            .all(|field| get(&choice, field) == get(&previous, field))
    });
    let readings = rows
        .iter()
        .map(|row| reading(&row, traces, names))
        .collect::<Vec<_>>();
    let choices = js_sys::Object::keys(names.unchecked_ref::<js_sys::Object>())
        .iter()
        .filter_map(|v| {
            let id = v.as_string()?;
            let title = text(names, &id);
            Some((id, title))
        })
        .collect::<Vec<_>>();
    json!({"view":"AnalysisMeasurements","snapshot":{
        "quantity":key,"names":choices,"pair":pair,"first":text(&choice,"first"),"second":text(&choice,"second"),
        "added":added,"zoom":get(model,"zoom").is_truthy(),"available":zoom,"readings":readings
    },"slots":{
        "a":source("Source A",left,Some(traces),"a"),
        "b":source("Source B",right,Some(traces),"b"),
        "primary":thresholds(model,traces,left),
        "secondary":(pair&&left!=right).then(||thresholds(model,traces,right)),
        "window":entry("Statistics window",number(model,"window"),"","window",&json!({"integer":true,"min":2,"max":100_000}))
    }})
}

fn tracking(model: &JsValue, traces: &Array) -> Value {
    let state = get(model, "tracking");
    let axis = text(&state, "axis");
    let cursors = array(&get(&state, "cursors"));
    let mut slots = json!({});
    let mut hits = Vec::new();
    let mut points = Vec::new();
    for i in 0..2 {
        let cursor = cursors.get(i);
        let channel = index(&cursor, "source");
        let point = scope_track_cursor(&traces.get(channel), &axis, &cursor);
        hits.push(if point.is_truthy() {
            format!(
                "{} · {}",
                formatted(number(&point, "seconds"), "s"),
                formatted(number(&point, "value"), &text(&point, "unit"))
            )
        } else {
            "No intersection".into()
        });
        points.push(point);
        if axis == "off" {
            continue;
        }
        let label = if i == 0 { "A" } else { "B" };
        let (title, symbol) = if axis == "seconds" {
            ("time", "s".to_owned())
        } else {
            ("level", unit(traces, channel))
        };
        slots[format!("cursor{i}")] = json!([
            source(
                &format!("Cursor {label}"),
                channel,
                Some(traces),
                if i == 0 { "cursorA" } else { "cursorB" }
            ),
            entry(
                &format!("{label} {title}"),
                number(&cursor, &axis),
                &symbol,
                if i == 0 { "moveA" } else { "moveB" },
                &json!({})
            ),
            (axis == "value").then(|| entry(
                &format!("{label} nearest to"),
                number(&cursor, "seconds"),
                "s",
                if i == 0 { "nearA" } else { "nearB" },
                &json!({})
            ))
        ]);
    }
    let left = &points[0];
    let right = &points[1];
    let delta = (left.is_truthy() && right.is_truthy()).then(|| {
        let time = formatted(number(right, "seconds") - number(left, "seconds"), "s");
        let symbol = text(left, "unit");
        if symbol == text(right, "unit") {
            format!(
                "{time} · ΔY {}",
                formatted(number(right, "value") - number(left, "value"), &symbol)
            )
        } else {
            time
        }
    });
    json!({"view":"AnalysisTracking","snapshot":{"axis":axis,"linked":get(&state,"linked").is_truthy(),"hits":hits,"delta":delta},"slots":slots})
}

fn histogram(model: &JsValue, traces: &Array) -> Value {
    let area = get(model, "area");
    let channel = index(&area, "source");
    let label = unit(traces, channel);
    let horizontal = get(&area, "direction") == "horizontal";
    let symbol = if horizontal { "s" } else { &label };
    let data = get(model, "histogram");
    let result = data.is_truthy().then(|| {
        let peak = index(&data, "peak");
        let width = number(&data, "width");
        let start = number(&data, "start");
        let fmt = |key: &str| formatted(number(&data, key), symbol);
        let bars = array(&get(&data, "bins"))
            .iter()
            .enumerate()
            .map(|(i, value)| {
                let count = value.as_f64().unwrap_or_default();
                let height = if peak > 0 {
                    100. * count / f64::from(peak)
                } else {
                    0.
                };
                (
                    height,
                    format!(
                        "{} · {count} hits",
                        formatted(start + i as f64 * width, symbol)
                    ),
                )
            })
            .collect::<Vec<_>>();
        json!({"bars":bars,"count":index(&data,"count"),"peak":peak,"width":fmt("width"),
            "min":fmt("min"),"max":fmt("max"),"mean":fmt("mean"),"deviation":fmt("deviation")})
    });
    json!({"view":"AnalysisHistogram","snapshot":{
        "horizontal":horizontal,"bins":index(&area,"bins"),"height":index(model,"height"),"histogram":result
    },"slots":{
        "source":source("Histogram source",channel,Some(traces),"histogram"),
        "left":entry("Left",number(&area,"left"),"s","left",&json!({"below":number(&area,"right")})),
        "right":entry("Right",number(&area,"right"),"s","right",&json!({"above":number(&area,"left")})),
        "low":entry("Bottom",number(&area,"low"),&label,"bottom",&json!({"below":number(&area,"high")})),
        "high":entry("Top",number(&area,"high"),&label,"ceiling",&json!({"above":number(&area,"low")}))
    }})
}

fn mask(model: &JsValue, traces: &Array, captured: bool) -> Value {
    let channel = index(model, "maskSource");
    let data = get(model, "mask");
    let running = get(&data, "running").is_truthy();
    let result=data.is_truthy().then(||json!({
        "running":running,"failure":get(&data,"failure").is_truthy(),
        "passed":index(&data,"passed"),"failed":index(&data,"failed"),
        "result":get(&data,"lastResult").as_string().unwrap_or_else(||"Waiting for next trace".into())
    }));
    json!({"view":"AnalysisMask","snapshot":{
        "build":captured&&traces.get(channel).is_truthy()&&!running,"stop":get(model,"stop").is_truthy(),
        "showFailure":get(model,"showFailure").is_truthy(),"mask":result
    },"slots":{
        "source":source("Mask source",channel,Some(traces),"mask"),
        "time":entry("Time tolerance",number(model,"seconds"),"s","seconds",&json!({"min":0})),
        "level":entry("Level tolerance",number(model,"margin"),&unit(traces,channel),"margin",&json!({"min":0}))
    }})
}

fn monitor(model: &JsValue, batch: &JsValue) -> Value {
    let dvm = get(model, "dvm");
    let counter = get(model, "counter");
    let gate = get(model, "gate");
    let voltage = monitor_voltage(batch, &dvm);
    let channel = index(&counter, "source");
    let digits = index(&counter, "digits");
    let precision = digits.saturating_sub(1) as usize;
    let mode = text(&counter, "mode");
    let count = number(&gate, "count");
    let period = number(&gate, "period");
    let result = if array(&array(&get(batch, "channels")).get(channel)).length() == 0 {
        "Waiting for samples".into()
    } else if mode == "total" {
        format!("{count} edges")
    } else if !get(&gate, "period").is_truthy() {
        "Waiting for full periods".into()
    } else if mode == "frequency" {
        units::quantity(period.recip(), "Hz", precision)
    } else {
        units::quantity(period, "s", precision)
    };
    let reading = if voltage.is_truthy() {
        formatted(number(&voltage, "value"), "V")
    } else {
        "Waiting for samples".into()
    };
    json!({"view":"AnalysisMonitor","snapshot":{
        "useDvm":get(model,"useDvm").is_truthy(),"useCounter":get(model,"useCounter").is_truthy(),
        "voltage":text(&dvm,"mode"),"limits":text(&dvm,"limits"),"mode":mode,"edge":text(&counter,"edge"),
        "digits":digits,"reading":reading,"alert":get(&voltage,"alert").is_truthy(),"result":result,
        "duration":formatted(monitor_gate_seconds(f64::from(digits)),"s"),"count":count
    },"slots":{
        "dvm":source("DVM source",index(&dvm,"source"),None,"dvm"),
        "low":entry("Lower limit",number(&dvm,"low"),"V","low",&json!({"below":number(&dvm,"high")})),
        "high":entry("Upper limit",number(&dvm,"high"),"V","high",&json!({"above":number(&dvm,"low")})),
        "counter":source("Counter source",channel,None,"counter"),
        "level":entry("Edge level",number(&counter,"level"),"V","edge",&json!({}))
    }})
}

fn search(model: &JsValue, traces: &Array, input: &JsValue) -> Value {
    let scope = get(input, "scope");
    let stopped = get(&scope, "mode") == "stop";
    let replay = get(&get(&scope, "frames"), "selected").as_f64().is_some();
    let trigger = get(&get(input, "settings"), "trigger");
    let query = get(model, "search");
    let pulse = get(&query, "pulse");
    let channel = index(&query, "source");
    let trace = traces.get(channel);
    let step = get(&trace, "step").as_f64().unwrap_or(1e-12);
    let matches = if stopped {
        scope_find(&trace, &query)
    } else {
        Array::new()
    };
    let selected = matches.length().min(index(model, "hit").saturating_add(1));
    let hit = selected.checked_sub(1).map(|i| {
        let item = matches.get(i);
        let width = get(&item, "width")
            .as_f64()
            .map_or_else(String::new, |v| format!(" · Width {}", formatted(v, "s")));
        format!(
            "{} {}{width}",
            arrow(&text(&item, "edge")),
            formatted(number(&item, "seconds"), "s")
        )
    });
    let invalid = pulse.is_truthy() && !scope_valid_timing(&pulse, step);
    json!({"view":"AnalysisSearch","snapshot":{
        "slope":text(&query,"slope"),"filter":get(&pulse,"test").as_string(),
        "stopped":stopped,"captured":trace.is_truthy(),"replay":replay,"math":channel>=4,
        "invalid":invalid.then(||formatted(step,"s")),"count":matches.length(),"selected":selected,
        "canImport":scope_from_trigger(&trigger,pulse.is_truthy()).is_truthy(),
        "canExport":stopped&&!replay&&scope_to_trigger(&query,&trigger,step).is_truthy(),"hit":hit
    },"slots":{
        "source":source("Search source",channel,Some(traces),"search"),
        "level":entry("Search level",number(&query,"level"),&unit(traces,channel),"level",&json!({})),
        "min":get(&pulse,"lower").as_f64().map(|value|entry("Min width",value,"s","min",&json!({}))),
        "max":get(&pulse,"upper").as_f64().map(|value|entry("Max width",value,"s","max",&json!({})))
    }})
}

#[wasm_bindgen]
pub fn scope_analysis_panel(
    model: &JsValue,
    input: &JsValue,
    traces: &Array,
    rows: &Array,
    names: &JsValue,
    stamp: Option<f64>,
) -> String {
    match text(model, "tool").as_str() {
        "Track cursors" => tracking(model, traces),
        "DVM & counter" => monitor(model, &get(&get(input, "scope"), "monitor")),
        "Histogram" => histogram(model, traces),
        "Mask test" => mask(model, traces, stamp.is_some()),
        "Search" => search(model, traces, input),
        _ => measurements(model, traces, rows, get(input, "zoom").is_truthy(), names),
    }
    .to_string()
}
