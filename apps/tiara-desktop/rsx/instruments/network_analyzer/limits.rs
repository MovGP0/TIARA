use super::{Control, NetworkCommand, choice, key};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use crate::instruments::units::parse;

const AXES: &[(&str, &str)] = &[
    ("magnitude", "Magnitude"),
    ("phase", "Phase"),
    ("unwrapped", "Unwrapped"),
    ("delay", "Group delay"),
    ("swr", "SWR"),
];

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Segment<T> {
    pub(super) axis: String,
    pub(super) kind: String,
    pub(super) start_hz: T,
    pub(super) stop_hz: T,
    pub(super) start: T,
    pub(super) stop: T,
}
type Row = Segment<String>;

#[derive(Clone, Default, Deserialize, Serialize)]
pub(super) struct Limits {
    pub(super) segments: Vec<Segment<f64>>,
    pub(super) enabled: bool,
    pub(super) visible: bool,
}
#[derive(Deserialize)]
struct Snapshot {
    config: Limits,
    format: String,
    start: f64,
    stop: f64,
}
impl Snapshot {
    fn applies(&self, axis: &str) -> bool {
        self.format == axis || (self.format == "bode" && matches!(axis, "magnitude" | "phase"))
    }
}
impl Row {
    fn draft(s: &Segment<f64>) -> Self {
        Self {
            axis: s.axis.clone(),
            kind: s.kind.clone(),
            start_hz: s.start_hz.to_string(),
            stop_hz: s.stop_hz.to_string(),
            start: s.start.to_string(),
            stop: s.stop.to_string(),
        }
    }
    fn unit(&self) -> &'static str {
        match self.axis.as_str() {
            "phase" | "unwrapped" => "°",
            "magnitude" => "dB",
            "delay" => "s",
            _ => "",
        }
    }
    fn parsed(&self) -> Option<Segment<f64>> {
        // Bare numbers from saved tables retain all digits. Only quantities
        // with engineering prefixes need the shared unit parser's rounding.
        let number = |text: &str, unit: &str| {
            text.trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .or_else(|| parse(text, unit))
        };
        let start_hz = number(&self.start_hz, "Hz")?;
        let stop_hz = number(&self.stop_hz, "Hz")?;
        let start = number(&self.start, self.unit())?;
        let stop = number(&self.stop, self.unit())?;
        if start_hz <= 0.
            || stop_hz <= start_hz
            || stop_hz > 4.5e9
            || !(stop - start).is_finite()
            || self.axis == "phase" && start.abs().max(stop.abs()) > 180.
            || self.axis == "swr" && start.min(stop) < 1.
        {
            return None;
        }
        Some(Segment {
            axis: self.axis.clone(),
            kind: self.kind.clone(),
            start_hz,
            stop_hz,
            start,
            stop,
        })
    }
    fn edit(&mut self, field: Field, value: String) {
        *match field {
            Field::Axis => &mut self.axis,
            Field::Kind => &mut self.kind,
            Field::StartHz => &mut self.start_hz,
            Field::StopHz => &mut self.stop_hz,
            Field::Start => &mut self.start,
            Field::Stop => &mut self.stop,
        } = value;
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Command {
    Enable {
        value: bool,
    },
    Visible {
        value: bool,
    },
    Remove {
        index: usize,
    },
    Edit {
        index: usize,
        field: Field,
        value: String,
    },
    Add,
    Apply,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Field {
    Axis,
    Kind,
    StartHz,
    StopHz,
    Start,
    Stop,
}

#[component]
pub(super) fn LimitTable(send: Callback<NetworkCommand>) -> Element {
    let source = use_context::<Signal<super::Snapshot>>();
    let snapshot = source.read();
    let span = snapshot.settings.bounds();
    let config = snapshot
        .panel
        .as_ref()
        .and_then(|panel| panel.limits.as_ref())
        .map_or_else(Limits::default, |limits| limits.config.clone());
    let view = Snapshot {
        config,
        format: snapshot.settings.format.name().into(),
        start: span.start_hz,
        stop: span.stop_hz,
    };
    render(&view, send)
}

fn render(v: &Snapshot, submit: Callback<NetworkCommand>) -> Element {
    let original = v.config.segments.iter().map(Row::draft).collect::<Vec<_>>();
    let mut draft = use_signal(|| original.clone());
    let Some(&(axis, _)) = AXES.iter().find(|(axis, _)| v.applies(axis)) else {
        return rsx! {small {"Limit testing is off. Select a rectangular display to edit limits."}};
    };
    let rows = draft.read();
    let dirty = *rows != original;
    let active = rows.iter().any(|r| r.kind != "off" && v.applies(&r.axis));
    let (start, stop) = (v.start, v.stop);
    let (enabled, visible) = (v.config.enabled, v.config.visible);
    let send = Callback::new(move |cmd: Command| match cmd {
        Command::Add => {
            let value = if axis == "swr" { 2. } else { 0. };
            draft.write().push(Row::draft(&Segment {
                axis: axis.into(),
                kind: "upper".into(),
                start_hz: start,
                stop_hz: stop,
                start: value,
                stop: value,
            }));
        }
        Command::Remove { index } => {
            draft.write().remove(index);
        }
        Command::Edit {
            index,
            field,
            value,
        } => {
            draft.write()[index].edit(field, value);
        }
        Command::Enable { .. } | Command::Visible { .. } | Command::Apply => {
            let Some(segments) = draft
                .read()
                .iter()
                .map(Row::parsed)
                .collect::<Option<Vec<_>>>()
            else {
                return;
            };
            let enabled = if let Command::Enable { value } = cmd {
                value
            } else {
                enabled
            };
            let visible = if let Command::Visible { value } = cmd {
                value
            } else {
                visible
            };
            submit.call(NetworkCommand::Control(Control::NetworkLimits(Limits {
                segments,
                enabled: active && enabled,
                visible: active && visible,
            })));
        }
    });
    rsx! {
        {limit_toggles(&v.config, dirty, active, send)}
        div { class: "network-rows network-limit-rows",
            for (i, row) in rows.iter().enumerate() {
                {editor(i, row, v.applies(&row.axis), send)}
            }
        }
        div { class: "bench-pair",
            {key("Add limit", None, rows.len() >= 64, send, Command::Add)}
            {
                key(
                    "Apply limits",
                    None,
                    !dirty || rows.iter().any(|r| r.parsed().is_none()),
                    send,
                    Command::Apply,
                )
            }
        }
        small {
            if dirty {
                "Apply edits to update the test."
            } else if !active {
                "Add an upper or lower limit for this display."
            } else {
                "Upper and lower bounds include both endpoints. Red dots mark failed samples."
            }
        }
    }
}

fn limit_toggles(config: &Limits, dirty: bool, active: bool, send: Callback<Command>) -> Element {
    let (enabled, visible) = (config.enabled, config.visible);
    rsx! {
        div { class: "bench-pair",
            label {
                input {
                    r#type: "checkbox",
                    checked: enabled,
                    disabled: dirty || (!active && !enabled),
                    onchange: move |event| {
                        send
                            .call(Command::Enable {
                                value: event.checked(),
                            });
                    },
                }
                "Limit test"
            }
            label {
                input {
                    r#type: "checkbox",
                    checked: visible,
                    disabled: dirty || (!active && !visible),
                    onchange: move |event| {
                        send
                            .call(Command::Visible {
                                value: event.checked(),
                            });
                    },
                }
                "Show lines"
            }
        }
    }
}

fn editor(index: usize, r: &Row, active: bool, send: Callback<Command>) -> Element {
    let edit = move |field, value| {
        send.call(Command::Edit {
            index,
            field,
            value,
        });
    };
    let field = |name: &str, unit: &str, id: Field, value: &str| {
        rsx! {
            label {
                "{name}"
                if !unit.is_empty() {
                    " {unit}"
                }
                input {
                    r#type: "text",
                    value,
                    oninput: move |event| edit(id, event.value()),
                }
            }
        }
    };
    rsx! {
        div { role: "group", aria_label: "Limit {index+1}",
            div { class: "receiver-row",
                b {
                    "Limit {index+1}"
                    if !active {
                        " · Inactive"
                    }
                }
                {key("Remove", None, false, send, Command::Remove { index })}
            }
            div { class: "bench-pair",
                {choice("Response", &r.axis, AXES, false, false, move |v| edit(Field::Axis, v))}
                {
                    choice(
                        "Bound",
                        &r.kind,
                        &[("upper", "Upper"), ("lower", "Lower"), ("off", "Off")],
                        false,
                        false,
                        move |v| edit(Field::Kind, v),
                    )
                }
                {field("Start", "Hz", Field::StartHz, &r.start_hz)}
                {field("Stop", "Hz", Field::StopHz, &r.stop_hz)}
                {field("Start", r.unit(), Field::Start, &r.start)}
                {field("Stop", r.unit(), Field::Stop, &r.stop)}
            }
            if r.parsed().is_none() {
                small { role: "alert",
                    "Use increasing frequencies up to 4.5 GHz and finite limits."
                    if r.axis == "phase" {
                        " Phase range is ±180°."
                    }
                    if r.axis == "swr" {
                        " SWR must be at least one."
                    }
                }
            }
        }
    }
}
