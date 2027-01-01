//! Check native output before publishing any rows. Read arrays directly so that
//! nonfinite numbers cannot be converted to null (a valid gap in some tables).
use super::{
    command::{Kind, NetlistCommand},
    field, flag, num,
};
use js_sys::Array;
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;

fn rows(value: &JsValue) -> Option<&Array> {
    value.dyn_ref::<Array>()
}
fn finite(value: &JsValue) -> bool {
    value.as_f64().is_some_and(f64::is_finite)
}

fn omissions(data: &JsValue, values: &Array) -> bool {
    let omitted = field(data, "omitted");
    if omitted.is_undefined() {
        return true;
    }
    let Some(times) = rows(&omitted) else {
        return false;
    };
    let mut previous = -1.0;
    let mut samples = values.iter().map(|row| num(&row, "0")).peekable();
    for time in times.iter() {
        let Some(time) = time.as_f64() else {
            return false;
        };
        if !time.is_finite() || time < 0.0 || time <= previous {
            return false;
        }
        while samples.peek().is_some_and(|sample| *sample < time) {
            samples.next();
        }
        if samples.peek().is_some_and(|sample| {
            sample.total_cmp(&time).is_eq() || (*sample == 0.0 && time == 0.0)
        }) {
            return false;
        }
        previous = time;
    }
    true
}

fn valid_name(name: &str) -> bool {
    name.len() >= 4 && (name.starts_with("V(") || name.starts_with("I(")) && name.ends_with(')')
}

fn headers(kind: Kind, names: &[String]) -> bool {
    if names.len() < 2 || names.iter().any(String::is_empty) {
        return false;
    }
    if kind == Kind::Noise {
        return names.len() >= 5;
    }
    if names.iter().collect::<BTreeSet<_>>().len() != names.len() {
        return false;
    }
    match kind {
        Kind::Transient => {
            names[0] == "time"
                && names[1..]
                    .iter()
                    .all(|name| valid_name(name.strip_prefix("Excitation ").unwrap_or(name)))
        }
        Kind::Temperature => {
            names[0] == "TEMP"
                && names[1..].iter().all(|name| {
                    name.rsplit_once(" [").map_or_else(
                        || valid_name(name),
                        |(node, suffix)| {
                            valid_name(node) && suffix.len() >= 2 && suffix.ends_with(']')
                        },
                    )
                })
        }
        Kind::AcTransfer => names[0] == "frequency" && names.len() % 2 == 1,
        _ => true,
    }
}

fn table(data: &JsValue, kind: Kind, settings: &JsValue) -> Option<(Vec<String>, Array)> {
    let columns = field(data, "columns");
    let names = rows(&columns)?
        .iter()
        .map(|item| item.as_string())
        .collect::<Option<Vec<_>>>()?;
    let values = field(data, "rows");
    let values = rows(&values)?;
    if !headers(kind, &names) || values.length() == 0 {
        return None;
    }
    if kind == Kind::Transient && !omissions(data, values) {
        return None;
    }
    if kind == Kind::Temperature && settings.is_object() {
        let points = field(settings, "points");
        let count = points
            .as_f64()
            .or_else(|| points.as_string()?.trim().parse().ok())?;
        if !count.total_cmp(&f64::from(values.length())).is_eq() {
            return None;
        }
    }
    let ordered = kind != Kind::DcTransfer && (kind != Kind::Temperature || settings.is_object());
    let mut previous = f64::NEG_INFINITY;
    for row in values.iter() {
        let cells = rows(&row)?;
        if cells.length() as usize != names.len() {
            return None;
        }
        let first = cells.get(0).as_f64()?;
        if ordered && first <= previous {
            return None;
        }
        previous = first;
        let valid = match kind {
            Kind::Noise => {
                first > 0.0
                    && cells.get(2).is_null() == (cells.get(4).as_f64() == Some(0.0))
                    && cells.iter().enumerate().all(|(i, value)| {
                        (i == 2 && value.is_null())
                            || value.as_f64().is_some_and(|v| v.is_finite() && v >= 0.0)
                    })
            }
            Kind::AcTransfer => {
                first > 0.0
                    && cells.iter().enumerate().all(|(i, value)| {
                        value
                            .as_f64()
                            .is_some_and(|v| v.is_finite() && (i % 2 == 0 || v >= 0.0))
                    })
            }
            _ => {
                (kind != Kind::Transient || first >= 0.0)
                    && (kind != Kind::Temperature || first > -273.15)
                    && cells.iter().all(|value| finite(&value))
            }
        };
        if !valid {
            return None;
        }
    }
    Some((names, values.clone()))
}

fn valid_plot(plot: &JsValue, names: &[String], length: u32) -> bool {
    let curves = field(plot, "curves");
    let Some(curves) = rows(&curves) else {
        return false;
    };
    ["title", "xLabel", "yLabel"]
        .iter()
        .all(|key| flag(plot, key))
        && curves.length() as usize == names.len() / 2
        && curves.iter().enumerate().all(|(index, curve)| {
            if field(&curve, "name") != names[index * 2 + 1].as_str() {
                return false;
            }
            let points = field(&curve, "points");
            rows(&points).is_some_and(|points| {
                points.length() == length
                    && points.iter().all(|point| {
                        point.is_null()
                            || rows(&point).is_some_and(|pair| {
                                pair.length() == 2 && pair.iter().all(|value| finite(&value))
                            })
                    })
            })
        })
}

fn frequency(data: &JsValue, reference: Option<&JsValue>) -> bool {
    let Some((names, values)) = table(data, Kind::AcTransfer, &JsValue::UNDEFINED) else {
        return false;
    };
    let prefix = if reference.is_some() { 'I' } else { 'V' };
    if !names[1..].as_chunks::<2>().0.iter().all(|[label, phase]| {
        valid_name(label) && label.starts_with(prefix) && phase.strip_prefix('P') == label.get(1..)
    }) {
        return false;
    }
    let plots = field(data, "plots");
    let Some(plots) = rows(&plots) else {
        return false;
    };
    if let Some(other) = reference {
        let voltage = Array::from(&field(other, "rows"));
        let charts = Array::from(&field(other, "plots"));
        if voltage.length() != values.length()
            || charts.length() != plots.length()
            || !values
                .iter()
                .zip(voltage.iter())
                .all(|(a, b)| field(&a, "0") == field(&b, "0"))
            || !plots
                .iter()
                .zip(charts.iter())
                .all(|(a, b)| field(&a, "title") == field(&b, "title"))
        {
            return false;
        }
    }
    plots
        .iter()
        .all(|plot| valid_plot(&plot, &names, values.length()))
}

fn sources(data: &JsValue) -> bool {
    let names = field(data, "sources");
    rows(&names).is_some_and(|names| {
        names.length() > 0
            && names.iter().all(|name| {
                name.as_string().is_some_and(|name| {
                    name.eq_ignore_ascii_case("TEMP")
                        || matches!(
                            name.as_bytes().first(),
                            Some(b'I' | b'i' | b'V' | b'v' | b'R' | b'r')
                        )
                })
            })
    })
}

pub(super) fn sweep(job: &NetlistCommand, data: &JsValue) -> bool {
    let settings = field(&job.command, "settings");
    let tag = field(data, "type");
    let defaults = !settings.is_truthy();
    match job.kind {
        Kind::Analyze => {
            let request = field(&job.command, "request");
            tag == field(&request, "family")
                && field(&field(data, "data"), "kind")
                    == field(&field(&request, "settings"), "kind")
        }
        Kind::Transient => {
            (tag == "transientSettings" && defaults)
                || (tag == "transientResults" && table(data, job.kind, &settings).is_some())
        }
        Kind::Temperature => {
            (tag == "temperatureSettings" && defaults)
                || (tag == "temperatureResults" && table(data, job.kind, &settings).is_some())
        }
        Kind::DcTransfer => {
            (tag == "settings" && defaults && sources(data))
                || (tag == "results" && table(data, job.kind, &settings).is_some())
        }
        Kind::Noise => {
            tag == "noiseResults"
                && flag(data, "probe")
                && flag(data, "source")
                && table(data, job.kind, &settings).is_some()
        }
        Kind::AcTransfer => {
            let voltage = field(data, "voltage");
            let current = field(data, "current");
            (tag == "acSettings" && defaults)
                || (tag == "acResults"
                    && frequency(&voltage, None)
                    && (!current.is_truthy() || frequency(&current, Some(&voltage))))
        }
        _ => false,
    }
}

pub(super) fn nodal(job: &NetlistCommand, ac: &JsValue, voltages: &JsValue) -> bool {
    let alternating = job.kind == Kind::AcNodalVoltages;
    if alternating {
        let hertz = num(ac, "hertz");
        if !ac.is_object()
            || field(ac, "input") != field(&job.command, "frequency")
            || !hertz.is_finite()
            || hertz <= 0.0
        {
            return false;
        }
    } else if !ac.is_undefined() {
        return false;
    }
    rows(voltages).is_some_and(|values| {
        values.length() > 0
            && values.iter().all(|row| {
                let volts = num(&row, "volts");
                let phase = field(&row, "phaseDegrees");
                flag(&row, "node")
                    && volts.is_finite()
                    && if alternating {
                        volts >= 0.0 && finite(&phase)
                    } else {
                        phase.is_undefined()
                    }
            })
    })
}
