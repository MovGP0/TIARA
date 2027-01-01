use super::{
    Control, NetworkCommand, Patch, Snapshot, choice, key,
    knobs::Knob,
    model::{Band, MarkerMode, MemoryView, Panel, Settings},
    number,
};
use dioxus::prelude::*;
use serde::Serialize;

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

#[component]
pub(super) fn Bands(apply: Callback<NetworkCommand>) -> Element {
    use BandEdit::{Add, Apply, Enable, Points, Remove, Single, Start, Stop};
    let source = use_context::<Signal<Snapshot>>();
    let snapshot = source.read();
    let span = snapshot.settings.span();
    let configured = &snapshot.settings.segments;
    let mut draft = use_signal(|| {
        if configured.is_empty() {
            vec![span]
        } else {
            configured.clone()
        }
    });
    let send = use_callback(move |edit: BandEdit| match edit {
        Apply => apply.call(NetworkCommand::Change(Patch::Segments(
            draft.peek().clone(),
        ))),
        Single => apply.call(NetworkCommand::Change(Patch::Segments(vec![]))),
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
        {key("Use single span", None, configured.is_empty(), send, Single)}
    }
}
#[derive(Clone, Serialize)]
enum CalibrationCommand {
    Fixture,
    Collect(usize, &'static str),
    Apply(Option<&'static str>),
}
pub(super) fn calibration(
    s: &Settings,
    panel: &Panel,
    dispatch: Callback<NetworkCommand>,
) -> Element {
    use CalibrationCommand::{Apply, Collect, Fixture};
    let fixture = s.fixture.unwrap_or(false);
    let send = Callback::new(move |command| {
        dispatch.call(match command {
            Fixture => NetworkCommand::Change(Patch::Fixture(!fixture)),
            Apply(method) => NetworkCommand::Control(Control::Apply(method)),
            Collect(port, standard) => NetworkCommand::Control(Control::Collect { port, standard }),
        });
    });
    let transfer = s.parameter == "transfer";
    rsx! {
        {key("Simulate fixture", Some(fixture), transfer, send, Fixture)}
        if transfer {
            small { "Select an S-parameter for calibration." }
        } else {
            small { "Matched receiver with source mismatch, leakage, directivity and tracking errors." }
            div { class: "bench-pair",
                for (port, standards) in panel.calibration.standards.iter().enumerate() {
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
                                    !fixture,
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
                        let active = panel.calibration.active.as_deref() == Some(method);
                        key(
                            &method.to_uppercase(),
                            Some(active),
                            !fixture || (!parameter.is_empty() && s.parameter != parameter),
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
#[derive(Clone, Serialize)]
enum TraceCommand {
    Store,
    Show(String),
    Math(String),
    Enable(usize, bool),
    Delay(usize, f64),
    Loss(usize, f64),
}
pub(super) fn trace(
    panel: &Panel,
    mut memory: Signal<MemoryView>,
    dispatch: Callback<NetworkCommand>,
) -> Element {
    use TraceCommand::{Delay, Enable, Loss, Math, Show, Store};
    let processing = panel.processing.as_ref();
    let math = processing.map_or("off", |p| p.math.as_str());
    let stored = processing.is_some_and(|p| p.memory.is_some());
    let store = panel.trace.is_some() && math == "off";
    let view = match (stored, memory()) {
        (true, MemoryView::Memory) => "memory",
        (true, MemoryView::Both) => "both",
        _ => "data",
    };
    let extensions = processing.map_or_else(Default::default, |p| p.extensions);
    let send = Callback::new(move |command| {
        let mut ports = extensions;
        match command {
            Show(id) => {
                return memory.set(match id.as_str() {
                    "memory" => MemoryView::Memory,
                    "both" => MemoryView::Both,
                    _ => MemoryView::Data,
                });
            }
            Store => return dispatch.call(NetworkCommand::Control(Control::StoreMemory)),
            Math(id) => return dispatch.call(NetworkCommand::Control(Control::TraceMath(id))),
            Enable(i, enabled) => ports[i].enabled = enabled,
            Delay(i, delay) => ports[i].delay_seconds = delay * 1e-9,
            Loss(i, loss) => ports[i].loss_db = loss,
        }
        dispatch.call(NetworkCommand::Control(Control::Extensions(ports)));
    });
    rsx! {
        {key("Store data in memory", None, !store, send, Store)}
        div { class: "bench-pair",
            {
                choice(
                    "Show trace",
                    view,
                    &[("data", "Data"), ("memory", "Memory"), ("both", "Both")],
                    !stored,
                    false,
                    move |v| send.call(Show(v)),
                )
            }
            {
                choice(
                    "Data math",
                    math,
                    &[
                        ("off", "Off"),
                        ("sum", "D + M"),
                        ("difference", "D − M"),
                        ("product", "D × M"),
                        ("ratio", "D / M"),
                    ],
                    !stored,
                    false,
                    move |v| send.call(Math(v)),
                )
            }
        }
        for (i, ext) in extensions.iter().enumerate() {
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
                            delay_ns(ext.delay_seconds),
                            Some((-1e9, 1e9)),
                            false,
                            false,
                            move |v| send.call(Delay(i, v)),
                        )
                    }
                    {
                        number(
                            "Loss dB",
                            ext.loss_db,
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
fn delay_ns(seconds: f64) -> f64 {
    let ns = seconds * 1e9;
    format!("{ns:.11e}").parse().unwrap_or(ns)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Query {
    direction: &'static str,
    start_hz: f64,
    stop_hz: f64,
    target_db: Option<f64>,
    tracking: bool,
    slope: String,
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
#[component]
pub(super) fn Markers(dispatch: Callback<NetworkCommand>) -> Element {
    use MarkerEdit::{Find, Fix, From, Reference, Search, Select, Slope, Target, To, Track};
    let source = use_context::<Signal<Snapshot>>();
    let snapshot = source.read();
    let s = &snapshot.settings;
    let span = s.bounds();
    let mut selection = use_signal(|| 0usize);
    let marker = selection();
    let mode = snapshot
        .panel
        .as_ref()
        .and_then(|panel| panel.markers.as_ref())
        .map(|m| &m[marker]);
    let trace = snapshot
        .panel
        .as_ref()
        .and_then(|panel| panel.trace.as_ref());
    let available = trace.is_some_and(|trace| trace.markers[marker].is_some());
    let mut query = use_signal(|| Query {
        start_hz: span.start_hz,
        stop_hz: span.stop_hz,
        slope: "either".into(),
        direction: "all",
        target_db: None,
        tracking: false,
    });
    let send = use_callback(move |edit: MarkerEdit| match edit {
        Select(id) => selection.set(usize::from(id == "1")),
        Reference(id) => dispatch.call(NetworkCommand::Change(Patch::ReferenceMarker(
            id.parse().ok(),
        ))),
        Fix(fixed) => dispatch.call(NetworkCommand::Control(Control::FixMarker {
            marker,
            fixed,
        })),
        Find(direction) => dispatch.call(NetworkCommand::Control(Control::SearchMarker {
            marker,
            search: Query {
                direction,
                ..query.peek().clone()
            },
        })),
        From(v) => query.write().start_hz = v,
        To(v) => query.write().stop_hz = v,
        Search(kind) => query.write().target_db = (kind == "target").then_some(-3.),
        Track(v) => query.write().tracking = v,
        Target(v) => query.write().target_db = Some(v),
        Slope(v) => query.write().slope = v,
    });
    let q = query.read();
    let fixed = matches!(mode, Some(MarkerMode::Fixed(_)));
    let tracking = matches!(mode, Some(MarkerMode::Tracking(_)));
    rsx! {
        div { class: "bench-pair",
            {
                choice(
                    "Active",
                    &marker.to_string(),
                    &[("0", "M1"), ("1", "M2")],
                    false,
                    false,
                    move |v| send.call(Select(v)),
                )
            }
            {
                choice(
                    "Delta ref",
                    &s.reference_marker.map_or_else(String::new, |index| index.to_string()),
                    &[("", "Off"), ("0", "M1"), ("1", "M2")],
                    false,
                    false,
                    move |v| send.call(Reference(v)),
                )
            }
        }
        {Knob::Marker(marker).render(&snapshot.id,s,dispatch)}
        div { class: "bench-pair",
            {key("Fixed", Some(fixed), !available, send, Fix(!fixed))}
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
                {key(name, None, trace.is_none(), send, Find(id))}
            }
        }
    }
}
