//! Dense history and persistence displays use one canvas pixel per bin.
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

#[derive(Deserialize)]
struct Cell {
    bin: u32,
    bucket: u32,
    hits: u32,
    opacity: f64,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Map {
    Density {
        cells: Vec<Cell>,
        width: u32,
        height: u32,
    },
    History {
        samples: Vec<Vec<f64>>,
        width: u32,
        height: u32,
        selected: u32,
        marker: u32,
        bin: u32,
    },
}

fn draw(context: &CanvasRenderingContext2d, view: &Map) {
    match view {
        Map::Density {
            cells,
            width,
            height,
        } => {
            context.clear_rect(0., 0., f64::from(*width), f64::from(*height));
            let max = f64::from(cells.iter().map(|c| c.hits).max().unwrap_or(1).max(1));
            for cell in cells {
                let hue = (-198.0_f64).mul_add((f64::from(cell.hits) / max).sqrt(), 205.0);
                context.set_fill_style_str(&format!("hsla({hue},95%,57%,{})", cell.opacity));
                context.fill_rect(
                    f64::from(cell.bin),
                    f64::from(*height) - 1. - f64::from(cell.bucket),
                    1.,
                    1.,
                );
            }
        }
        Map::History { samples, .. } => {
            let peak = samples.iter().flatten().copied().fold(0., f64::max);
            let peak = if peak > 0. { peak } else { 1. };
            for (i, row) in (0u32..).zip(samples) {
                for (j, &sample) in (0u32..).zip(row) {
                    let intensity = (1. + (sample / peak).log10() / 4.).clamp(0., 1.);
                    let hue = (-166.0_f64).mul_add(intensity, 210.);
                    let luminance = 47.0_f64.mul_add(intensity, 13.);
                    context.set_fill_style_str(&format!("hsl({hue} 85% {luminance}%)"));
                    context.fill_rect(f64::from(j), f64::from(i), 1., 1.);
                }
            }
        }
    }
}

fn context(canvas: web_sys::Element) -> Option<CanvasRenderingContext2d> {
    canvas
        .dyn_into::<HtmlCanvasElement>()
        .ok()?
        .get_context("2d")
        .ok()??
        .dyn_into()
        .ok()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum InspectCommand {
    Trace(f64),
    TimePs(f64),
}
crate::instrument_view!(SignalMap, Map, InspectCommand, map);

fn map(v: &Map, send: Callback<InspectCommand>) -> Element {
    // Subscribe to the bridge snapshot and to mounting. An update redraws in
    // place even when the dimensions and marker positions stay unchanged.
    let model = use_context::<Signal<Map>>();
    let mut surface = use_signal(|| None::<CanvasRenderingContext2d>);
    use_effect(move || {
        if let Some(ctx) = surface.read().as_ref() {
            draw(ctx, &model.read());
        }
    });
    let mounted = move |event: MountedEvent| surface.set(context(event.as_web_event()));
    match *v {
        Map::Density { width, height, .. } => rsx! {
            canvas {width,height,role:"img",aria_label:"Density by frequency and amplitude",onmounted:mounted}
        },
        Map::History {
            width,
            height,
            selected,
            marker,
            bin,
            ..
        } => {
            let top = |i: u32| (f64::from(i) - 0.5) / f64::from(height) * 100.;
            let left = (f64::from(bin) + 0.5) / f64::from(width) * 100.;
            rsx! {
                div {class:"sa-history",
                    canvas {width,height,role:"img",aria_label:"Spectrogram history, newest at top",onmounted:mounted,
                        onclick:move |event|{
                            let event=event.as_web_event();
                            if let Some(element)=event.target().and_then(|t|t.dyn_into::<web_sys::Element>().ok()){
                                let bounds=element.get_bounding_client_rect();
                                let ratio=(f64::from(event.client_y())-bounds.top())/bounds.height();
                                let trace=1.+(ratio*f64::from(height)).floor();
                                send.call(InspectCommand::Trace(trace.clamp(1.,f64::from(height))));
                            }
                        }
                    }
                    div {top:"{top(selected)}%"}
                    i {top:"{top(marker)}%",left:"{left}%"}
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Sample {
    at: f64,
    watts: Option<f64>,
    title: String,
}
#[derive(Deserialize)]
struct Timeline {
    first: f64,
    end: f64,
    half: f64,
    at: f64,
    peak: f64,
    selected: u32,
    peak_label: String,
    window: String,
    start: String,
    time: String,
    stop: String,
    samples: Vec<Sample>,
}
crate::instrument_view!(SignalTimeline, Timeline, InspectCommand, timeline);

fn timeline(v: &Timeline, send: Callback<InspectCommand>) -> Element {
    let first = v.first;
    let span = v.end - first;
    let x = |ps: f64| 1000. * (ps - first) / span;
    let y = |watts: f64| (-172.0_f64).mul_add(watts / if v.peak > 0. { v.peak } else { 1. }, 186.);
    let start = x(v.at - v.half);
    rsx! {
        div {class:"receiver-row",
            b {"Power vs time"}
            span {"Peak {v.peak_label}"}
            strong {"Window {v.window}"}
        }
        div {class:"receiver-grid sa-timeline",
            svg {view_box:"0 0 1000 200",preserve_aspect_ratio:"none",role:"img","aria-label":"Average power by acquisition time",
                onclick:move |event|{
                    let event=event.as_web_event();
                    if let Some(svg)=event.target().and_then(|t|t.dyn_into::<web_sys::Element>().ok())
                        .and_then(|node|node.closest("svg").ok().flatten()) {
                        let bounds=svg.get_bounding_client_rect();
                        let fraction=(f64::from(event.client_x())-bounds.left())/bounds.width();
                        send.call(InspectCommand::TimePs(span.mul_add(fraction,first).round()));
                    }
                },
                rect {class:"sa-window",x:start,width:x(v.at+v.half)-start,height:200}
                for (index,sample) in (1u32..).zip(&v.samples) {
                    if let Some(watts)=sample.watts {
                        g {
                            if let Some(prior)=v.samples.get(index as usize).filter(|p| sample.at-p.at<=v.half*2.) {
                                if let Some(value)=prior.watts {
                                    path {d:"M{x(prior.at)} {y(value)}L{x(sample.at)} {y(watts)}"}
                                }
                            }
                            circle {cx:x(sample.at),cy:y(watts),r:if index==v.selected {8}else{4},"data-selected":(index==v.selected).to_string(),
                                title {"{sample.title}"}
                            }
                        }
                    }
                }
                line {x1:x(v.at),x2:x(v.at),y1:0,y2:200}
            }
        }
        div {class:"receiver-row",span {"{v.start}"} strong {"Trace {v.selected} · {v.time}"} span {"{v.stop}"}}
    }
}
