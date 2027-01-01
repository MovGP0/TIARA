use super::Pin;
use crate::instruments::units::parse;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ProteusAcSweep, Snapshot, SweepCommand, render);

#[derive(Deserialize)]
struct Source {
    index: usize,
    reference: String,
    current: bool,
    pins: Vec<Pin>,
}

#[derive(Deserialize)]
struct SweepResponse {
    id: u64,
    error: Option<String>,
    rows: Option<serde_json::Value>,
}

impl SweepResponse {
    fn valid(&self, sweep: Sweep) -> bool {
        let Some(samples) = self.rows.as_ref().and_then(serde_json::Value::as_array) else {
            return false;
        };
        if samples.len() != sweep.points {
            return false;
        }
        let mut previous = 0.0;
        for (index, sample) in samples.iter().enumerate() {
            let Some([hz, re, im]) = sample.as_array().map(Vec::as_slice) else {
                return false;
            };
            let (Some(hz), Some(re), Some(im)) = (hz.as_f64(), re.as_f64(), im.as_f64()) else {
                return false;
            };
            if (index == 0 && !hz.total_cmp(&sweep.start).is_eq())
                || hz <= previous
                || !re.hypot(im).is_finite()
            {
                return false;
            }
            previous = hz;
        }
        previous.total_cmp(&sweep.stop).is_eq()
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
    response: Option<SweepResponse>,
}

#[derive(Serialize, Clone, Copy)]
struct Sweep {
    source: usize,
    output: usize,
    start: f64,
    stop: f64,
    points: usize,
    logarithmic: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum SweepCommand {
    Run {
        id: u64,
        sweep: Sweep,
        current: bool,
    },
    Trace {
        net: usize,
    },
}

struct Draft {
    source: Option<usize>,
    output: Option<usize>,
    low: String,
    high: String,
    count: String,
    logarithmic: bool,
    sequence: u64,
    run: Option<u64>,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            source: None,
            output: None,
            low: "10 Hz".into(),
            high: "10 MHz".into(),
            count: "121".into(),
            logarithmic: true,
            sequence: 0,
            run: None,
        }
    }
}

impl Draft {
    fn sweep(&self, source: usize, output: usize) -> Result<Sweep, &'static str> {
        let start = parse(&self.low, "Hz").unwrap_or_default();
        let stop = parse(&self.high, "Hz").unwrap_or_default();
        if start <= 0.0 || stop <= start || !(stop * std::f64::consts::TAU).is_finite() {
            return Err("Enter positive, increasing frequencies.");
        }
        let points = self
            .count
            .parse::<f64>()
            .ok()
            .filter(|n| n.fract() == 0.0 && (2.0..=1001.0).contains(n))
            .and_then(|n| n.to_string().parse::<usize>().ok())
            .ok_or("Enter 2 to 1001 points.")?;
        Ok(Sweep {
            source,
            output,
            start,
            stop,
            points,
            logarithmic: self.logarithmic,
        })
    }
}

fn edit(mut draft: Signal<Draft>, change: impl FnOnce(&mut Draft)) {
    let mut state = draft.write();
    state.run = None;
    change(&mut state);
}

fn render(view: &Snapshot, send: Callback<SweepCommand>) -> Element {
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
    let current = input.current;
    let sweep = state.sweep(input.index, output);
    let response = view
        .response
        .as_ref()
        .filter(|reply| Some(reply.id) == state.run);
    let busy = state.run.is_some() && response.is_none();
    let reason = if view.reason.is_empty() {
        sweep.err().unwrap_or_default()
    } else {
        &view.reason
    };
    let message = if !reason.is_empty() {
        reason
    } else if current {
        "1 A in the selected direction · DC bias retained"
    } else {
        "1 V small signal · DC bias retained"
    };
    let error = response.and_then(|reply| {
        reply.error.as_deref().or_else(|| {
            (!sweep.is_ok_and(|settings| reply.valid(settings)))
                .then_some("Error: Missing or invalid AC samples.")
        })
    });
    rsx! {
        details {class:"proteus-logic proteus-ac",
            summary {"AC sweep"}
            {setup(view,draft,input.index,output)}
            div {class:"proteus-drive",
                button {
                    r#type:"button",
                    disabled:busy || !reason.is_empty(),
                    onclick:move |_|{
                        if let Ok(sweep)=sweep {
                            let id={
                                let mut state=draft.write();
                                state.sequence+=1;
                                state.run=Some(state.sequence);
                                state.sequence
                            };
                            send.call(SweepCommand::Run{id,sweep,current});
                        }
                    },
                    if busy {"Sweeping…"} else {"Run AC sweep"}
                }
                span {"{message}"}
                button {
                    r#type:"button",
                    aria_pressed:view.net==Some(output),
                    onclick:move |_|send.call(SweepCommand::Trace{net:output}),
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
    rsx! {
        div {class:"proteus-ac-setup",
            label {
                "AC source"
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
                "Output net"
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
                "Start frequency"
                input {
                    value:"{state.low}",
                    oninput:move |event|edit(draft,|d|d.low=event.value()),
                }
            }
            label {
                "Stop frequency"
                input {
                    value:"{state.high}",
                    oninput:move |event|edit(draft,|d|d.high=event.value()),
                }
            }
            label {
                "Points"
                input {
                    r#type:"number",
                    min:"2",
                    max:"1001",
                    value:"{state.count}",
                    oninput:move |event|edit(draft,|d|d.count=event.value()),
                }
            }
            label {
                "Spacing"
                select {
                    value:if state.logarithmic {"log"} else {"linear"},
                    onchange:move |event|edit(draft,|d|d.logarithmic=event.value()=="log"),
                    option {value:"log","Logarithmic"}
                    option {value:"linear","Linear"}
                }
            }
        }
    }
}
