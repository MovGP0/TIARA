//! Acquisition controls, recorded-frame playback and segment previews.
use super::fields::{choice, list, number};
use crate::instruments::controls::{commit_on_enter, input_element, key};
use crate::instruments::units::reading;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use wasm_bindgen::{JsCast, closure::Closure};

crate::instrument_view!(ScopeAcquisition, Acquisition, ScopeCommand, render);

// Keep optional settings absent when editing a different channel.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Channel {
    enabled: bool,
    volts_per_div: f64,
    offset_volts: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    coupling: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    loaded: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    probe_ratio: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bias: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    skew_ns: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inverted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bandwidth_limit: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum AcquisitionMode {
    Normal,
    Peak,
    Average,
    Segments,
    Roll,
}

impl AcquisitionMode {
    const ALL: [Self; 5] = [
        Self::Normal,
        Self::Peak,
        Self::Average,
        Self::Segments,
        Self::Roll,
    ];
    const fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Peak => "peak",
            Self::Average => "average",
            Self::Segments => "segments",
            Self::Roll => "roll",
        }
    }
    const fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Peak => "Peak detect",
            Self::Average => "Average",
            Self::Segments => "Segments",
            Self::Roll => "Roll",
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Settings {
    mode: AcquisitionMode,
    depth: u32,
    averages: u32,
    frame_limit: f64,
    timeout_seconds: f64,
    interval_seconds: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: AcquisitionMode::Normal,
            depth: 0,
            averages: 16,
            frame_limit: 16.0,
            interval_seconds: 0.0,
            timeout_seconds: 1.0,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScopeSettings {
    channels: Vec<Channel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    acquisition: Option<Settings>,
    seconds_per_div: f64,
    // Preserve the trigger, cursors and horizontal position verbatim.
    #[serde(flatten)]
    other: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Acquisition {
    settings: ScopeSettings,
    selected: u32,
    connected: bool,
    source_step_seconds: Option<f64>,
    step_seconds: Option<f64>,
    depth: u32,
    averaged: u32,
    frames: Option<Frames>,
}

// Wire representation matches the existing ScopeControl union.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum ScopeCommand {
    Settings(ScopeSettings),
    Stop,
    StopFrames,
    RecordFrames,
    ClearFrames,
    SelectFrame(u32),
    LiveFrame,
}

enum AcquisitionCommand {
    Label(String),
    Unit(String),
    Coupling(String),
    Loaded(bool),
    Probe(f64),
    Bias(f64),
    Skew(f64),
    Invert(bool),
    Bandwidth(bool),
    Mode(AcquisitionMode),
    Depth(u32),
    Averages(u32),
    Frames(f64),
    Timeout(f64),
    Interval(f64),
}

impl Acquisition {
    fn apply(&self, command: AcquisitionCommand) -> ScopeCommand {
        use AcquisitionCommand::{
            Averages, Bandwidth, Bias, Coupling, Depth, Frames, Interval, Invert, Label, Loaded,
            Mode, Probe, Skew, Timeout, Unit,
        };
        let mut settings = self.settings.clone();
        let channel = &mut settings.channels[self.selected as usize];
        match command {
            Label(value) => channel.label = Some(value),
            Unit(value) => channel.unit = Some(value),
            Coupling(value) => channel.coupling = Some(value),
            Loaded(value) => channel.loaded = Some(value),
            Probe(value) => channel.probe_ratio = Some(value),
            Bias(value) => channel.bias = Some(value),
            Skew(value) => channel.skew_ns = Some(value),
            Invert(value) => channel.inverted = Some(value),
            Bandwidth(value) => channel.bandwidth_limit = Some(value),
            Mode(value) => settings.acquisition.get_or_insert_default().mode = value,
            Depth(value) => settings.acquisition.get_or_insert_default().depth = value,
            Averages(value) => settings.acquisition.get_or_insert_default().averages = value,
            Frames(value) => settings.acquisition.get_or_insert_default().frame_limit = value,
            Timeout(value) => settings.acquisition.get_or_insert_default().timeout_seconds = value,
            Interval(value) => {
                settings
                    .acquisition
                    .get_or_insert_default()
                    .interval_seconds = value;
            }
        }
        ScopeCommand::Settings(settings)
    }
}

fn channel_inputs(v: &Channel, channel: u32, send: Callback<AcquisitionCommand>) -> Element {
    use AcquisitionCommand::{Bandwidth, Bias, Coupling, Invert, Label, Loaded, Probe, Skew, Unit};
    let unit = v.unit.as_deref().unwrap_or("V");
    let label = v.label.as_deref().unwrap_or_default();
    rsx! {
        div { class: "scope-pair",
            label {
                "Channel label"
                for id in [format!("{channel}:{label}")] {
                    input {
                        key: "{id}",
                        r#type: "text",
                        initial_value: label,
                        maxlength: "32",
                        placeholder: "CH{channel}",
                        onkeydown: move |e| commit_on_enter(&e),
                        onblur: move |e| {
                            if let Some(field) = input_element(&e) && field.value() != field.default_value()
                            {
                                send.call(Label(field.value()));
                            }
                        },
                    }
                }
            }
            {list("Unit", unit, &["V", "A", "W", "U"], move |v| send.call(Unit(v)))}
            {
                choice(
                    "Coupling",
                    v.coupling.as_deref().unwrap_or("dc"),
                    [("dc", "DC"), ("ac", "AC · 10 Hz"), ("ground", "Ground")],
                    move |v| send.call(Coupling(v)),
                )
            }
            {
                choice(
                    "Input load",
                    if v.loaded.unwrap_or_default() { "loaded" } else { "ideal" },
                    [("ideal", "Ideal"), ("loaded", "1 MΩ")],
                    move |v| send.call(Loaded(v == "loaded")),
                )
            }
            {
                number(
                    "Probe ratio ×",
                    v.probe_ratio.unwrap_or(1.),
                    Some(1e-6),
                    Some(1e6),
                    false,
                    move |n| send.call(Probe(n)),
                )
            }
            {
                number(
                    &format!("Bias ({unit})"),
                    v.bias.unwrap_or_default(),
                    Some(-1e30),
                    Some(1e30),
                    false,
                    move |n| send.call(Bias(n)),
                )
            }
            {
                number(
                    "Deskew (ns)",
                    v.skew_ns.unwrap_or_default(),
                    Some(-100.),
                    Some(100.),
                    false,
                    move |n| send.call(Skew(n)),
                )
            }
            div { class: "scope-bits",
                label {
                    input {
                        r#type: "checkbox",
                        checked: v.inverted.unwrap_or_default(),
                        onchange: move |e| send.call(Invert(e.checked())),
                    }
                    " Invert"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: v.bandwidth_limit.unwrap_or_default(),
                        onchange: move |e| send.call(Bandwidth(e.checked())),
                    }
                    " 20 MHz limit"
                }
            }
        }
    }
}
fn acquisition_settings(a: &Settings, send: Callback<AcquisitionCommand>) -> Element {
    use AcquisitionCommand::{Averages, Depth, Frames, Interval, Mode, Timeout};
    let mut depths = vec![0, 101, 501, 1001, 2001, 4097, 8193, 16385, 32768];
    if !depths.contains(&a.depth) {
        depths.push(a.depth);
    }
    rsx! {
        div { class: "scope-bank",
            div { class: "scope-pair",
                {
                    choice(
                        "Acquisition",
                        a.mode.name(),
                        AcquisitionMode::ALL.map(|mode| (mode.name(), mode.label())),
                        move |name| {
                            if let Some(mode) = AcquisitionMode::ALL
                                .into_iter()
                                .find(|mode| mode.name() == name)
                            {
                                send.call(Mode(mode));
                            }
                        },
                    )
                }
                {
                    choice(
                        "Record depth",
                        &a.depth.to_string(),
                        depths
                            .into_iter()
                            .map(|n| (n, if n == 0 { "Auto".to_owned() } else { n.to_string() })),
                        move |v| {
                            if let Ok(n) = v.parse() {
                                send.call(Depth(n));
                            }
                        },
                    )
                }
                if a.mode == AcquisitionMode::Average {
                    {
                        choice(
                            "Averages",
                            &a.averages.to_string(),
                            (1..=16).map(|i| (1 << i, (1 << i).to_string())),
                            move |v| {
                                if let Ok(n) = v.parse() {
                                    send.call(Averages(n));
                                }
                            },
                        )
                    }
                }
                {
                    number(
                        "Frame count",
                        a.frame_limit,
                        Some(1.),
                        Some(1024.),
                        true,
                        move |n| send.call(Frames(n)),
                    )
                }
                if a.mode == AcquisitionMode::Segments {
                    {
                        number(
                            "Timeout (s)",
                            a.timeout_seconds,
                            Some(0.),
                            Some(9000.),
                            false,
                            move |n| send.call(Timeout(n)),
                        )
                    }
                } else {
                    {
                        number(
                            "Interval (s)",
                            a.interval_seconds,
                            Some(0.),
                            Some(9000.),
                            false,
                            move |n| send.call(Interval(n)),
                        )
                    }
                }
            }
        }
    }
}
fn render(s: &Acquisition, send: Callback<ScopeCommand>) -> Element {
    let model = use_context::<Signal<Acquisition>>();
    let edit = use_callback(move |command| {
        let next = model.peek().apply(command);
        send.call(next);
    });
    let sample = s.step_seconds.filter(|v| *v != 0.0).map(|step| {
        let rate = reading(1.0 / step, "Sa/s");
        let period = reading(step, "s");
        let span = reading((f64::from(s.depth) - 1.0) * step, "s");
        format!("{} points · {rate} · Δt {period} · {span} span", s.depth)
    });
    let channel = s.selected + 1;
    let v = &s.settings.channels[s.selected as usize];
    let a = s.settings.acquisition.unwrap_or_default();
    let depth = if a.depth == 0 { 501 } else { a.depth };
    let dt = s
        .source_step_seconds
        .unwrap_or_else(|| s.settings.seconds_per_div * 10.0 / (f64::from(depth) - 1.0));
    let disabled = !s.connected
        || s.frames
            .as_ref()
            .is_some_and(|frames| frames.recording || frames.selected.is_some());
    rsx! {
        div { class: "scope-acquisition",
            fieldset { disabled,
                legend { "CH{channel} input" }
                {channel_inputs(v, channel, edit)}
                if v.loaded.unwrap_or_default() {
                    small { "Waveform solver only. The shunt stays connected while stopped or hidden." }
                }
                if v.bandwidth_limit.unwrap_or_default() && dt >= 25e-9 {
                    small { role: "alert",
                        "Source rate ≤40 MSa/s. This record cannot resolve the 20 MHz cutoff."
                    }
                }
                details {
                    summary { "Input conversion" }
                    "AC blocks DC at 10 Hz. Both filters use one-pole exponential responses. Ground reads zero without shorting the input. The signed probe gain is applied before bias. Positive skew advances a delayed probe using linear interpolation. Only overlapping samples are kept."
                }
                {acquisition_settings(&a, edit)}
            }
            if let Some(sample) = sample {
                output { "{sample}" }
                if a.mode != AcquisitionMode::Roll && s.depth < a.depth {
                    small { "Fewer samples available on the shared simulation clock." }
                }
            }
            if a.mode == AcquisitionMode::Average {
                small { "{s.averaged}/{a.averages} trigger-aligned sweeps" }
            }
            if a.mode == AcquisitionMode::Peak {
                small {
                    "Extrema include available samples only. Events faster than the source clock may go undetected."
                }
            }
            if a.mode == AcquisitionMode::Roll {
                small {
                    "Roll scrolls by simulation time. Triggering, XY, zoom and segments are unavailable."
                }
            }
            if a.mode == AcquisitionMode::Segments {
                small {
                    "Run collects one segment per trigger. Single and free running are unavailable. A zero timeout waits indefinitely."
                }
            }
            {playback(s, a.mode, send)}
        }
    }
}
#[derive(Deserialize)]
struct Frames {
    recording: bool,
    segmented: bool,
    selected: Option<u32>,
    count: u32,
    limit: u32,
    capacity: u32,
    reason: Option<String>,
    time: Option<f64>,
    previews: Vec<Option<Vec<f64>>>,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Direction {
    #[default]
    Paused,
    Forward,
    Reverse,
}

#[derive(Clone, Copy, PartialEq)]
struct Bounds {
    start: u32,
    end: u32,
}

impl Bounds {
    const fn first(self, direction: Direction) -> u32 {
        if matches!(direction, Direction::Reverse) {
            self.end
        } else {
            self.start
        }
    }

    fn next(self, current: u32, direction: Direction) -> Option<u32> {
        let index = match direction {
            Direction::Forward => current.checked_add(1),
            Direction::Reverse => current.checked_sub(1),
            Direction::Paused => None,
        };
        index.filter(|i| (self.start..=self.end).contains(i))
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Tick {
    current: u32,
    direction: Direction,
    bounds: Bounds,
    repeat: bool,
}

impl Tick {
    fn next(self) -> Option<u32> {
        self.bounds.next(self.current, self.direction).or_else(|| {
            (self.repeat && self.bounds.start != self.bounds.end)
                .then(|| self.bounds.first(self.direction))
        })
    }
}

// One outstanding timer per scope. Changing the playback selection, pausing
// or unmounting cancels it. Only an acknowledged frame schedules another.
struct FrameTimer {
    id: i32,
    _callback: Closure<dyn FnMut()>,
}

impl FrameTimer {
    fn schedule(
        tick: Tick,
        mut direction: Signal<Direction>,
        send: Callback<ScopeCommand>,
    ) -> Option<Self> {
        let callback = Closure::wrap(Box::new(move || {
            if let Some(index) = tick.next() {
                send.call(ScopeCommand::SelectFrame(index));
            } else {
                direction.set(Direction::Paused);
            }
        }) as Box<dyn FnMut()>);
        let id = web_sys::window()?
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                callback.as_ref().unchecked_ref(),
                250,
            )
            .ok()?;
        Some(Self {
            id,
            _callback: callback,
        })
    }
}

impl Drop for FrameTimer {
    fn drop(&mut self) {
        if let Some(window) = web_sys::window() {
            window.clear_timeout_with_handle(self.id);
        }
    }
}

#[derive(Clone, Copy)]
enum PlaybackCommand {
    Stop,
    Record,
    Clear,
    From(u32),
    To(u32),
    Seek(u32),
    Play(Direction),
    Loop,
    Exit,
}

fn playback(s: &Acquisition, mode: AcquisitionMode, send: Callback<ScopeCommand>) -> Element {
    use PlaybackCommand::{Clear, Exit, From, Loop, Play, Record, Seek, Stop, To};
    let mut direction = use_signal(Direction::default);
    let mut repeat = use_signal(|| false);
    let mut low = use_signal(|| 0);
    let mut high = use_signal(|| u32::MAX);
    let layout = use_signal(Layout::default);
    let mut timer = use_signal(|| None::<FrameTimer>);
    let frames = s.frames.as_ref();
    let count = frames.map_or(0, |f| f.count);
    let current = frames.and_then(|f| f.selected);
    let segmented = frames.is_some_and(|f| f.segmented);
    let available = count > 0 && frames.is_some_and(|f| !f.recording);
    let end = high().min(count.saturating_sub(1));
    let start = low().min(end);
    let bounds = Bounds { start, end };
    let tick = current
        .filter(|_| available && direction() != Direction::Paused)
        .map(|current| Tick {
            current,
            direction: direction(),
            bounds,
            repeat: repeat(),
        });
    use_effect(use_reactive((&tick,), move |(tick,)| {
        timer.set(tick.and_then(|t| FrameTimer::schedule(t, direction, send)));
    }));
    let dispatch = use_callback(move |command| {
        let operation = match command {
            Stop => {
                if segmented {
                    ScopeCommand::Stop
                } else {
                    ScopeCommand::StopFrames
                }
            }
            Record => ScopeCommand::RecordFrames,
            Clear => ScopeCommand::ClearFrames,
            Exit => ScopeCommand::LiveFrame,
            Seek(index) => ScopeCommand::SelectFrame(index),
            Play(step) => {
                direction.set(step);
                if step != Direction::Paused
                    && current.is_none_or(|i| {
                        !(start..=end).contains(&i) || bounds.next(i, step).is_none()
                    })
                {
                    send.call(ScopeCommand::SelectFrame(bounds.first(step)));
                }
                return;
            }
            Loop => return repeat.toggle(),
            From(index) => return low.set(index),
            To(index) => return high.set(index),
        };
        direction.set(Direction::Paused);
        send.call(operation);
    });
    let Some(f) = frames else { return rsx! {} };
    let limit = if f.limit == 0 {
        String::new()
    } else {
        format!("/{}", f.limit)
    };
    let reason = f
        .reason
        .as_deref()
        .unwrap_or(if f.recording { "Recording" } else { "Ready" });
    rsx! {
        div { class: "scope-bank",
            div { class: "scope-row",
                if f.recording {
                    {key("Stop recording", None, false, dispatch, Stop)}
                } else if mode != AcquisitionMode::Segments {
                    {key("Record frames", None, current.is_some(), dispatch, Record)}
                }
                if available {
                    {key("Clear frames", None, false, dispatch, Clear)}
                }
            }
            output { "{count}{limit} frames · {reason}" }
            small { "32 MiB per device · up to {f.capacity} frames at this depth" }
            if available {
                {playback_controls(f, bounds, s.selected, repeat(), layout, dispatch)}
            }
        }
    }
}

fn playback_controls(
    f: &Frames,
    bounds: Bounds,
    channel: u32,
    repeat: bool,
    layout: Signal<Layout>,
    dispatch: Callback<PlaybackCommand>,
) -> Element {
    use PlaybackCommand::{Exit, From, Loop, Play, Seek, To};
    let Bounds { start, end } = bounds;
    let current = f.selected;
    let frame = current.zip(f.time).map_or_else(
        || "—".to_owned(),
        |(index, time)| format!("{} · {}", index + 1, reading(time, "s")),
    );
    rsx! {
        div { class: "scope-pair",
            {
                number(
                    "First frame",
                    f64::from(start + 1),
                    Some(1.0),
                    Some(f64::from(end + 1)),
                    true,
                    move |v| dispatch.call(From(frame_index(v))),
                )
            }
            {
                number(
                    "Last frame",
                    f64::from(end + 1),
                    Some(f64::from(start + 1)),
                    Some(f64::from(f.count)),
                    true,
                    move |v| dispatch.call(To(frame_index(v))),
                )
            }
        }
        label {
            "Frame {frame}"
            input {
                r#type: "range",
                min: "{start}",
                max: "{end}",
                value: current.unwrap_or(start).to_string(),
                oninput: move |event| {
                    if let Ok(index) = event.value().parse() {
                        dispatch.call(Seek(index));
                    }
                },
            }
        }
        div { class: "scope-row",
            {key("First", None, false, dispatch, Seek(start))}
            {key("Reverse", None, false, dispatch, Play(Direction::Reverse))}
            {key("Pause", None, false, dispatch, Play(Direction::Paused))}
            {key("Forward", None, false, dispatch, Play(Direction::Forward))}
            {key("Loop", Some(repeat), false, dispatch, Loop)}
            {key("Exit replay", None, current.is_none(), dispatch, Exit)}
        }
        if !f.previews.is_empty() {
            {segments(f, channel, layout, dispatch)}
        }
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Number fields accept only integral frame numbers in 1..=1024"
)]
const fn frame_index(value: f64) -> u32 {
    value as u32 - 1
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Layout {
    #[default]
    Adjacent,
    Overlay,
    Waterfall,
    Perspective,
    Mosaic,
}

impl Layout {
    const ALL: [Self; 5] = [
        Self::Adjacent,
        Self::Overlay,
        Self::Waterfall,
        Self::Perspective,
        Self::Mosaic,
    ];
    const fn name(self) -> &'static str {
        match self {
            Self::Adjacent => "Adjacent",
            Self::Overlay => "Overlay",
            Self::Waterfall => "Waterfall",
            Self::Perspective => "Perspective",
            Self::Mosaic => "Mosaic",
        }
    }

    fn points(self, values: &[f64], extent: f64, count: u32, index: u32) -> String {
        let (cols, rows) = match self {
            Self::Adjacent => (count, 1),
            Self::Waterfall => (1, count),
            Self::Mosaic => {
                let cols = (count - 1).isqrt() + 1;
                (cols, count.div_ceil(cols))
            }
            _ => (1, 1),
        };
        let (x, y, w, h) = if self == Self::Perspective {
            let ratio = f64::from(index) / f64::from(count);
            (ratio * 55.0, ratio * 45.0, 196.0, 98.0)
        } else {
            let w = 256.0 / f64::from(cols);
            let h = 146.0 / f64::from(rows);
            (
                w * f64::from(index % cols),
                h * f64::from(index / cols),
                w,
                h,
            )
        };
        let intervals = u32::try_from(values.len().saturating_sub(1))
            .unwrap_or(u32::MAX)
            .max(1);
        let dx = (w - 2.0) / f64::from(intervals);
        let mut points = String::new();
        for (i, sample) in (0u32..).zip(values) {
            if i > 0 {
                points.push(' ');
            }
            let px = f64::from(i).mul_add(dx, x + 1.0);
            let py = h.mul_add(0.5 - 0.44 * sample / extent, y);
            let _ = write!(points, "{px},{py}");
        }
        points
    }
}

fn segments(
    f: &Frames,
    channel: u32,
    layout: Signal<Layout>,
    send: Callback<PlaybackCommand>,
) -> Element {
    const PAGE: u32 = 16;
    let first = f.selected.unwrap_or_default() / PAGE * PAGE;
    let traces = f.previews.iter().skip(first as usize).take(PAGE as usize);
    let count = u32::try_from(traces.len()).unwrap_or_default();
    let extent = traces
        .clone()
        .flatten()
        .flatten()
        .fold(1e-20_f64, |max, value| max.max(value.abs()));
    let style = layout();
    let lines = (0u32..).zip(traces).map(|(i, values)| {
        let points = style.points(values.as_deref().unwrap_or_default(), extent, count, i);
        let stroke = if f.selected == Some(first + i) {
            "#ffcf72".to_owned()
        } else {
            format!(
                "hsl({}, 82%, 73%)",
                168.0 + 115.0 * f64::from(i) / f64::from(count)
            )
        };
        (first + i, points, stroke)
    });
    let label = style.name();
    rsx! {
        {
            list(
                "Segment view",
                label,
                &Layout::ALL.map(Layout::name),
                move |name| {
                    if let Some(style) = Layout::ALL
                        .into_iter()
                        .find(|style| style.name() == name)
                    {
                        let mut selected = layout;
                        selected.set(style);
                    }
                },
            )
        }
        svg {
            view_box: "0 0 256 146",
            role: "img",
            "aria-label": "{label} segment overview",
            for (index, points, stroke) in lines {
                polyline {
                    points,
                    stroke,
                    fill: "none",
                    onclick: move |_| send.call(PlaybackCommand::Seek(index)),
                }
            }
        }
        small { "CH{channel+1} · segments {first+1}–{first+count}" }
    }
}
