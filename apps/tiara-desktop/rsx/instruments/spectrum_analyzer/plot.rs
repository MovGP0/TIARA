use crate::instruments::units;
use dioxus::prelude::*;
use serde::Deserialize;
use std::fmt::Write as _;

#[derive(Clone, Deserialize)]
pub(super) struct Trace {
    pub name: Option<String>,
    pub points: String,
    pub color: Option<String>,
}
#[derive(Clone, Deserialize)]
pub(super) struct Marker {
    pub x: f64,
    pub y: f64,
    pub label: String,
}
#[derive(Clone, Deserialize)]
pub(super) struct Band {
    pub x: f64,
    pub width: f64,
    pub color: String,
}
#[derive(Clone, Deserialize)]
pub(super) struct Legend {
    pub color: String,
    pub label: String,
    pub level: String,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Frequency {
    pub start: f64,
    pub stop: f64,
    pub reference: f64,
    pub unit: String,
    pub targets: [f64; 2],
    pub layers: Vec<Layer>,
    pub testing: bool,
    pub statistics: Option<Statistics>,
    pub bandwidth: Option<Bandwidth>,
    pub pair: u8,
    pub n_db: f64,
    pub bands: Vec<Band>,
    pub legend: Option<Vec<Option<Legend>>>,
    pub reading: Option<Reading>,
}

#[derive(Clone, Deserialize)]
pub(super) struct Layer {
    pub name: String,
    pub color: String,
    pub trace: Option<Sweep>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sweep {
    pub bins: Vec<Bin>,
    pub peak: Bin,
    pub resolution_hz: f64,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Bin {
    pub frequency_hz: f64,
    pub dbm: Option<f64>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_field_names,
    reason = "The analyzer wire format encodes the frequency unit in each field"
)]
pub(super) struct Bandwidth {
    pub width_hz: f64,
    pub left_hz: f64,
    pub right_hz: f64,
}
#[derive(Clone, Deserialize)]
pub(super) struct Statistics {
    pub passed: f64,
    pub sweeps: f64,
    pub failure: Option<String>,
}

pub(super) fn hz(value: f64) -> String {
    units::reading(value, "Hz")
}

pub(super) fn db(value: Option<f64>) -> String {
    value.map_or_else(
        || "—".into(),
        |v| {
            let rounded = js_sys::Number::from(v)
                .to_fixed(3)
                .ok()
                .map_or_else(String::new, String::from);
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

    pub(super) fn display(self) -> Snapshot {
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

#[derive(Clone, Deserialize)]
pub(super) struct Snapshot {
    pub reading: Option<Reading>,
    pub label: String,
    pub reference: String,
    pub resolution: Option<String>,
    pub axis: [String; 3],
    pub trigger: Option<[String; 3]>,
    pub traces: Vec<Trace>,
    pub markers: Vec<Marker>,
    pub bands: Vec<Band>,
    pub video: Option<f64>,
    pub limits: Option<String>,
    pub peak: Option<String>,
    pub delta: Option<String>,
    pub details: Option<String>,
    pub legend: Option<Vec<Option<Legend>>>,
}
pub(super) fn render(v: &Snapshot) -> Element {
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

#[derive(Clone, Deserialize)]
pub(super) struct Reading {
    pub title: String,
    pub result: Option<Measurement>,
}
#[derive(Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum Measurement {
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
