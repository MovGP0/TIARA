use super::Channel;
use crate::instruments::digital::{commit_on_enter, input_element};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

crate::instrument_view!(LogicTiming, Snapshot, Action, render);

const INKS: [&str; 2] = ["#ffa663", "#c5a2ff"];

#[derive(Deserialize)]
struct Snapshot {
    capture: Option<Capture>,
    channels: Vec<Channel>,
    cursors: Cursors,
    selected: usize,
    colors: [String; 3],
    heights: Vec<u8>,
    order: Vec<usize>,
    refs: [Option<Reference>; 2],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cursors {
    enabled: bool,
    time_div: [f64; 2],
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_field_names,
    reason = "The capture wire format names every time in picoseconds"
)]
struct Window {
    start_ps: f64,
    end_ps: f64,
    trigger_ps: Option<f64>,
}

impl Window {
    const fn anchor(self) -> f64 {
        if let Some(ps) = self.trigger_ps {
            ps
        } else {
            self.start_ps
        }
    }
    const fn span(self) -> f64 {
        self.end_ps - self.start_ps
    }
}

#[derive(Deserialize)]
struct Capture {
    #[serde(flatten)]
    window: Window,
    channels: Vec<Vec<Transition>>,
    buses: Vec<Bus>,
}

#[derive(Deserialize)]
struct Bus {
    group: usize,
    words: Vec<Word>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Word {
    at_ps: f64,
    bits: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reference {
    #[serde(flatten)]
    window: Window,
    label: String,
    samples: Vec<Transition>,
    lane: usize,
    visible: bool,
    shift_ns: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transition {
    at_ps: f64,
    level: Level,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum Level {
    High,
    Low,
    DontCare,
    HighImpedance,
}

impl Level {
    const fn text(self) -> &'static str {
        match self {
            Self::High => "1",
            Self::Low => "0",
            Self::DontCare => "X",
            Self::HighImpedance => "Z",
        }
    }
    const fn y(self) -> u8 {
        match self {
            Self::High => 4,
            Self::Low => 22,
            Self::DontCare | Self::HighImpedance => 13,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Overlay {
    Lane(usize),
    Visible(bool),
    ShiftNs(f64),
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The event bridge requires explicit command suffixes"
)]
enum Action {
    SelectCommand { lane: usize },
    OrderCommand { order: Vec<usize> },
    HeightCommand { height: u8 },
    ColorCommand { index: usize, color: String },
    SaveCommand { slot: usize },
    RemoveCommand { slot: usize },
    OverlayCommand { slot: usize, patch: Overlay },
}

fn trace(
    samples: &[Transition],
    record: Window,
    view: Window,
    colors: &[String; 3],
    overlay: Option<(&str, f64)>,
) -> Element {
    let (ink, shift) = overlay.map_or((None, 0.0), |(color, offset)| (Some(color), offset));
    let offset = view.anchor() - record.anchor() + shift;
    let x = |ps: f64| ((ps - view.start_ps + offset) * 1000.0 / view.span().max(1.0)).round();
    let [mut high, mut low, mut edge, mut unknown, mut high_z] =
        std::array::from_fn(|_| String::new());
    let mut previous = None;
    for (index, sample) in samples.iter().enumerate() {
        let start = x(sample.at_ps);
        let end = x(samples
            .get(index + 1)
            .map_or(record.end_ps, |next| next.at_ps));
        let y = sample.level.y();
        if let Some(prior) = previous
            && prior != y
        {
            let _ = write!(edge, "M{start} {prior}V{y}");
        }
        previous = Some(y);
        if end > start || matches!(sample.level, Level::DontCare | Level::HighImpedance) {
            let path = match sample.level {
                Level::High => &mut high,
                Level::Low => &mut low,
                Level::DontCare => &mut unknown,
                Level::HighImpedance => &mut high_z,
            };
            let _ = write!(path, "M{start} {y}H{}", end.max(start + 1.0));
        }
    }
    rsx! {
        g { stroke: ink, stroke_dasharray: ink.map(|_| "6 3"), transform: ink.map(|_| "translate(0 -2)"),
            path { d: high, stroke: ink.unwrap_or(&colors[0]) }
            path { d: low, stroke: ink.unwrap_or(&colors[1]) }
            path { d: edge, stroke: ink.unwrap_or(&colors[2]) }
            path { d: unknown, stroke: ink.unwrap_or("#fb958c"), stroke_width: "5" }
            path { d: high_z, stroke: ink.unwrap_or("#edb7ff"), stroke_dasharray: "2 3" }
        }
    }
}

impl Snapshot {
    fn values<'a>(&self, at: impl Fn(f64) -> Option<&'a str>) -> String {
        let Some(capture) = &self.capture else {
            return "—".into();
        };
        let window = capture.window;
        if !self.cursors.enabled {
            return at(window.end_ps).unwrap_or("—").into();
        }
        self.cursors
            .time_div
            .map(|div| at(window.start_ps + (div + 5.0) * window.span() / 10.0).unwrap_or("—"))
            .join(" / ")
    }

    fn row(&self, lane: usize, send: Callback<Action>) -> Element {
        let name = self.channels[lane].name(lane);
        let samples = self
            .capture
            .as_ref()
            .and_then(|capture| capture.channels.get(lane))
            .map_or(&[][..], Vec::as_slice);
        let values = self.values(|ps| {
            samples
                .iter()
                .rev()
                .find(|sample| sample.at_ps <= ps)
                .map(|item| item.level.text())
        });
        let overlays: Vec<_> = self
            .refs
            .iter()
            .enumerate()
            .filter_map(|(slot, r)| {
                r.as_ref()
                    .filter(|r| r.visible && r.lane == lane)
                    .map(|r| (slot, r))
            })
            .collect();
        let view = self
            .capture
            .as_ref()
            .map(|capture| capture.window)
            .or_else(|| overlays.first().map(|(_, r)| r.window));
        let height = self.heights[lane];
        rsx! {
            button { key: "{lane}", r#type: "button", aria_pressed: (lane == self.selected).to_string(),
                height: "{height}px", onclick: move |_| send.call(Action::SelectCommand {lane}),
                b { title: "D{lane} · {name}", "{name}" }
                span { "{values}" }
                if let Some(window) = view.filter(|_| !samples.is_empty() || !overlays.is_empty()) {
                    svg { view_box: "0 0 1000 26", preserve_aspect_ratio: "none", "aria-hidden": "true",
                        if self.capture.is_some() { {trace(samples,window,window,&self.colors,None)} }
                        for (slot,reference) in overlays {
                            {trace(&reference.samples,reference.window,window,&self.colors,Some((INKS[slot],reference.shift_ns * 1000.0)))}
                        }
                    }
                }
            }
        }
    }
}

fn render(view: &Snapshot, send: Callback<Action>) -> Element {
    let enabled: Vec<_> = view
        .order
        .iter()
        .copied()
        .filter(|i| view.channels[*i].enabled)
        .collect();
    let window = view.capture.as_ref().map(|capture| capture.window);
    let save = enabled.contains(&view.selected)
        && view
            .capture
            .as_ref()
            .and_then(|c| c.channels.get(view.selected))
            .is_some_and(|samples| !samples.is_empty());
    rsx! {
        div { class: "timing",
            div { class: "timing-traces",
                for lane in enabled.iter().copied() { {view.row(lane, send)} }
                div { class: "timing-grid",
                    if let Some(position) = window.and_then(|w| w.trigger_ps.map(|ps| (ps - w.start_ps) * 100.0 / w.span())) {
                        i { class: "logic-trigger", left: "{position}%", "T" }
                    }
                    if view.cursors.enabled {
                        for (letter, div) in ["A", "B"].into_iter().zip(view.cursors.time_div) {
                            i { class: "logic-marker", left: format!("{}%",(div+5.0)*10.0), "{letter}" }
                        }
                    }
                }
            }
            if let Some(capture) = &view.capture {
                for bus in &capture.buses {
                    div { class: "logic-bus", "Bus {bus.group} · "
                        {view.values(|ps| bus.words.iter().rev().find(|word| word.at_ps <= ps).map(|word| word.bits.as_str()))}
                    }
                }
            }
            small { "Values at " if view.cursors.enabled { "A / B" } else { "end" } " · " b { "X unknown" } " · " em { "Z high impedance" } }
            {layout(view, &enabled, send)}
            details { class: "logic-display",
                summary { "Reference traces · aligned at trigger or start" }
                for slot in 0..2 { {reference(view,slot,save,send)} }
            }
        }
    }
}

fn layout(view: &Snapshot, enabled: &[usize], send: Callback<Action>) -> Element {
    let adjacent = |delta| {
        let current = enabled.iter().position(|lane| *lane == view.selected)?;
        let other = *enabled.get(current.checked_add_signed(delta)?)?;
        let mut order = view.order.clone();
        let first = order.iter().position(|lane| *lane == view.selected)?;
        let second = order.iter().position(|lane| *lane == other)?;
        order.swap(first, second);
        Some(order)
    };
    let up = adjacent(-1);
    let down = adjacent(1);
    let length = view.channels.len();
    let height = view.heights[view.selected];
    rsx! {
        details { class: "logic-display",
            summary { "Trace layout · D{view.selected}" }
            div {
                button { r#type: "button", onclick: move |_| send.call(Action::OrderCommand {order: (0..length).collect()}), "Ascending" }
                button { r#type: "button", onclick: move |_| send.call(Action::OrderCommand {order: (0..length).rev().collect()}), "Descending" }
                button { r#type: "button", disabled: up.is_none(), onclick: move |_| {
                    if let Some(order) = &up { send.call(Action::OrderCommand {order:order.clone()}); }
                }, "Move up" }
                button { r#type: "button", disabled: down.is_none(), onclick: move |_| {
                    if let Some(order) = &down { send.call(Action::OrderCommand {order:order.clone()}); }
                }, "Move down" }
                label { "Trace height"
                    select { value: "{height}", onchange: move |event| {
                        if let Ok(height) = event.value().parse() { send.call(Action::HeightCommand {height}); }
                    },
                        option { value: "18", "Compact" } option { value: "26", "Normal" } option { value: "44", "Large" }
                    }
                }
                for (index,label) in ["high","low","edge"].into_iter().enumerate() {
                    label { "{label}"
                        input { r#type: "color", value: "{view.colors[index]}",
                            onchange: move |event| send.call(Action::ColorCommand {index, color: event.value()}) }
                    }
                }
            }
        }
    }
}

fn reference(view: &Snapshot, slot: usize, save: bool, send: Callback<Action>) -> Element {
    let item = view.refs[slot].as_ref();
    let n = slot + 1;
    let name = item.map_or("Empty", |r| r.label.as_str());
    let ink = INKS[slot];
    let update = move |patch| send.call(Action::OverlayCommand { slot, patch });
    rsx! {
        div { role: "group", aria_label: "Reference {n}",
            strong { color: ink, "R{n} · {name}" }
            button { r#type: "button", disabled: !save, onclick: move |_| send.call(Action::SaveCommand {slot}),
                if item.is_some() { "Replace" } else { "Save" } " D{view.selected}"
            }
            if let Some(r) = item {
                label { input { r#type: "checkbox", checked: r.visible, onchange: move |event| update(Overlay::Visible(event.checked())) } " Show" }
                label { "Overlay on"
                    select { value: "{r.lane}", onchange: move |event| {
                        if let Ok(lane) = event.value().parse() { update(Overlay::Lane(lane)); }
                    },
                        for i in view.order.iter().copied() {
                            option { value: "{i}", selected: i == r.lane, disabled: !view.channels[i].enabled, "D{i}" if !view.channels[i].enabled { " · Off" } }
                        }
                    }
                }
                label { "Shift (ns)"
                    for shift in [r.shift_ns] {
                        input { key: "{shift}", r#type: "number", step: "any", initial_value: "{shift}",
                            onkeydown: move |event| commit_on_enter(&event),
                            onblur: move |event| {
                                let Some(input) = input_element(&event) else { return };
                                let next = input.value_as_number();
                                if (next * 1000.0).is_finite() { update(Overlay::ShiftNs(next)); }
                                else { input.set_value(&shift.to_string()); }
                            }
                        }
                    }
                }
                button { r#type: "button", onclick: move |_| send.call(Action::RemoveCommand {slot}), "Remove" }
            }
        }
    }
}
