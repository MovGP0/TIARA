use super::super::{
    model::{Boundary, Mask, Measure},
    plot::hz,
};
use super::{HostCommand, Input, SendCommand, controls, dial, linear, logarithmic};
use dioxus::prelude::*;
use serde_json::json;

pub(super) fn fields(input: &Input, tab: &str, send: Callback<HostCommand>) -> Element {
    let Some(panel) = input.panel.as_ref() else {
        return rsx! {};
    };
    let settings = &panel.settings;
    if tab == "Measure" {
        let identity = serde_json::to_string(&panel.measure).unwrap_or_default();
        return rsx! {
            MeasureEditor {
                key: "{identity}",
                id: input.id.clone(),
                active: panel.measure,
                tracking: settings.tracking,
                center: settings.center(),
                span: settings.stop_hz-settings.start_hz,
                send,
            }
        };
    }
    let Some(mask) = &panel.mask else {
        return rsx! {};
    };
    let identity = serde_json::to_string(mask).unwrap_or_default();
    rsx! {
        LimitEditor {
            key: "{identity}",
            mask: mask.clone(),
            unit: input.unit(),
            send,
        }
    }
}

#[derive(Clone)]
struct Draft {
    kind: String,
    width: f64,
    adjacent: f64,
    spacing: f64,
    percent: f64,
}

impl Draft {
    fn new(active: Measure, span: f64) -> Self {
        let mut draft = Self {
            kind: "off".into(),
            width: span / 5.,
            adjacent: span / 5.,
            spacing: span / 4.,
            percent: 99.,
        };
        match active {
            Measure::Off => {}
            Measure::Channel { width_hz } => {
                draft.kind = "channel".into();
                draft.width = width_hz;
            }
            Measure::Adjacent {
                width_hz,
                adjacent_hz,
                spacing_hz,
            } => {
                draft.kind = "adjacent".into();
                draft.width = width_hz;
                draft.adjacent = adjacent_hz;
                draft.spacing = spacing_hz;
            }
            Measure::Occupied { percent } => {
                draft.kind = "occupied".into();
                draft.percent = percent;
            }
        }
        draft
    }

    fn result(&self) -> Measure {
        match self.kind.as_str() {
            "channel" => Measure::Channel {
                width_hz: self.width,
            },
            "adjacent" => Measure::Adjacent {
                width_hz: self.width,
                adjacent_hz: self.adjacent,
                spacing_hz: self.spacing,
            },
            "occupied" => Measure::Occupied {
                percent: self.percent,
            },
            _ => Measure::Off,
        }
    }
}

#[component]
fn MeasureEditor(
    id: String,
    active: Measure,
    tracking: bool,
    center: f64,
    span: f64,
    send: Callback<HostCommand>,
) -> Element {
    let mut draft = use_signal(|| Draft::new(active, span));
    let action = use_callback(move |event| match event {
        controls::MeasureCommand::Kind(kind) => draft.write().kind = kind,
        controls::MeasureCommand::Apply => {
            send.call(SendCommand(json!({"measure":draft.read().result()})));
        }
    });
    let d = draft.read();
    let view = controls::Measurement {
        kind: d.kind.clone(),
        tracking,
        center: hz(center),
    };
    let width = |v| logarithmic(v, 1., 1.5e9);
    let fields = rsx! {
        if matches!(d.kind.as_str(),"channel"|"adjacent") {
            {dial(&id,"Channel width","Hz",width(d.width),move |v|draft.write().width=v)}
        }
        if d.kind=="adjacent" {
            {dial(&id,"Adjacent width","Hz",width(d.adjacent),move |v|draft.write().adjacent=v)}
            {dial(&id,"Channel spacing","Hz",width(d.spacing),move |v|draft.write().spacing=v)}
        }
        if d.kind=="occupied" {
            {dial(&id,"Occupied power (%)","",linear(d.percent,1.,99.99,1.,0.01),move |v|draft.write().percent=v)}
        }
    };
    controls::measure(&view, action, fields)
}

fn line(boundary: &Boundary) -> controls::Line {
    controls::Line {
        enabled: boundary.enabled,
        text: boundary
            .points
            .iter()
            .map(|[hz, level]| format!("{hz} {level}"))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn parse(line: &controls::Line) -> Option<Boundary> {
    let points = line
        .text
        .lines()
        .filter(|s| !s.trim().is_empty())
        .map(|row| {
            let mut pair = row.split_whitespace();
            let hz = pair.next()?.parse::<f64>().ok()?;
            let level = pair.next()?.parse::<f64>().ok()?;
            (pair.next().is_none() && hz.is_finite() && level.is_finite()).then_some([hz, level])
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Boundary {
        enabled: line.enabled,
        points,
    })
}

fn side_mut<'a>(draft: &'a mut controls::Mask, side: &str) -> &'a mut controls::Line {
    if side == "upper" {
        &mut draft.upper
    } else {
        &mut draft.lower
    }
}

#[component]
fn LimitEditor(mask: Mask, unit: &'static str, send: Callback<HostCommand>) -> Element {
    let mut draft = use_signal(|| controls::Mask {
        upper: line(&mask.upper),
        lower: line(&mask.lower),
        unit: unit.into(),
        error: String::new(),
    });
    let action = use_callback(move |event| {
        let mut d = draft.write();
        match event {
            controls::LimitCommand::Enable { side, value } => {
                side_mut(&mut d, side).enabled = value;
            }
            controls::LimitCommand::Edit { side, value } => side_mut(&mut d, side).text = value,
            controls::LimitCommand::Clear => send.call(SendCommand(json!("clearStatistics"))),
            controls::LimitCommand::Apply => {
                if let (Some(upper), Some(lower)) = (parse(&d.upper), parse(&d.lower)) {
                    d.error.clear();
                    send.call(SendCommand(json!({"mask":Mask{upper,lower}})));
                } else {
                    d.error = "Error: Enter frequency and level on each line.".into();
                }
            }
        }
    });
    let mut view = draft();
    view.unit = unit.into();
    controls::limits(&view, action)
}
