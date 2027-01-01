use crate::instruments::units;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Deserialize)]
struct Trace {
    name: Option<String>,
    points: String,
    color: Option<String>,
}
#[derive(Deserialize)]
struct Marker {
    x: f64,
    y: f64,
    label: String,
}
#[derive(Deserialize)]
struct Band {
    x: f64,
    width: f64,
    color: String,
}
#[derive(Deserialize)]
struct Legend {
    color: String,
    label: String,
    level: String,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Input {
    Frequency(Box<Frequency>),
    Envelope(Box<Snapshot>),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Frequency {
    start: f64,
    stop: f64,
    reference: f64,
    unit: String,
    targets: [f64; 2],
    layers: Vec<Layer>,
    testing: bool,
    statistics: Option<Statistics>,
    bandwidth: Option<Bandwidth>,
    pair: u8,
    n_db: f64,
    bands: Vec<Band>,
    legend: Option<Vec<Option<Legend>>>,
    reading: Option<Reading>,
}

#[derive(Deserialize)]
struct Layer {
    name: String,
    color: String,
    trace: Option<Sweep>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sweep {
    bins: Vec<Bin>,
    peak: Bin,
    resolution_hz: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bin {
    frequency_hz: f64,
    dbm: Option<f64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_field_names,
    reason = "The analyzer wire format encodes the frequency unit in each field"
)]
struct Bandwidth {
    width_hz: f64,
    left_hz: f64,
    right_hz: f64,
}
#[derive(Deserialize)]
struct Statistics {
    passed: f64,
    sweeps: f64,
    failure: Option<String>,
}

fn hz(value: f64) -> String {
    units::reading(value, "Hz")
}

fn db(value: Option<f64>) -> String {
    value.map_or_else(
        || "—".into(),
        |v| {
            let rounded = format!("{v:.3}");
            let text = rounded.trim_end_matches('0').trim_end_matches('.');
            if text == "-0" {
                "0".into()
            } else {
                text.into()
            }
        },
    )
}

impl Frequency {
    fn describe(&self, bin: &Bin) -> String {
        format!("{} · {} {}", hz(bin.frequency_hz), db(bin.dbm), self.unit)
    }

    fn coordinates(&self, bin: &Bin) -> (f64, f64) {
        let span = self.stop - self.start;
        let x = (bin.frequency_hz - self.start) * 1000.0 / if span == 0.0 { 1.0 } else { span };
        let y = bin
            .dbm
            .map_or(400.0, |v| (4.0 * (self.reference - v)).clamp(0.0, 400.0));
        (x, y)
    }

    fn polyline(&self, layer: &Layer) -> Option<Trace> {
        let mut points = String::new();
        for bin in &layer.trace.as_ref()?.bins {
            let (x, y) = self.coordinates(bin);
            if !points.is_empty() {
                points.push(' ');
            }
            let _ = write!(points, "{x},{y}");
        }
        Some(Trace {
            name: Some(layer.name.clone()),
            color: Some(layer.color.clone()),
            points,
        })
    }

    fn limits(&self) -> Option<String> {
        if !self.testing {
            return None;
        }
        let Some(stats) = self.statistics.as_ref().filter(|s| s.sweeps > 0.0) else {
            return Some("Limits active · awaiting sweep".into());
        };
        let result = stats
            .failure
            .as_ref()
            .filter(|s| !s.is_empty())
            .map_or_else(|| "Pass".into(), |reason| format!("Fail · {reason}"));
        Some(format!(
            "{result} · {}/{} passed ({:.1}%)",
            stats.passed,
            stats.sweeps,
            100.0 * stats.passed / stats.sweeps
        ))
    }

    fn details(&self) -> String {
        let width = self.bandwidth.as_ref().map_or_else(
            || "—".into(),
            |b| {
                format!(
                    "{} ({} – {})",
                    hz(b.width_hz),
                    hz(b.left_hz),
                    hz(b.right_hz)
                )
            },
        );
        format!("Pair {} · {} dB BW {width}", self.pair, self.n_db)
    }

    // Reposition markers from the held primary trace without advancing the sweep.
    fn markers(&self, primary: Option<&Sweep>) -> (Vec<Marker>, Option<String>) {
        let Some(trace) = primary else {
            return (vec![], None);
        };
        let [Some(a), Some(b)] = self.targets.map(|target| {
            trace.bins.iter().min_by(|a, b| {
                (a.frequency_hz - target)
                    .abs()
                    .total_cmp(&(b.frequency_hz - target).abs())
            })
        }) else {
            return (vec![], None);
        };
        let delta = format!(
            "Δ {} · {} dB",
            hz(b.frequency_hz - a.frequency_hz),
            db(b.dbm.zip(a.dbm).map(|(b, a)| b - a))
        );
        let markers = [a, b].map(|bin| {
            let (x, y) = self.coordinates(bin);
            Marker {
                x,
                y,
                label: self.describe(bin),
            }
        });
        (Vec::from(markers), Some(delta))
    }

    fn display(self) -> Snapshot {
        let grid = self.layers.iter().find_map(|l| l.trace.as_ref());
        let primary = self.layers.first().and_then(|l| l.trace.as_ref());
        let (markers, delta) = self.markers(primary);
        Snapshot {
            label: grid.map_or_else(
                || "No spectrum".into(),
                |g| format!("Peak {}", self.describe(&g.peak)),
            ),
            resolution: Some(grid.map_or_else(
                || "Awaiting sweep".into(),
                |g| format!("Resolution {}", hz(g.resolution_hz)),
            )),
            reference: format!("Ref {} {}", self.reference, self.unit),
            axis: [
                hz(self.start),
                format!("Span {}", hz(self.stop - self.start)),
                hz(self.stop),
            ],
            trigger: None,
            video: None,
            traces: self
                .layers
                .iter()
                .filter_map(|l| self.polyline(l))
                .collect(),
            markers,
            delta,
            limits: self.limits(),
            details: Some(self.details()),
            peak: primary.map(|t| self.describe(&t.peak)),
            legend: self.legend,
            bands: self.bands,
            reading: self.reading,
        }
    }
}

impl From<Input> for Display {
    fn from(input: Input) -> Self {
        Self(match input {
            Input::Frequency(data) => data.display(),
            Input::Envelope(snapshot) => *snapshot,
        })
    }
}

#[derive(Deserialize)]
#[serde(from = "Input")]
struct Display(Snapshot);

#[derive(Deserialize)]
struct Snapshot {
    reading: Option<Reading>,
    label: String,
    reference: String,
    resolution: Option<String>,
    axis: [String; 3],
    trigger: Option<[String; 3]>,
    traces: Vec<Trace>,
    markers: Vec<Marker>,
    bands: Vec<Band>,
    video: Option<f64>,
    limits: Option<String>,
    peak: Option<String>,
    delta: Option<String>,
    details: Option<String>,
    legend: Option<Vec<Option<Legend>>>,
}
#[derive(Clone, Serialize)]
enum Command {}
crate::instrument_view!(SpectrumDisplay, Display, Command, render);

fn render(display: &Display, _send: Callback<Command>) -> Element {
    let v = &display.0;
    let [start, span, stop] = &v.axis;
    rsx! {
    div {class:"receiver-screen",
      div {class:"receiver-row",
        b {"{v.reference}"}
        if let Some(resolution)=&v.resolution {span {"10 dB/div"} span {"{resolution}"}} else if let Some([reference,_,_])=&v.trigger {span {"{reference}"}}
      }
      div {class:"receiver-grid",role:"img",aria_label:"{v.label}",
        svg {view_box:"0 0 1000 400",preserve_aspect_ratio:"none","aria-hidden":"true",
          for b in &v.bands {
            rect {x:b.x,y:0,width:b.width,height:400,fill:"{b.color}",fill_opacity:0.14,stroke:"{b.color}",stroke_opacity:0.7}
          }
          if let Some(y)=v.video {line {x1:0,x2:1000,y1:y,y2:y,style:"stroke:#96f2cc"}}
          for t in &v.traces {
            polyline {"data-trace":t.name.clone(),points:"{t.points}",style:t.color.as_ref().map(|c|format!("stroke:{c}"))}
          }
          for (i,p) in v.markers.iter().enumerate(){
            line {x1:p.x,x2:p.x,y1:0,y2:400,style:v.trigger.is_some().then_some(if i==0 {"stroke:#72ddff"}else{"stroke:#ebbaff"})}
          }
        }
        for (i,p) in v.markers.iter().enumerate(){
          i {left:"{p.x/10.0}%",top:"{p.y/4.0}%","{i+1}"}
        }
      }
      div {class:"receiver-row",span {"{start}"} b {"{span}"} span {"{stop}"}}
      if let Some([_,state,status])=&v.trigger {div {class:"receiver-row",span {"{state}"} span {"{status}"}}}
      if let Some(result)=&v.limits {output {aria_label:"Limit result","{result}"}}
      if let Some(peak)=&v.peak {div {"Peak · {peak}"}}
      if let [a,b]=v.markers.as_slice() {
        div {class:"receiver-row",strong {"1 · {a.label}"} em {"2 · {b.label}"}}
        if let Some(delta)=&v.delta {div {"{delta}"}}
        if let Some(details)=&v.details {div {"{details}"}}
      }
      if let Some(legend)=&v.legend {
        section {aria_label:"Trace levels",
          for row in legend.iter().flatten(){div {class:"receiver-row",color:"{row.color}",span {"{row.label}"} span {"{row.level}"}}}
        }
      }
      if let Some(value)=&v.reading { {reading(value)} }
    }
    }
}

#[derive(Deserialize)]
struct Reading {
    title: String,
    result: Option<Measurement>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Measurement {
    Unresolved {
        reason: String,
    },
    Channel {
        power: String,
        density: String,
    },
    Adjacent {
        power: String,
        spacing: Option<String>,
        lower: [String; 2],
        upper: [String; 2],
    },
    Occupied {
        width: String,
        error: String,
        lower: String,
        upper: String,
    },
}

fn reading(v: &Reading) -> Element {
    rsx! {
      section {aria_label:"FFT measurement",border_top:"1px solid #536a79",padding_top:"6px",
        div {class:"receiver-row",
          b {"{v.title}"}
          span {if v.result.is_some() {"Latest FFT"} else {"Awaiting sweep"}}
        }
        if let Some(result)=&v.result {
          match result {
            Measurement::Unresolved{reason}=>rsx!{span {role:"alert","{reason}"}},
            Measurement::Channel{power,density}=>rsx!{
              div {class:"receiver-row",strong {"Power {power}"} span {"Density {density}"}}
            },
            Measurement::Adjacent{power,spacing,lower,upper}=>rsx!{
              div {class:"receiver-row",strong {"Main {power}"} if let Some(text)=spacing {span {"{text}"}}}
              for (name,[amplitude,relative]) in [("Lower",lower),("Upper",upper)] {
                div {class:"receiver-row",em {"{name} {amplitude}"} span {"{relative}"}}
              }
            },
            Measurement::Occupied{width,error,lower,upper}=>rsx!{
              div {class:"receiver-row",strong {"Width {width}"} span {"Frequency error {error}"}}
              div {"{lower} – {upper}"}
            }
          }
        }
      }
    }
}
