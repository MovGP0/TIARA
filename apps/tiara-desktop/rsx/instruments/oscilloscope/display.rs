//! The main graticule, acquisition overlays and synchronized secondary panes.
use dioxus::prelude::*;
use serde::Deserialize;
use std::fmt::Write as _;

crate::instrument_view!(ScopeDisplay, Display, (), render);
crate::instrument_view!(ScopePanes, Panes, (), panes);

#[derive(Deserialize)]
struct Trace {
    channel: String,
    line: String,
    path: bool,
}
#[derive(Deserialize)]
struct Trail {
    channel: String,
    d: String,
    stroke: String,
    opacity: f64,
}
#[derive(Deserialize)]
struct Samples {
    stored: bool,
    dots: bool,
    intensity: f64,
    traces: Vec<Trace>,
    trails: Vec<Trail>,
}

fn samples(group: &Samples) -> Element {
    rsx! {
        g { class: if group.stored {"scope-reference"} else {"scope-samples"}, opacity:"{group.intensity}",
            for trail in &group.trails {
                path { class:"vi-trace", "data-channel":"{trail.channel}", d:"{trail.d}",
                    style:"stroke:{trail.stroke};stroke-width:2",opacity:"{trail.opacity}" }
            }
            for trace in &group.traces {
                if trace.path || group.dots {
                    path { class:"vi-trace", "data-channel":"{trace.channel}", stroke_linecap:"round", fill:"none",
                        d: if trace.path {trace.line.clone()} else {format!("M{}h0.01",trace.line.replace(' ',"h0.01M"))} }
                } else {
                    polyline { class:"vi-trace","data-channel":"{trace.channel}", points:"{trace.line}" }
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Search {
    hits: Vec<f64>,
    at: f64,
    start: Option<f64>,
}
#[derive(Deserialize)]
struct Mask {
    low: String,
    high: String,
    failure: Option<String>,
}
#[derive(Deserialize)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}
#[derive(Deserialize)]
struct Cursor {
    index: usize,
    x: f64,
    y: f64,
}
#[derive(Deserialize)]
struct Overlay {
    search: Option<Search>,
    mask: Option<Mask>,
    histogram: Option<Area>,
    cursors: Vec<Cursor>,
}

fn overlay(data: &Overlay) -> Element {
    rsx! {
        g { class:"sa-overlay",pointer_events:"none",
            if let Some(search) = &data.search {
                g { class:"sa-hits",
                    path { d: search.hits.iter().fold(String::new(), |mut d,x| {
                        let _ = write!(d,"M{x} 0l-7 12h14Z"); d
                    }),fill:"#b8d5ea" }
                    if let Some(x) = search.start {
                        rect { x:"{x}",width:"{search.at-x}", y:"0",height:"800",fill:"#ffb751",fill_opacity:".15" }
                    }
                    path { d:"M{search.at} 0l-12 24h24ZM{search.at} 0v800",stroke:"#ffb751",fill:"#ffb751",stroke_width:"1.5" }
                }
            }
            if let Some(band) = &data.mask {
                g { fill:"none",stroke:"#f6bd60",stroke_dasharray:"5 4",
                    path { d:"{band.low}" }
                    path { d:"{band.high}" }
                    if let Some(failure) = &band.failure {
                        path { d:"{failure}",stroke:"#ff6680",stroke_dasharray:"none",stroke_width:"2" }
                    }
                }
            }
            if let Some(area) = &data.histogram {
                rect { x:"{area.x}",y:"{area.y}",width:"{area.width}",height:"{area.height}",stroke:"#64dbca",fill:"#64dbca",fill_opacity:".08" }
            }
            for c in &data.cursors {
                g { fill:if c.index==0 {"#b9edff"} else {"#ff95c6"},
                    path { d:"M{c.x} 0v800M0 {c.y}h1000",stroke:if c.index==0 {"#b9edff"} else {"#ff95c6"},stroke_dasharray:"5 4" }
                    circle { cx:"{c.x}",cy:"{c.y}",r:"8" }
                    text { x:"{c.x+10.0}",y:"{c.y-10.0}",font_size:"28", if c.index==0 {"A"} else {"B"} }
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Word {
    left: f64,
    width: f64,
    error: bool,
    text: String,
    label: bool,
}

fn word(w: &Word) -> Element {
    let color = if w.error { "#ff947d" } else { "#b1e4ff" };
    rsx! {
        g {
            title { "{w.text}" }
            rect { x:"{w.left}",y:"744",height:"24",width:"{w.width}",stroke:color,fill:"#152733",opacity:"0.88" }
            if w.label { text { x:"{w.left+4.0}",y:"763",fill:color,"{w.text}" } }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Slope {
    Rising,
    Falling,
    Either,
}
#[derive(Deserialize)]
struct Trigger {
    channel: u8,
    slope: Slope,
    value: String,
    position: f64,
    level: f64,
}
#[derive(Deserialize)]
struct Curve {
    color: String,
    label: Option<String>,
    d: Option<String>,
}
#[derive(Deserialize, PartialEq)]
enum Grid {
    Full,
    Axes,
    None,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Display {
    scale: Option<String>,
    rate: String,
    trigger: Option<Trigger>,
    grid: Grid,
    xy: bool,
    plot: Option<String>,
    zoom: Option<[f64; 2]>,
    stored: Option<Samples>,
    samples: Option<Samples>,
    refs: Vec<Curve>,
    math: Vec<Curve>,
    overlay: Option<Overlay>,
    words: Vec<Word>,
    cursors: Vec<[f64; 2]>,
    cursor_info: Vec<String>,
    channel: u8,
    measurements: Vec<[String; 2]>,
}

fn grid_paths() -> (String, String) {
    let mut grid = String::new();
    let mut ticks = String::from("M500 0v800M0 400h1000");
    for i in (0..=1000).step_by(20) {
        let _ = write!(ticks, "M{i} 393v14");
        if i <= 800 {
            let _ = write!(ticks, "M493 {i}h14");
        }
        if i % 100 == 0 {
            let _ = write!(grid, "M{i} 0v800");
            if i <= 800 {
                let _ = write!(grid, "M0 {i}h1000");
            }
        }
    }
    (grid, ticks)
}

fn time_plot(v: &Display) -> Element {
    rsx! {
        if let Some([left,right])=v.zoom {
            rect { x:"{left}",y:"0",width:"{right-left}",height:"800",fill:"#47c8fa",fill_opacity:"0.12",stroke:"#47c8fa" }
        }
        if let Some(t)=&v.trigger {
            g { class:"scope-trigger",
                path { d:"M{t.position} 0v800 M0 {t.level}h1000",stroke_dasharray:"4 6" }
                path { d:"M{t.position} 30l-16 -30h32Z M970 {t.level}l30 -16v32Z" }
            }
        }
        for r in &v.refs {
            path { class:"scope-reference",stroke:"{r.color}",fill:"none",stroke_dasharray:"5 3",d:r.d.as_deref() }
        }
        if let Some(stored)=&v.stored { {samples(stored)} }
        if let Some(live)=&v.samples { {samples(live)} }
        if !v.words.is_empty() {
            g { "aria-label":"Decoded words",font_size:"18",for w in &v.words { {word(w)} } }
        }
        if let Some(data)=&v.overlay { {overlay(data)} }
        for m in &v.math {
            if let Some(d)=&m.d {
                path { class:"scope-math",stroke:"{m.color}",fill:"none",d:"{d}" }
            }
        }
    }
}

fn render(v: &Display, _: Callback<()>) -> Element {
    let (grid, ticks) = use_hook(grid_paths);
    rsx! {
        div { class:"scope-display",
            div { class:"scope-info",
                if let Some(scale)=&v.scale { strong { "{scale}" } }
                span { "{v.rate}" }
                if let Some(t)=&v.trigger {
                    span { class:"vi-trace","data-channel":"ch{t.channel}",
                        "CH{t.channel} "
                        {match t.slope {Slope::Rising=>"↗",Slope::Falling=>"↘",Slope::Either=>"↕"}}
                        " {t.value}"
                    }
                }
                if v.stored.is_some() { span { "┄ Stored" } }
            }
            svg { view_box:"0 0 1000 800",preserve_aspect_ratio:"none",role:"img",
                "aria-label":if v.xy {"X/Y voltage plot"} else {"Voltage versus time, ten by eight divisions"},
                if v.grid==Grid::Full { path { d:grid,stroke:"#344754" } }
                if v.grid!=Grid::None { path { d:ticks,stroke:"#637b87" } }
                if v.xy { path { class:"scope-xy",d:v.plot.as_deref().unwrap_or_default(),stroke:"#8ef2bb",fill:"none" } }
                else { {time_plot(v)} }
                for (i,[x,y]) in v.cursors.iter().copied().enumerate() {
                    g { class:"scope-cursor",
                        path { d:"M{x} 0v800M0 {y}h1000",stroke_dasharray:if i==0 {"8 4"} else {"3 3"} }
                        text { x:"{(x+6.0).min(968.0)}",y:"42",if i==0 {"A"} else {"B"} }
                        text { x:"8",y:"{(y-8.0).max(32.0)}",if i==0 {"A"} else {"B"} }
                    }
                }
            }
            if v.xy && v.plot.as_deref().is_none_or(str::is_empty) {
                small { if v.plot.is_none() {"Connect and enable the X, Y and selected Z sources."} else {"All samples blanked"} }
            }
            for curves in [&v.refs,&v.math] {
                if !curves.is_empty() {
                    div { class:"scope-info",
                        for curve in curves { span { style:"color:{curve.color}", {curve.label.as_deref()} } }
                    }
                }
            }
            div { class:"scope-measurements",role:"group",aria_label:"CH{v.channel} measurements",
                for [name,value] in &v.measurements {
                    div { small { "{name}" } b { class:"vi-trace","data-channel":"ch{v.channel}","{value}" } }
                }
            }
            if !v.cursor_info.is_empty() {
                div { class:"scope-info",for label in &v.cursor_info { span { "{label}" } } }
            }
        }
    }
}

#[derive(Deserialize)]
struct Row {
    label: String,
    cells: Vec<String>,
}
#[derive(Deserialize)]
struct Xy {
    x: u8,
    y: u8,
    d: String,
}
#[derive(Deserialize)]
struct Math {
    scale: Option<String>,
    traces: Vec<Curve>,
}
#[derive(Deserialize)]
struct Panes {
    height: f64,
    samples: Option<Samples>,
    scale: Option<String>,
    xy: Option<Xy>,
    math: Option<Math>,
    table: Option<Vec<Row>>,
}
fn panes(v: &Panes, _: Callback<()>) -> Element {
    rsx! {
        if let (Some(data),Some(scale))=(&v.samples,&v.scale) {
            section { class:"scope-extra","Zoom · {scale}/div"
                svg { view_box:"0 0 1000 800",preserve_aspect_ratio:"none",style:"height:{v.height}px", role:"img","aria-label":"Enlarged interval",
                    {samples(data)}
                }
            }
        }
        if let Some(xy)=&v.xy {
            section { class:"scope-extra","X CH{xy.x} · Y CH{xy.y}"
                svg { view_box:"0 0 1000 800",preserve_aspect_ratio:"none",style:"height:{v.height}px", role:"img","aria-label":"Linked X/Y",
                    path { d:"M500 0v800M0 400h1000",stroke:"#455965" }
                    path { d:"{xy.d}",stroke:"#8ef2bb",fill:"none" }
                }
            }
        }
        if let Some(math)=&v.math {
            section { class:"scope-extra",
                if let Some(scale)=&math.scale { "Math · {scale}/div" } else {"Enable a time-domain math trace"}
                if !math.traces.is_empty() {
                    svg { view_box:"0 0 1000 800",preserve_aspect_ratio:"none",style:"height:{v.height}px", role:"img","aria-label":"Linked math",
                        path { d:"M500 0v800M0 400h1000",stroke:"#455965" }
                        for trace in &math.traces { path { fill:"none",stroke:"{trace.color}",d:trace.d.as_deref() } }
                    }
                }
            }
        }
        if let Some(rows)=&v.table {
            section { class:"scope-extra",
                table { aria_label:"Channel results",
                    thead { tr { for title in ["Source","Min","Max","Mean","RMS","Frequency"] { th { "{title}" } } } }
                    tbody {
                        for row in rows {
                            tr { th { "{row.label}" } for cell in &row.cells { td { "{cell}" } } }
                        }
                    }
                }
            }
        }
    }
}
