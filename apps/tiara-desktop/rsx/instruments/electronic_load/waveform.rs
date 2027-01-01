use crate::instruments::{
    power::{Tick, TimeRange, interval},
    units::{quantity, reading},
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Deserialize)]
struct Waveform {
    #[serde(default)]
    dynamic: bool,
    kind: Option<String>,
    wave: Option<Wave>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Data {
    Current,
    Voltage,
    Power,
    Resistance,
}

impl Data {
    const fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Current => ("current", "A"),
            Self::Voltage => ("voltage", "V"),
            Self::Power => ("power", "W"),
            Self::Resistance => ("resistance", "Ω"),
        }
    }
    fn value(self, p: &Sample) -> Option<f64> {
        let value = match self {
            Self::Current => p.amperes,
            Self::Voltage => p.volts,
            Self::Power => p.volts * p.amperes,
            Self::Resistance => p.volts / p.amperes,
        };
        value.is_finite().then_some(value)
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    at_ps: Tick,
    volts: f64,
    amperes: f64,
    gap: bool,
}
#[derive(Deserialize)]
struct Wave {
    enabled: bool,
    samples: Vec<Sample>,
    mode: String,
    seconds: f64,
    quantity: Data,
    paused: bool,
}

fn duration(seconds: f64) -> String {
    if seconds >= 7200.0 {
        format!("{} h", quantity(seconds / 3600.0, "", 3))
    } else if seconds >= 120.0 {
        format!("{} min", quantity(seconds / 60.0, "", 3))
    } else {
        reading(seconds, "s")
    }
}

impl Wave {
    #[allow(
        clippy::cast_precision_loss,
        reason = "Subtract exact picosecond timestamps before projecting onto a 360-pixel trace"
    )]
    fn trace(&self, picked: Option<u64>) -> Trace {
        let samples = &self.samples;
        let end = samples.last().map_or(Tick::Numeric(0), |p| p.at_ps);
        let x = |p: &Sample| {
            (end.ps().saturating_sub(p.at_ps.ps()) as f64 / (self.seconds * 1e12))
                .mul_add(-360.0, 432.0)
        };
        let values: Vec<_> = samples.iter().map(|p| self.quantity.value(p)).collect();
        let low = values.iter().flatten().copied().fold(0.0, f64::min);
        let mut high = values.iter().flatten().copied().fold(0.0, f64::max);
        if low == 0.0 && high == 0.0 {
            high = 1.0;
        }
        let (name, unit) = self.quantity.label();
        let mut path = String::new();
        let mut markers = Vec::new();
        for (i, p) in samples.iter().enumerate() {
            let Some(value) = values[i] else { continue };
            let connected = i > 0 && !p.gap && values[i - 1].is_some();
            let command = if connected { 'L' } else { 'M' };
            let px = x(p);
            let py = ((value - low) / (high - low)).mul_add(-100.0, 116.0);
            if !path.is_empty() {
                path.push(' ');
            }
            let _ = write!(path, "{command}{px:.2},{py:.2}");
            // Mark isolated finite samples, including resistance between zero-current gaps.
            if i + 1 == samples.len()
                || !connected && (values[i + 1].is_none() || samples[i + 1].gap)
            {
                markers.push((px, py));
            }
        }
        let index = picked
            .and_then(|ps| samples.iter().position(|p| p.at_ps.ps() == ps))
            .unwrap_or_else(|| samples.len().saturating_sub(1));
        let current = samples.get(index);
        let label = current.map_or_else(String::new, |p| {
            let text = values[index].map_or_else(|| "—".into(), |v| reading(v, unit));
            format!("{} s · {text}", p.at_ps.seconds())
        });
        let delta = current.filter(|_| index > 0).map(|p| {
            let gap = if p.gap { "Gap · " } else { "" };
            format!(
                "{gap}Δt {}",
                interval(p.at_ps.ps().saturating_sub(samples[index - 1].at_ps.ps()))
            )
        });
        Trace {
            path,
            markers,
            index,
            label,
            cursor: current.map(x),
            interval: delta,
            count: samples.len(),
            time: end.seconds(),
            labels: [high, high.midpoint(low), low].map(|v| reading(v, unit)),
            duration: duration(self.seconds),
            half: duration(self.seconds / 2.0),
            seconds: self.seconds,
            quantity: name,
            paused: self.paused,
            fast: self.mode == "fast",
            status: if self.paused {
                "PAUSED".into()
            } else {
                self.mode.to_uppercase()
            },
        }
    }
}

struct Trace {
    labels: [String; 3],
    duration: String,
    half: String,
    path: String,
    markers: Vec<(f64, f64)>,
    cursor: Option<f64>,
    status: String,
    time: String,
    label: String,
    index: usize,
    count: usize,
    interval: Option<String>,
    seconds: f64,
    quantity: &'static str,
    fast: bool,
    paused: bool,
}

#[derive(Serialize, Clone, Copy)]
struct View {
    mode: &'static str,
    seconds: f64,
    quantity: &'static str,
}

type CsvRow = (String, String, f64, f64, f64, Option<f64>, u8);

impl Sample {
    fn csv_row(&self) -> CsvRow {
        (
            self.at_ps.ps().to_string(),
            self.at_ps.seconds(),
            self.volts,
            self.amperes,
            self.volts * self.amperes,
            Data::Resistance.value(self),
            u8::from(self.gap),
        )
    }
}

#[derive(Serialize)]
#[serde(untagged)]
enum WaveCommand {
    Enable { enabled: bool },
    Pause { paused: bool },
    Capture { rows: Vec<CsvRow> },
    Display { view: View },
}

crate::instrument_view!(LoadWaveform, Waveform, WaveCommand, waveform);

fn waveform(view: &Waveform, send: Callback<WaveCommand>) -> Element {
    let continuous = view.dynamic && view.kind.as_deref().unwrap_or("continuous") == "continuous";
    let wave = view.wave.as_ref().filter(|wave| wave.enabled);
    let enabled = wave.is_some();
    let state = use_context::<Signal<Waveform>>();
    let capture = move |_| {
        if let Some(wave) = &state.peek().wave {
            let rows = wave.samples.iter().map(Sample::csv_row).collect();
            send.call(WaveCommand::Capture { rows });
        }
    };
    let mut picked = use_signal(|| None::<u64>);
    let display = wave.map(|wave| wave.trace(picked()));
    let quantity = display.as_ref().map(|w| w.quantity);
    let stamps: Vec<_> = wave
        .into_iter()
        .flat_map(|w| w.samples.iter().map(|p| p.at_ps.ps()))
        .collect();
    let paused = display.as_ref().is_some_and(|w| w.paused);
    rsx! {
        div {class:"load-waveform","data-quantity":quantity,
            div {class:"power-keys",
                button {class:"vi-key",r#type:"button",aria_pressed:"{enabled}",
                    onclick:move |_|{picked.set(None);send.call(WaveCommand::Enable { enabled: !enabled });},
                    span {class:"vi-lamp",aria_hidden:"true"} "Waveform"}
                if let Some(w)=&display {
                    button {class:"vi-key",r#type:"button",aria_pressed:"{w.paused}",
                        onclick:move |_|send.call(WaveCommand::Pause { paused: !paused }),
                        span {class:"vi-lamp",aria_hidden:"true"}
                        if w.paused {"Resume display"} else {"Pause display"}}
                    button {class:"vi-key",r#type:"button",disabled:w.count==0,
                        onclick:capture,"Capture CSV"}
                }
            }
            if let Some(w)=&display{
                div {class:"load-wave-display",
                    div {b {"{w.status}"} span {"{w.count} points · t = {w.time} s"}}
                    {trace(w)}
                    if w.count>0 {
                        div {span {"{w.label}"} if let Some(interval)=&w.interval {span {"{interval}"}}}
                        input {r#type:"range",min:"0",max:"{w.count-1}",aria_label:"Waveform sample",
                            aria_valuetext:"{w.label}",value:"{w.index}",
                            oninput:move |e|if let Ok(index)=e.value().parse::<usize>(){
                                picked.set(stamps.get(index).copied().filter(|_|index+1<stamps.len()));
                            }}
                    }
                }
                {options(w, continuous, send)}
            }
        }
    }
}

fn options(w: &Trace, continuous: bool, send: Callback<WaveCommand>) -> Element {
    let current = View {
        mode: if w.fast { "fast" } else { "roll" },
        seconds: w.seconds,
        quantity: w.quantity,
    };
    let change = move |seconds| {
        send.call(WaveCommand::Display {
            view: View { seconds, ..current },
        });
    };
    let pick_quantity = move |event: FormEvent| {
        let value = event.value();
        let data = [Data::Current, Data::Voltage, Data::Power, Data::Resistance];
        if let Some(quantity) = data
            .into_iter()
            .map(|d| d.label().0)
            .find(|name| *name == value)
        {
            send.call(WaveCommand::Display {
                view: View {
                    quantity,
                    ..current
                },
            });
        }
    };
    let pick_mode = move |event: FormEvent| {
        let (mode, seconds) = if event.value() == "fast" {
            ("fast", 0.005)
        } else {
            ("roll", 8.0)
        };
        send.call(WaveCommand::Display {
            view: View {
                mode,
                seconds,
                ..current
            },
        });
    };
    rsx! {
        div {class:"load-wave-options",
            label {"Display mode"
                select {disabled:!continuous,value:if w.fast {"fast"}else{"roll"},
                    onchange:pick_mode,
                    option {value:"roll","Roll"} if continuous {option {value:"fast","Fast"}}
                }
            }
            label {"Waveform data"
                select {value:"{w.quantity}",onchange:pick_quantity,
                    option {value:"current","Current"} option {value:"voltage","Voltage"}
                    if !continuous {option {value:"power","Power"} option {value:"resistance","Resistance"}}
                }
            }
            if w.fast {
                label {"Time range"
                    select {value:"{w.seconds}",
                        onchange:move |e|if let Ok(seconds)=e.value().parse(){change(seconds)},
                        for ms in [0.1,0.2,0.5,1.0,2.0,5.0,10.0,20.0,50.0,100.0]{
                            option {value:"{ms/1000.0}",selected:(ms/1000.0_f64).to_bits()==w.seconds.to_bits(),"{ms} ms"}
                        }
                    }
                }
            } else { TimeRange { value:w.seconds, change:change } }
        }
    }
}

fn trace(w: &Trace) -> Element {
    rsx! {
        svg {view_box:"0 0 448 144",role:"img","aria-label":"Load {w.quantity} over {w.duration}",
            for x in (72..=432).step_by(45) {line {x1:"{x}",x2:"{x}",y1:"16",y2:"116"}}
            for y in (16..=116).step_by(25) {line {x1:"72",x2:"432",y1:"{y}",y2:"{y}"}}
            for (i,label) in w.labels.iter().enumerate(){text{x:"66",y:"{20+50*i}",text_anchor:"end","{label}"}}
            text{x:"72",y:"136","−{w.duration}"} text{x:"252",y:"136",text_anchor:"middle","−{w.half}"}
            text{x:"432",y:"136",text_anchor:"end","0 s"}
            if let Some(x)=w.cursor {line {class:"load-cursor-line",x1:"{x}",x2:"{x}",y1:"16",y2:"116",stroke_dasharray:"3 4"}}
            if w.path.is_empty() {
                text {text_anchor:"middle",x:"252",y:"61",if w.count==0 {"Waiting for input"} else {"No finite values"}}
            } else {
                path {d:"{w.path}",fill:"none",stroke:"currentColor",stroke_width:"1.7",stroke_linejoin:"round"}
                for (x,y) in &w.markers {circle {cx:"{x}",cy:"{y}",r:"2.6",fill:"currentColor"}}
            }
        }
    }
}
