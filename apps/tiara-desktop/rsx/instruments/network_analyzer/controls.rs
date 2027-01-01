use super::{choice, key, number, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Bands {
    #[serde(flatten)]
    span: Band,
    segments: Option<Vec<Band>>,
}
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Band {
    enabled: bool,
    start_hz: f64,
    stop_hz: f64,
    points: f64,
}
#[derive(Serialize)]
struct BandCommand {
    segments: Vec<Band>,
}

#[derive(Clone)]
enum BandEdit {
    Add,
    Remove(usize),
    Apply,
    Single,
    Enable(usize, bool),
    Start(usize, f64),
    Stop(usize, f64),
    Points(usize, f64),
}
fn band_summary(rows: &[Band]) -> (f64, bool) {
    let count: f64 = rows
        .iter()
        .filter(|row| row.enabled)
        .map(|row| row.points)
        .sum();
    let invalid = rows.iter().enumerate().any(|(i, row)| {
        let previous = if i == 0 { 0. } else { rows[i - 1].stop_hz };
        row.start_hz <= previous
            || row.stop_hz <= row.start_hz
            || row.stop_hz > 4.5e9
            || row.points.fract() != 0.
            || !(2.0..=1601.0).contains(&row.points)
    });
    (count, invalid)
}

fn bands(s: &Bands, apply: Callback<BandCommand>) -> Element {
    use BandEdit::{Add, Apply, Enable, Points, Remove, Single, Start, Stop};
    let span = s.span;
    let configured = s.segments.as_ref().filter(|v| !v.is_empty());
    let mut draft = use_signal(|| configured.cloned().unwrap_or_else(|| vec![span]));
    let send = use_callback(move |edit: BandEdit| match edit {
        Apply => apply.call(BandCommand {
            segments: draft.peek().clone(),
        }),
        Single => apply.call(BandCommand { segments: vec![] }),
        Add => {
            let next = draft.peek().last().map_or(span, |last| Band {
                enabled: true,
                start_hz: last.stop_hz * 1.1,
                stop_hz: (last.stop_hz * 2.).min(4.5e9),
                points: last.points,
            });
            draft.write().push(next);
        }
        Remove(i) => {
            draft.write().remove(i);
        }
        Enable(i, v) => draft.write()[i].enabled = v,
        Start(i, v) => draft.write()[i].start_hz = v,
        Stop(i, v) => draft.write()[i].stop_hz = v,
        Points(i, v) => draft.write()[i].points = v,
    });
    let rows = draft.read();
    let length = rows.len();
    let (count, invalid) = band_summary(&rows);
    rsx! {
        div { class: "network-rows",
            for (i, row) in rows.iter().enumerate() {
                div { role: "group", "aria-label": format!("Segment {}", i + 1),
                    div { class: "bench-pair",
                        label {
                            input {
                                r#type: "checkbox",
                                checked: row.enabled,
                                onchange: move |e| send.call(Enable(i, e.checked())),
                            }
                            " Band {i+1}"
                        }
                        {key("Remove", None, false, send, Remove(i))}
                        {
                            number(
                                "Start Hz",
                                row.start_hz,
                                None,
                                false,
                                false,
                                move |v| send.call(Start(i, v)),
                            )
                        }
                        {
                            number(
                                "Stop Hz",
                                row.stop_hz,
                                None,
                                false,
                                false,
                                move |v| send.call(Stop(i, v)),
                            )
                        }
                    }
                    {
                        number(
                            "Points",
                            row.points,
                            None,
                            false,
                            false,
                            move |v| send.call(Points(i, v)),
                        )
                    }
                }
            }
        }
        small { "{length} / 32 bands · {count} / 1601 points" }
        if invalid {
            small { role: "alert", "Use ordered, separate bands up to 4.5 GHz with 2–1601 points each." }
        }
        div { class: "bench-pair",
            {key("Add band", None, length >= 32, send, Add)}
            {
                key(
                    "Apply bands",
                    None,
                    invalid || count <= 0. || count > 1601.,
                    send,
                    Apply,
                )
            }
        }
        {key("Use single span", None, configured.is_none(), send, Single)}
    }
}
crate::instrument_view!(NetworkBands, Bands, BandCommand, bands);

#[derive(Deserialize)]
struct Calibration {
    fixture: bool,
    parameter: String,
    active: Option<String>,
    standards: [Vec<String>; 2],
}
#[derive(Clone, Serialize)]
enum CalibrationCommand {
    Fixture,
    Collect(usize, &'static str),
    Apply(Option<&'static str>),
}
fn calibration(s: &Calibration, send: Callback<CalibrationCommand>) -> Element {
    use CalibrationCommand::{Apply, Collect, Fixture};
    let transfer = s.parameter == "transfer";
    rsx! {
        {key("Simulate fixture", Some(s.fixture), transfer, send, Fixture)}
        if transfer {
            small { "Select an S-parameter for calibration." }
        } else {
            small { "Matched receiver with source mismatch, leakage, directivity and tracking errors." }
            div { class: "bench-pair",
                for (port, standards) in s.standards.iter().enumerate() {
                    div {
                        class: "network-kit",
                        role: "group",
                        "aria-label": format!("Standards port {}", port + 1),
                        b { "Port {port+1}" }
                        for (id, name) in [
                            ("open", "Open"),
                            ("short", "Short"),
                            ("load", "Load"),
                            ("through", if port == 0 { "Thru 1→2" } else { "Thru 2→1" }),
                        ]
                        {
                            {
                                key(
                                    name,
                                    Some(standards.iter().any(|v| v == id)),
                                    !s.fixture,
                                    send,
                                    Collect(port, id),
                                )
                            }
                        }
                    }
                }
            }
            div { class: "network-search",
                for (method, parameter) in [("osl1", "s11"), ("osl2", "s22"), ("solt", "")] {
                    {
                        let active = s.active.as_deref() == Some(method);
                        key(
                            &method.to_uppercase(),
                            Some(active),
                            !s.fixture || (!parameter.is_empty() && s.parameter != parameter),
                            send,
                            Apply((!active).then_some(method)),
                        )
                    }
                }
            }
            small {
                "Collect the standards, apply a correction and sweep again. Press an active correction to remove it."
            }
        }
    }
}
crate::instrument_view!(
    NetworkCalibration,
    Calibration,
    CalibrationCommand,
    calibration
);

#[derive(Deserialize)]
struct Processing {
    extensions: [Extension; 2],
    memory: bool,
    view: String,
    math: String,
    store: bool,
}
#[derive(Deserialize)]
struct Extension {
    enabled: bool,
    delay: f64,
    loss: f64,
}
#[derive(Clone, Serialize)]
enum TraceCommand {
    Store,
    Show(String),
    Math(String),
    Enable(usize, bool),
    Delay(usize, f64),
    Loss(usize, f64),
}
fn trace(s: &Processing, send: Callback<TraceCommand>) -> Element {
    use TraceCommand::{Delay, Enable, Loss, Math, Show, Store};
    rsx! {
        {key("Store data in memory", None, !s.store, send, Store)}
        div { class: "bench-pair",
            {
                choice(
                    "Show trace",
                    &s.view,
                    &[("data", "Data"), ("memory", "Memory"), ("both", "Both")],
                    !s.memory,
                    false,
                    move |v| send.call(Show(v)),
                )
            }
            {
                choice(
                    "Data math",
                    &s.math,
                    &[
                        ("off", "Off"),
                        ("sum", "D + M"),
                        ("difference", "D − M"),
                        ("product", "D × M"),
                        ("ratio", "D / M"),
                    ],
                    !s.memory,
                    false,
                    move |v| send.call(Math(v)),
                )
            }
        }
        for (i, ext) in s.extensions.iter().enumerate() {
            div { role: "group", "aria-label": format!("Extension {}", i + 1),
                label {
                    input {
                        r#type: "checkbox",
                        checked: ext.enabled,
                        onchange: move |e| send.call(Enable(i, e.checked())),
                    }
                    "Extend port {i+1}"
                }
                div { class: "bench-pair",
                    {
                        number(
                            "Delay ns",
                            ext.delay,
                            Some((-1e9, 1e9)),
                            false,
                            false,
                            move |v| send.call(Delay(i, v)),
                        )
                    }
                    {
                        number(
                            "Loss dB",
                            ext.loss,
                            Some((-300., 300.)),
                            false,
                            false,
                            move |v| send.call(Loss(i, v)),
                        )
                    }
                }
            }
        }
        small { "Positive values remove delay and loss. A reflection crosses its port twice." }
    }
}
crate::instrument_view!(NetworkTraceControls, Processing, TraceCommand, trace);

#[derive(Deserialize)]
struct Markers {
    marker: String,
    reference: String,
    mode: String,
    available: bool,
    trace: bool,
    start: f64,
    stop: f64,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Query {
    direction: &'static str,
    start_hz: f64,
    stop_hz: f64,
    target_db: Option<f64>,
    tracking: bool,
    slope: String,
}
#[derive(Clone, Serialize)]
enum MarkerCommand {
    Select(String),
    Reference(Option<usize>),
    Fix(bool),
    Find(Query),
}
#[derive(Clone)]
enum MarkerEdit {
    Select(String),
    Reference(String),
    Fix(bool),
    From(f64),
    To(f64),
    Search(String),
    Track(bool),
    Target(f64),
    Slope(String),
    Find(&'static str),
}
fn markers(s: &Markers, dispatch: Callback<MarkerCommand>) -> Element {
    use MarkerEdit::{Find, Fix, From, Reference, Search, Select, Slope, Target, To, Track};
    let mut query = use_signal(|| Query {
        start_hz: s.start,
        stop_hz: s.stop,
        slope: "either".into(),
        direction: "all",
        target_db: None,
        tracking: false,
    });
    let send = use_callback(move |edit: MarkerEdit| match edit {
        Select(id) => dispatch.call(MarkerCommand::Select(id)),
        Reference(id) => dispatch.call(MarkerCommand::Reference(id.parse().ok())),
        Fix(fixed) => dispatch.call(MarkerCommand::Fix(fixed)),
        Find(direction) => dispatch.call(MarkerCommand::Find(Query {
            direction,
            ..query.peek().clone()
        })),
        From(v) => query.write().start_hz = v,
        To(v) => query.write().stop_hz = v,
        Search(kind) => query.write().target_db = (kind == "target").then_some(-3.),
        Track(v) => query.write().tracking = v,
        Target(v) => query.write().target_db = Some(v),
        Slope(v) => query.write().slope = v,
    });
    let q = query.read();
    let fixed = s.mode == "fixed";
    let tracking = s.mode == "tracking";
    rsx! {
        div { class: "bench-pair",
            {
                choice(
                    "Active",
                    &s.marker,
                    &[("0", "M1"), ("1", "M2")],
                    false,
                    false,
                    move |v| send.call(Select(v)),
                )
            }
            {
                choice(
                    "Delta ref",
                    &s.reference,
                    &[("", "Off"), ("0", "M1"), ("1", "M2")],
                    false,
                    false,
                    move |v| send.call(Reference(v)),
                )
            }
        }
        {slot("dial")}
        div { class: "bench-pair",
            {key("Fixed", Some(fixed), !s.available, send, Fix(!fixed))}
            {key("Stop track", Some(tracking), !tracking, send, Fix(false))}
            {number("From Hz", q.start_hz, None, false, false, move |v| send.call(From(v)))}
            {number("To Hz", q.stop_hz, None, false, false, move |v| send.call(To(v)))}
            {
                choice(
                    "Search",
                    if q.target_db.is_none() { "peak" } else { "target" },
                    &[("peak", "Peak dB"), ("target", "Target dB")],
                    false,
                    false,
                    move |v| send.call(Search(v)),
                )
            }
            label {
                input {
                    r#type: "checkbox",
                    checked: q.tracking,
                    onchange: move |e| send.call(Track(e.checked())),
                }
                " Track"
            }
            if let Some(target) = q.target_db {
                {number("Target dB", target, None, false, false, move |v| send.call(Target(v)))}
                {
                    choice(
                        "Slope",
                        &q.slope,
                        &[("either", "Either"), ("rising", "Rising"), ("falling", "Falling")],
                        false,
                        false,
                        move |v| send.call(Slope(v)),
                    )
                }
            }
        }
        div { class: "network-search",
            for (id, name) in [("left", "Left"), ("all", "Find"), ("right", "Right")] {
                {key(name, None, !s.trace, send, Find(id))}
            }
        }
    }
}
crate::instrument_view!(NetworkMarkers, Markers, MarkerCommand, markers);
