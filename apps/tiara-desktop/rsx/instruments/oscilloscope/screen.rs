use super::fields::{choice, list, number};
use crate::instruments::controls::key;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ScopeScreen, Editor, ScreenResponse, controller);
#[derive(Deserialize)]
struct Editor {
    height: f64,
    roll: bool,
    segments: bool,
    xy: Xy,
    screen: Screen,
}
#[derive(Deserialize, Serialize)]
struct Xy {
    enabled: bool,
    x: i8,
    y: i8,
    z: i8,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent pane visibility and appearance flags"
)]
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Screen {
    zoom: u8,
    anchor: String,
    pan: f64,
    main: bool,
    #[serde(rename = "sideXY")]
    side_xy: bool,
    math_pane: bool,
    table: bool,
    height: f64,
    grid: String,
    dots: bool,
    intensity: f64,
    scales: bool,
    persistence: f64,
    grade: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Edit {
    Zoom(u8),
    Anchor(String),
    Pan(f64),
    Main(bool),
    #[serde(rename = "sideXY")]
    SideXy(bool),
    MathPane(bool),
    Table(bool),
    Height(f64),
    Grid(String),
    Dots(bool),
    Intensity(f64),
    Scales(bool),
    Persistence(f64),
    Grade(bool),
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Axis {
    Enabled(bool),
    X(i8),
    Y(i8),
    Z(i8),
}

#[derive(Clone, Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Explicit message suffixes across the bridge"
)]
enum Command {
    ScreenCommand { patch: Edit },
    AxisCommand { patch: Axis },
    RestoreLayoutCommand,
    ClearTrailsCommand,
}

fn axes(xy: &Xy, send: Callback<Command>) -> Element {
    let source = |label, value: i8, axis: fn(i8) -> Axis, z: bool| {
        let options = z
            .then_some((-1, "None".to_owned()))
            .into_iter()
            .chain((0..4).map(|i| (i, format!("CH{}", i + 1))));
        choice(label, &value.to_string(), options, move |s| {
            if let Ok(n) = s.parse() {
                send.call(Command::AxisCommand { patch: axis(n) });
            }
        })
    };
    rsx! {
        {key("X/Y mode",Some(xy.enabled),false,send,Command::AxisCommand{patch:Axis::Enabled(!xy.enabled)})}
        {source("X source",xy.x,Axis::X,false)}
        {source("Y source",xy.y,Axis::Y,false)}
        {source("Z blanking",xy.z,Axis::Z,true)}
        small {"Each axis uses its channel scale and offset. A Z source shows points only above 0 V."}
    }
}
fn render(v: &Editor, send: Callback<Command>) -> Element {
    let s = &v.screen;
    let disabled = v.roll || v.segments;
    let persistence = [0.0, 0.001, 0.01, 0.1, 1.0, 10.0, -1.0].map(|n| {
        (
            n,
            if n < 0.0 {
                "Infinite".to_owned()
            } else if n == 0.0 {
                "Off".to_owned()
            } else {
                crate::instruments::units::reading(n, "s")
            },
        )
    });
    let edit = move |patch| send.call(Command::ScreenCommand { patch });
    let toggle = |label, enabled, patch| {
        key(
            label,
            Some(enabled),
            false,
            send,
            Command::ScreenCommand { patch },
        )
    };
    let zoom = [1, 2, 5, 10, 20, 50, 100].map(|n| {
        (
            n,
            if n == 1 {
                "Off".to_owned()
            } else {
                format!("{n}×")
            },
        )
    });
    rsx! {
        details {open:true, summary {"Time and X/Y"}
            if disabled {small {"X/Y unavailable in roll and segmented modes."}} else { {axes(&v.xy,send)} }
            if !v.roll {
                {choice("Zoom",&s.zoom.to_string(),zoom,move |value|if let Ok(n)=value.parse(){edit(Edit::Zoom(n));})}
                if s.zoom>1 {
                    {list("Expand around",&s.anchor,&["Left","Center","Trigger","Right"],move |name|edit(Edit::Anchor(name)))}
                    label {"Pan · {s.pan}%"
                        input {r#type:"range",min:"-100",max:"100",step:"0.1",value:"{s.pan}",
                            oninput:move |event|if let Ok(n)=event.value().parse(){edit(Edit::Pan(n));}}
                    }
                }
            }
        }
        details { summary {"Panes"}
            div {class:"scope-pair",
                {toggle("Main view",s.main,Edit::Main(!s.main))}
                {key("X/Y pane",Some(s.side_xy),disabled,send,Command::ScreenCommand{patch:Edit::SideXy(!s.side_xy)})}
                {toggle("Math pane",s.math_pane,Edit::MathPane(!s.math_pane))}
                {toggle("Result table",s.table,Edit::Table(!s.table))}
            }
            {number("Pane height (px)",s.height,Some(120.0),Some(600.0),false,move |n|edit(Edit::Height(n)))}
            {key("Restore layout",None,false,send,Command::RestoreLayoutCommand)}
        }
        details { summary {"Trace appearance"}
            div {class:"scope-pair",
                {toggle("Dots",s.dots,Edit::Dots(!s.dots))}
                {toggle("Scale labels",s.scales,Edit::Scales(!s.scales))}
            }
            {list("Grid",&s.grid,&["Full","Axes","None"],move |name|edit(Edit::Grid(name)))}
            label {"Intensity"
                input {r#type:"range",min:"0.05",max:"1",step:"0.05",value:"{s.intensity}",
                    oninput:move |event|if let Ok(n)=event.value().parse(){edit(Edit::Intensity(n));}}
            }
            label {"Persistence"
                select {disabled:v.roll,value:"{s.persistence}", onchange:move |event|if let Ok(n)=event.value().parse(){edit(Edit::Persistence(n));},
                    for (n,name) in &persistence {
                        option {value:"{n}",selected:n.to_bits()==s.persistence.to_bits(),"{name}"}
                    }
                }
            }
            if s.persistence!=0.0 {
                small {"Brightness follows repeated hits. Decay follows simulation time. Stop freezes the display."}
                div {class:"scope-pair",
                    {toggle("Color grade",s.grade,Edit::Grade(!s.grade))}
                    {key("Clear trails",None,false,send,Command::ClearTrailsCommand)}
                }
            }
        }
    }
}

use super::merge_patch;
use serde_json::{Value, json};

#[derive(Serialize)]
struct ScreenResponse {
    clear: bool,
    changes: Value,
}

fn controller(v: &Editor, send: Callback<ScreenResponse>) -> Element {
    let model = use_context::<Signal<Editor>>();
    let dispatch = use_callback(move |command| {
        let current = model.peek();
        let clear = matches!(command, Command::ClearTrailsCommand);
        let mut changes = json!({});
        match command {
            Command::AxisCommand { patch } => {
                let mut xy = json!(current.xy);
                merge_patch(&mut xy, patch);
                changes["xy"] = xy;
            }
            other => {
                let mut screen = json!(current.screen);
                match other {
                    Command::ScreenCommand { patch } => {
                        if matches!(patch, Edit::Anchor(_)) {
                            screen["pan"] = 0.into();
                        }
                        merge_patch(&mut screen, patch);
                    }
                    Command::RestoreLayoutCommand => merge_patch(
                        &mut screen,
                        json!({
                            "main":true,"sideXY":false,"mathPane":false,"table":false,"zoom":1,"height":current.height
                        }),
                    ),
                    _ => {}
                }
                changes["screen"] = screen;
            }
        }
        send.call(ScreenResponse { clear, changes });
    });
    render(v, dispatch)
}
