use super::{
    Axis, Mode, Recorder, Settings,
    guide::{Legend, RATIOS},
    projection::{Point, Trace},
};
use crate::instruments::rf_math::precision;
use dioxus::prelude::*;
use serde::Serialize;

#[derive(Serialize)]
pub(super) enum RecorderCommand {
    Change(Settings),
    Pause(bool),
    Clear,
    Export,
    Retry,
}

#[derive(Clone, Copy)]
pub(super) enum Adjustment {
    Rate,
    ScaleX,
    OffsetX,
    ScaleY,
    OffsetY,
    Cursor { horizontal: bool, index: usize },
}

#[derive(Clone)]
pub(super) enum Action {
    Record,
    Fit,
    Follow,
    Cursors,
    Guide,
    Clear,
    Export,
    Retry,
    Axis(Axis),
    Mode(Mode),
    Window(u16),
    Link(usize),
    Polar(&'static str),
    Ratio(String),
    Adjust(Adjustment, f64),
}

#[derive(Default)]
pub(super) struct Controls {
    pub linked: [bool; 2],
    pub polar: Vec<String>,
    pub guide: Option<Legend>,
    pub follow: bool,
}

impl Recorder {
    pub(super) fn displayed(&self, follow: bool) -> Trace {
        let mut graph = self.settings.trace;
        if self.time
            && follow
            && let Some(last) = self.points.last()
        {
            graph.x_offset = graph
                .x_offset
                .min(4.8_f64.mul_add(graph.x_per_div, -last.x));
        }
        graph
    }
}

fn limits(
    points: &[Point],
    sample: fn(&Point) -> f64,
    divisions: f64,
    fallback: f64,
) -> (f64, f64) {
    let (min, max) = points
        .iter()
        .map(sample)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), v| {
            (min.min(v), max.max(v))
        });
    let span = precision(max / divisions - min / divisions, 3);
    (-min.midpoint(max), if span > 0. { span } else { fallback })
}

impl Controls {
    fn adjust(&mut self, settings: &mut Settings, display: Trace, field: Adjustment, value: f64) {
        let trace = &mut settings.trace;
        match field {
            Adjustment::Rate => settings.sample_rate_hz = value,
            Adjustment::ScaleX => trace.x_per_div = value,
            Adjustment::OffsetX => {
                self.follow = false;
                trace.x_offset = value;
            }
            Adjustment::ScaleY => trace.y_per_div = value,
            Adjustment::OffsetY => trace.y_offset = value,
            Adjustment::Cursor { horizontal, index } => {
                let linked = settings.axis.signal() && self.linked[usize::from(!horizontal)];
                let positions = display.axis(horizontal).moved(index, value, linked);
                if horizontal {
                    trace.cursors.x_div = positions;
                } else {
                    trace.cursors.y_div = positions;
                }
            }
        }
    }

    fn apply(&mut self, view: &Recorder, action: Action) -> Option<RecorderCommand> {
        let mut settings = view.settings;
        let display = view.displayed(self.follow);
        let trace = &mut settings.trace;
        match action {
            Action::Record => return Some(RecorderCommand::Pause(view.recording())),
            Action::Clear => return Some(RecorderCommand::Clear),
            Action::Export => return Some(RecorderCommand::Export),
            Action::Retry => return Some(RecorderCommand::Retry),
            Action::Guide => {
                self.guide = self.guide.is_none().then(|| Legend::new(RATIOS[0].into()));
                return None;
            }
            Action::Ratio(ratio) => {
                self.guide = Some(Legend::new(ratio));
                return None;
            }
            Action::Link(i) => {
                self.linked[i] = !self.linked[i];
                return None;
            }
            Action::Polar(name) => {
                if let Some(i) = self.polar.iter().position(|v| v == name) {
                    self.polar.remove(i);
                } else {
                    self.polar.push(name.into());
                }
                return None;
            }
            Action::Follow => {
                self.follow = !self.follow;
                if self.follow {
                    return None;
                }
                trace.x_offset = display.x_offset;
            }
            Action::Fit => {
                if view.points.is_empty() {
                    return None;
                }
                self.follow = false;
                (trace.x_offset, trace.x_per_div) =
                    limits(&view.points, |point| point.x, 9., trace.x_per_div);
                (trace.y_offset, trace.y_per_div) =
                    limits(&view.points, |point| point.y, 7., trace.y_per_div);
            }
            Action::Axis(axis) => {
                settings.axis = axis;
                trace.x_per_div = if axis.signal() {
                    1.
                } else {
                    64. / settings.sample_rate_hz
                };
                trace.x_offset = if axis.signal() {
                    0.
                } else {
                    -4. * trace.x_per_div
                };
            }
            Action::Mode(mode) => settings.mode = mode,
            Action::Window(count) => settings.window = count,
            Action::Cursors => trace.cursors.enabled = !trace.cursors.enabled,
            Action::Adjust(field, value) => self.adjust(&mut settings, display, field, value),
        }
        Some(RecorderCommand::Change(settings))
    }
}

pub(super) fn use_controls(
    time: bool,
    send: Callback<RecorderCommand>,
) -> (Signal<Controls>, Callback<Action>) {
    let model = use_context::<Signal<Recorder>>();
    let mut controls = use_signal(|| Controls {
        follow: true,
        ..Controls::default()
    });
    use_effect(use_reactive((&time,), move |(timed,)| {
        controls.write().follow = timed;
    }));
    let dispatch = use_callback(move |action| {
        let command = controls.write().apply(&model.peek(), action);
        if let Some(command) = command {
            send.call(command);
        }
    });
    (controls, dispatch)
}
