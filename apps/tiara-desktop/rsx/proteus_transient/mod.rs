use crate::instruments::units::parse;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ProteusTransient, Snapshot, TransientCommand, render);

#[derive(Deserialize)]
struct Pin {
    net: Option<usize>,
}

#[derive(Deserialize)]
struct Source {
    index: usize,
    reference: String,
    current: bool,
    pins: Vec<Pin>,
}

#[derive(Deserialize)]
struct TransientResponse {
    id: u64,
    error: Option<String>,
    rows: Option<serde_json::Value>,
}

impl TransientResponse {
    fn problem(&self, timing: &Timing) -> Option<&str> {
        if let Some(error) = &self.error {
            return Some(error);
        }
        let Some(samples) = self.rows.as_ref().and_then(serde_json::Value::as_array) else {
            return Some("Error: Missing transient data.");
        };
        let steps = samples
            .len()
            .saturating_sub(usize::from(!timing.zero_storage));
        let invalid = Some("Error: Missing or invalid transient samples.");
        if !(timing.intervals..=10_000).contains(&steps) {
            return invalid;
        }
        let mut previous = 0.0;
        for (index, sample) in samples.iter().enumerate() {
            let Some([time, drive, voltage]) = sample.as_array().map(Vec::as_slice) else {
                return invalid;
            };
            let Some(t) = time.as_f64() else {
                return invalid;
            };
            if !drive.is_number()
                || !voltage.is_number()
                || if index == 0 && !timing.zero_storage {
                    t != 0.0
                } else {
                    t <= previous
                }
            {
                return invalid;
            }
            previous = t;
        }
        if (previous - timing.stop).abs() > 4.0 * f64::EPSILON * timing.stop {
            return invalid;
        }
        None
    }
}

#[derive(Deserialize)]
struct Snapshot {
    sources: Vec<Source>,
    outputs: Vec<usize>,
    names: Vec<String>,
    reason: String,
    net: Option<usize>,
    bindings: String,
    response: Option<TransientResponse>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum TransientCommand {
    Run {
        id: u64,
        timing: Timing,
        unit: &'static str,
    },
    Trace {
        net: usize,
    },
}

#[derive(Serialize, Clone, Copy)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Waveform {
    Constant {
        value: f64,
    },
    Sine {
        offset: f64,
        peak: f64,
        frequency: f64,
    },
    Pulse {
        low: f64,
        high: f64,
        delay: f64,
        rise: f64,
        width: f64,
        fall: f64,
        period: f64,
    },
}

#[derive(Serialize, Clone, Copy, Default)]
#[serde(rename_all = "camelCase")]
enum Method {
    #[default]
    Trapezoidal,
    BackwardEuler,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct Timing {
    source: usize,
    output: usize,
    waveform: Waveform,
    stop: f64,
    intervals: usize,
    method: Method,
    zero_storage: bool,
}

#[derive(Default, Clone, Copy)]
enum Kind {
    #[default]
    Pulse,
    Sine,
    Constant,
}

#[derive(Clone, Copy)]
enum Field {
    Level,
    Offset,
    Peak,
    Frequency,
    Low,
    High,
    Delay,
    Rise,
    Width,
    Fall,
    Period,
}

impl Field {
    const fn label(self) -> &'static str {
        match self {
            Self::Level => "Level",
            Self::Offset => "Offset",
            Self::Peak => "Peak",
            Self::Frequency => "Frequency",
            Self::Low => "Low",
            Self::High => "High",
            Self::Delay => "Delay",
            Self::Rise => "Rise",
            Self::Width => "High time",
            Self::Fall => "Fall",
            Self::Period => "Period",
        }
    }
}

struct Fields {
    values: [String; 11],
}

impl Fields {
    fn new(current: bool) -> Self {
        let (zero, high, peak) = if current {
            ("0 A", "1 mA", "1 mA")
        } else {
            ("0 V", "5 V", "1 V")
        };
        Self {
            values: [
                high, zero, peak, "1 kHz", zero, high, "200 µs", "50 µs", "400 µs", "50 µs", "1 ms",
            ]
            .map(String::from),
        }
    }

    fn waveform(&self, kind: Kind, unit: &str) -> Option<Waveform> {
        let read = |field: Field, suffix: &str| parse(&self.values[field as usize], suffix);
        Some(match kind {
            Kind::Constant => Waveform::Constant {
                value: read(Field::Level, unit)?,
            },
            Kind::Sine => Waveform::Sine {
                offset: read(Field::Offset, unit)?,
                peak: read(Field::Peak, unit)?,
                frequency: read(Field::Frequency, "Hz")?,
            },
            Kind::Pulse => Waveform::Pulse {
                low: read(Field::Low, unit)?,
                high: read(Field::High, unit)?,
                delay: read(Field::Delay, "s")?,
                rise: read(Field::Rise, "s")?,
                width: read(Field::Width, "s")?,
                fall: read(Field::Fall, "s")?,
                period: read(Field::Period, "s")?,
            },
        })
    }
}

struct Draft {
    source: Option<usize>,
    output: Option<usize>,
    duration: String,
    count: String,
    zero_storage: bool,
    method: Method,
    kind: Kind,
    fields: [Fields; 2],
    sequence: u64,
    run: Option<u64>,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            source: None,
            output: None,
            duration: "3 ms".into(),
            count: "600".into(),
            zero_storage: false,
            method: Method::default(),
            kind: Kind::default(),
            fields: [Fields::new(false), Fields::new(true)],
            sequence: 0,
            run: None,
        }
    }
}

impl Draft {
    fn timing(&self, source: &Source, output: usize, unit: &str) -> Result<Timing, &'static str> {
        let stop = parse(&self.duration, "s")
            .filter(|&t| t > 0.0)
            .ok_or("Enter a positive duration.")?;
        let intervals = self
            .count
            .parse::<f64>()
            .ok()
            .filter(|n| n.fract() == 0.0 && (2.0..=10_000.0).contains(n))
            .and_then(|n| n.to_string().parse::<u16>().ok())
            .ok_or("Enter 2 to 10,000 intervals.")?;
        let waveform = self.fields[usize::from(source.current)]
            .waveform(self.kind, unit)
            .ok_or("Check waveform values and units.")?;
        match waveform {
            Waveform::Pulse {
                delay,
                rise,
                width,
                fall,
                period,
                ..
            } => {
                if delay < 0.0 || rise <= 0.0 || width <= 0.0 || fall <= 0.0 {
                    return Err("Use positive edge times, high time and a nonnegative delay.");
                }
                if rise + width + fall > period * 16.0_f64.mul_add(f64::EPSILON, 1.0) {
                    return Err("Fit the rise, high time and fall inside one period.");
                }
            }
            Waveform::Sine {
                peak, frequency, ..
            } => {
                if peak < 0.0 || frequency <= 0.0 {
                    return Err("Use a nonnegative peak and positive frequency.");
                }
                if frequency * stop * 4.0 > f64::from(intervals) {
                    return Err("Allow at least four intervals per cycle.");
                }
            }
            Waveform::Constant { .. } => (),
        }
        Ok(Timing {
            source: source.index,
            output,
            waveform,
            stop,
            intervals: usize::from(intervals),
            method: self.method,
            zero_storage: self.zero_storage,
        })
    }
}

fn edit(mut draft: Signal<Draft>, change: impl FnOnce(&mut Draft)) {
    let mut state = draft.write();
    state.run = None;
    change(&mut state);
}

fn render(view: &Snapshot, send: Callback<TransientCommand>) -> Element {
    let mut draft = use_signal(Draft::default);
    use_effect(use_reactive((&view.bindings,), move |_| {
        draft.write().run = None;
    }));
    let state = draft.read();
    let Some(input) = view
        .sources
        .iter()
        .find(|source| Some(source.index) == state.source)
        .or_else(|| view.sources.first())
    else {
        return rsx! {};
    };
    let Some(output) = state
        .output
        .or_else(|| {
            view.outputs
                .iter()
                .copied()
                .find(|&net| !input.pins.iter().any(|pin| pin.net == Some(net)))
        })
        .or_else(|| view.outputs.first().copied())
    else {
        return rsx! {};
    };
    let unit = if input.current { "A" } else { "V" };
    let timing = state.timing(input, output, unit);
    let response = view
        .response
        .as_ref()
        .filter(|reply| Some(reply.id) == state.run);
    let busy = state.run.is_some() && response.is_none();
    let reason = if view.reason.is_empty() {
        timing.err().unwrap_or_default()
    } else {
        &view.reason
    };
    let message = if !reason.is_empty() {
        reason
    } else if state.zero_storage {
        "Zero initial charge and flux · first sample after 0 s"
    } else {
        "DC bias from the waveform at 0 s"
    };
    let error = response.and_then(|reply| {
        timing
            .as_ref()
            .ok()
            .and_then(|request| reply.problem(request))
    });
    rsx! {
        details {class:"proteus-logic proteus-transient",
            summary {"Transient analysis"}
            {setup(view,draft,input.index,output)}
            {waveform_fields(draft,input.current,unit)}
            div {class:"proteus-drive",
                button {
                    r#type:"button",
                    disabled:busy || !reason.is_empty(),
                    onclick:move |_|{
                        if let Ok(timing)=timing {
                            let id={
                                let mut state=draft.write();
                                state.sequence+=1;
                                state.run=Some(state.sequence);
                                state.sequence
                            };
                            send.call(TransientCommand::Run{id,timing,unit});
                        }
                    },
                    if busy {"Simulating…"} else {"Run transient"}
                }
                span {"{message}"}
                button {
                    r#type:"button",
                    aria_pressed:view.net==Some(output),
                    onclick:move |_|send.call(TransientCommand::Trace{net:output}),
                    "Trace net #{output+1}"
                }
            }
            if let Some(problem)=error {p {role:"alert",class:"proteus-gap","{problem}"}}
            else if response.is_some() {div {"data-rsx-slot":"plot"}}
        }
    }
}

fn setup(view: &Snapshot, draft: Signal<Draft>, source: usize, output: usize) -> Element {
    let state = draft.read();
    let method = match state.method {
        Method::Trapezoidal => "trapezoidal",
        Method::BackwardEuler => "backwardEuler",
    };
    rsx! {
        div {class:"proteus-ac-setup",
            label {
                "Transient source"
                select {
                    value:"{source}",
                    onchange:move |event|edit(draft,|d|d.source=event.value().parse().ok()),
                    for input in &view.sources {
                        option {
                            value:"{input.index}",
                            "{input.reference}"
                        }
                    }
                }
            }
            label {
                "Measure net"
                select {
                    value:"{output}",
                    onchange:move |event|edit(draft,|d|d.output=event.value().parse().ok()),
                    for &index in &view.outputs {
                        option {
                            value:"{index}",
                            "{view.names[index]}"
                        }
                    }
                }
            }
            label {
                "Duration"
                input {
                    value:"{state.duration}",
                    oninput:move |event|edit(draft,|d|d.duration=event.value()),
                }
            }
            label {
                "Intervals"
                input {
                    r#type:"number",
                    min:"2",
                    max:"10000",
                    value:"{state.count}",
                    oninput:move |event|edit(draft,|d|d.count=event.value()),
                }
            }
            label {
                "Initial state"
                select {
                    value:if state.zero_storage {"zero"} else {"bias"},
                    onchange:move |event|edit(draft,|d|d.zero_storage=event.value()=="zero"),
                    option {value:"bias","DC bias"}
                    option {value:"zero","Zero storage"}
                }
            }
            label {
                "Integration"
                select {
                    value:method,
                    onchange:move |event|edit(draft,|d|{
                        d.method=if event.value()=="trapezoidal" {
                            Method::Trapezoidal
                        } else {
                            Method::BackwardEuler
                        };
                    }),
                    option {value:"trapezoidal","Trapezoidal"}
                    option {value:"backwardEuler","Backward Euler"}
                }
            }
        }
    }
}

fn waveform_fields(draft: Signal<Draft>, current: bool, unit: &str) -> Element {
    let state = draft.read();
    let bank = usize::from(current);
    let (kind, fields): (&str, &[Field]) = match state.kind {
        Kind::Pulse => (
            "pulse",
            &[
                Field::Low,
                Field::High,
                Field::Delay,
                Field::Rise,
                Field::Width,
                Field::Fall,
                Field::Period,
            ],
        ),
        Kind::Sine => ("sine", &[Field::Offset, Field::Peak, Field::Frequency]),
        Kind::Constant => ("constant", &[Field::Level]),
    };
    rsx! {
        div {class:"proteus-ac-setup",
            label {
                "Waveform ({unit})"
                select {
                    value:kind,
                    onchange:move |event|edit(draft,|d|{
                        d.kind=match event.value().as_str() {
                            "sine"=>Kind::Sine,
                            "constant"=>Kind::Constant,
                            _=>Kind::Pulse,
                        };
                    }),
                    option {value:"pulse","Pulse"}
                    option {value:"sine","Sine"}
                    option {value:"constant","Constant"}
                }
            }
            for &field in fields {
                label {
                    "{field.label()}"
                    input {
                        value:"{state.fields[bank].values[field as usize]}",
                        oninput:move |event|edit(draft,|d|d.fields[bank].values[field as usize]=event.value()),
                    }
                }
            }
        }
    }
}
