mod camera;
mod editor;
mod size;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

type Point = [f64; 2];
#[derive(Deserialize)]
struct Part {
    reference: String,
    value: String,
    placed: bool,
}
#[derive(Deserialize)]
struct Selected {
    footprint: String,
    fpl: Option<Source>,
    at: Option<Point>,
    rotation: f64,
}
#[derive(Deserialize)]
struct Source {
    origin: String,
    library: String,
    record: usize,
}
#[derive(Deserialize)]
struct Track {
    net: String,
    layer: Option<String>,
    start: Point,
    end: Point,
}
impl Track {
    fn side(&self) -> &'static str {
        if self.layer.as_deref() == Some("back") {
            "Back"
        } else {
            "Front"
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent editor modes and backend capabilities"
)]
struct Board {
    name: String,
    dirty: bool,
    message: Option<String>,
    can_undo: bool,
    can_redo: bool,
    can_back_annotate: bool,
    topola_available: bool,
    unavailable: String,
    busy: bool,
    error: String,
    proposal: bool,
    review: bool,
    placing: bool,
    routing: bool,
    tool: String,
    hint: String,
    legends: usize,
    parts: Vec<Part>,
    reference: Option<String>,
    selected: Option<Selected>,
    tracks: Vec<Track>,
    track: Option<usize>,
    width: Option<String>,
    copper: String,
    nets: Vec<String>,
    net: String,
    layers: usize,
    grid: String,
    trace: String,
    clearance: String,
    issues: Vec<String>,
    diagnostics: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Command {
    Select,
    Route,
    Text,
    Undo,
    Redo,
    Rules,
    Annotate,
    AutoPlace,
    Builtin,
    Topola,
    ClearTracks,
    Viewer,
    Save,
    SaveAs,
    Print,
    Export,
    SaveTemplate,
    Place,
    Rotate,
    Unplace,
    EditTrack,
    RemoveTrack,
    Inspect(usize),
    Component(String),
    Layer(String),
    Net(String),
    Track(Option<usize>),
    Point(Point),
    Pad(editor::PadEvent),
    SelectText(Option<usize>),
    PlaceText(editor::TextDraft),
    InspectDone,
    Escape,
    Key(editor::KeyEvent),
    Committed(editor::CommittedEvent),
    Proposed(editor::ProposedEvent),
    ToggleLegend { layer: String, checked: bool },
    Moved { reference: String, at: Point },
}

crate::instrument_view!(PcbBoard, Board, Command, render);

fn status(b: &Board) -> String {
    if b.proposal {
        return "Review the proposed routes. Esc discards them.".into();
    }
    if b.review {
        return "Inspecting design rules · Esc returns to editing.".into();
    }
    if !b.hint.is_empty() {
        return b.hint.clone();
    }
    match b.tool.as_str() {
        "select" => {
            "Drag parts to move. Select a pad to highlight its net. Drag the board to pan.".into()
        }
        "text" => "Click to place the text on the board. Esc cancels.".into(),
        "place" => format!(
            "Click the board to place {}. Esc cancels.",
            b.reference.as_deref().unwrap_or_default()
        ),
        _ if b.routing => format!(
            "Click to add a bend or select a second pad on {}. Esc cancels.",
            b.net
        ),
        _ => "Select the starting pad for the trace. Esc cancels.".into(),
    }
}

fn render(b: &Board, send: Callback<Command>) -> Element {
    let placed = b.parts.iter().filter(|p| p.placed).count();
    let preview = b.proposal || b.review || b.placing;
    let message = if b.busy {
        "Working…"
    } else {
        b.message.as_deref().unwrap_or_default()
    };
    rsx! {
        h2 { "{b.name}" if b.dirty {span {"Unsaved"}} }
        fieldset {class:"pcb-controls",disabled:b.busy,
            {toolbar(b,send,preview,placed<b.parts.len())}
            div {class:"pcb-main",
                div {"data-rsx-slot":"canvas"}
                if preview {div {"data-rsx-slot":"preview"}} else {
                    div {class:"pcb-inspector",
                        div {"data-rsx-slot":"legends"}
                        section {hidden:b.routing,
                            h3 {"Board " span {"mm"}}
                            fieldset {disabled:b.routing,
                                div {"data-rsx-slot":"size"}
                                small {"{b.layers} copper layer" if b.layers!=1 {"s"} " · {b.grid} mm grid"}
                                button {onclick:move |_|send.call(Command::SaveTemplate),"Save template…"}
                                small {"Includes size, routing defaults and classes. Net assignments stay in this project."}
                            }
                        }
                        {components(b,send,placed)}
                        {copper(b,send)}
                        section {
                            h3 {"Problems " span {"{b.issues.len()}"}}
                            if b.issues.is_empty(){ small {"No reported problems."} } else {
                                ul {for (idx, issue) in b.issues.iter().enumerate(){
                                    li {if idx<b.diagnostics && !b.routing {
                                        button {class:"pcb-problem",title:"Inspect this problem in DRC",onclick:move |_|send.call(Command::Inspect(idx)),"{issue}"}
                                    }else{"{issue}"}}
                                }}
                            }
                        }
                    }
                }
            }
        }
        if !b.error.is_empty(){p {class:"dialog-error",role:"alert","{b.error}"}}
        footer {span {role:"status","{status(b)}"} span {"{message}"}}
    }
}

fn toolbar(b: &Board, send: Callback<Command>, preview: bool, unplaced: bool) -> Element {
    let routing = b.routing;
    let full = b.legends >= 1024;
    let select = b.tool == "select";
    let route = b.tool == "route";
    let text = b.tool == "text";
    rsx! {
        fieldset {class:"pcb-toolbar",disabled:preview,
            button {"data-command":"select",aria_pressed:"{select}",onclick:move |_|send.call(Command::Select),"Select"}
            button {aria_pressed:"{route}",onclick:move |_|send.call(Command::Route),"Route"}
            button {disabled:routing||full,aria_pressed:"{text}",
                title:if full {"The board already has 1,024 text items."}else{"Add silkscreen or assembly text"},
                onclick:move |_|send.call(Command::Text),"Text…"}
            i {}
            button {disabled:!routing && !b.can_undo,onclick:move |_|send.call(Command::Undo),"Undo"}
            button {disabled:routing || !b.can_redo,onclick:move |_|send.call(Command::Redo),"Redo"}
            i {}
            button {disabled:routing,title:"Edit board rules and net widths (F4)","aria-keyshortcuts":"F4",onclick:move |_|send.call(Command::Rules),"Net Editor…"}
            button {"data-command":"drc",disabled:routing,title:"Check design rules (F7)","aria-keyshortcuts":"F7",onclick:move |_|send.call(Command::Inspect(0)),"DRC…"}
            button {disabled:routing || !b.can_back_annotate,onclick:move |_|send.call(Command::Annotate),"Back-annotate…"}
            button {disabled:routing || !unplaced,title:"Place remaining components",onclick:move |_|send.call(Command::AutoPlace),"Auto-place"}
            button {disabled:routing || unplaced,title:"Keep existing copper and preview routes for selected nets",onclick:move |_|send.call(Command::Builtin),"Auto-route"}
            button {disabled:!b.unavailable.is_empty(),title:if b.unavailable.is_empty() {"Preview external Topola routes on the selected face"}else{b.unavailable.as_str()},
                onclick:move |_|send.call(Command::Topola),"Topola…"}
            button {disabled:routing || b.tracks.is_empty(),onclick:move |_|send.call(Command::ClearTracks),"Clear tracks"}
            span {class:"toolbar-spacer"}
            button {disabled:routing,title:"Open PCB Viewer (F3)","aria-keyshortcuts":"F3",onclick:move |_|send.call(Command::Viewer),"3D view…"}
            button {disabled:routing,onclick:move |_|send.call(Command::Save),"Save"}
            button {disabled:routing,onclick:move |_|send.call(Command::SaveAs),"Save as…"}
            button {disabled:routing,title:"Print board layers (Ctrl+P)","aria-keyshortcuts":"Control+P",onclick:move |_|send.call(Command::Print),"Print…"}
            button {disabled:routing,class:"primary",onclick:move |_|send.call(Command::Export),"Export KiCad…"}
        }
    }
}

fn xy([x, y]: Point) -> String {
    format!("{x:.3}, {y:.3} mm")
}

fn components(b: &Board, send: Callback<Command>, placed: usize) -> Element {
    let reference = b.reference.as_deref().unwrap_or_default();
    let moving = b.tool == "place";
    rsx! {
        section {hidden:b.routing,
            h3 {"Components " span {"{placed} of {b.parts.len()} placed"}}
            select {aria_label:"Component",value:"{reference}",disabled:b.routing,onchange:move |e|send.call(Command::Component(e.value())),
                for part in &b.parts {
                    option {value:"{part.reference}",selected:reference==part.reference,
                        "{part.reference} · {part.value}" if !part.placed {" (unplaced)"}
                    }
                }
            }
            if let Some(part)=&b.selected {
                small {"{part.footprint}"}
                if let Some(source)=&part.fpl {
                    small {
                        {match source.origin.as_str() {"installation"=>"Installation","catalog"=>"User catalog",_=>"Session"}}
                        " · {source.library} · record {source.record}"
                    }
                }
                small {{part.at.map_or_else(||"Unplaced".to_owned(),xy)} " · {part.rotation}°"}
                fieldset {disabled:b.routing,class:"pcb-row",
                    button {aria_pressed:"{moving}",onclick:move |_|send.call(Command::Place),if part.at.is_some() {"Move"}else{"Place"}}
                    button {onclick:move |_|send.call(Command::Rotate),"Rotate 90°"}
                    button {disabled:part.at.is_none(),onclick:move |_|send.call(Command::Unplace),"Unplace"}
                }
            }
        }
    }
}

fn copper(b: &Board, send: Callback<Command>) -> Element {
    let count = b.tracks.len();
    let track = b.track.map_or_else(String::new, |idx| idx.to_string());
    rsx! {
        section {
            h3 {"Copper " span {"{count} track" if count!=1 {"s"}}}
            if b.layers>1 {
                div {class:"pcb-layers",role:"group",aria_label:"Routing layer",
                    for (side,label) in [("front","Front"),("back","Back")]{
                        button {disabled:b.routing,aria_pressed:"{b.copper==side}",class:"{side}",onclick:move |_|send.call(Command::Layer(side.into())),"{label}"}
                    }
                }
            }
            select {aria_label:"Highlight net",value:"{b.net}",disabled:b.routing,onchange:move |e|send.call(Command::Net(e.value())),
                option {value:"",selected:b.net.is_empty(),"All nets"}
                for name in &b.nets {option {value:"{name}",selected:&b.net==name,"{name}"}}
            }
            small {"{b.trace} mm trace · {b.clearance} mm clearance"}
            if b.copper=="back" {small {"Back routes connect plated through-hole pads."}}
            if b.topola_available && !b.unavailable.is_empty() && !b.routing {small {"{b.unavailable}"}}
            if b.tool=="route" {div {"data-rsx-slot":"route"}} else if count>0 {
                select {aria_label:"Select track",value:"{track}",onchange:move |e|send.call(Command::Track(e.value().parse().ok())),
                    option {value:"",selected:b.track.is_none(),"Select track…"}
                    for (idx,item) in b.tracks.iter().enumerate(){
                        if b.net.is_empty() || b.net==item.net {
                            option {value:"{idx}",selected:b.track==Some(idx),
                                "{item.net} · {item.side()} · #{idx + 1} · {xy(item.start)} → {xy(item.end)}"
                            }
                        }
                    }
                }
            }
            if let Some(selected)=b.track.and_then(|idx|b.tracks.get(idx)){
                small {"Selected track · {selected.side()} · " {b.width.as_deref().unwrap_or_default()} " mm"}
                button {onclick:move |_|send.call(Command::EditTrack),"Edit bends…"}
                button {onclick:move |_|send.call(Command::RemoveTrack),"Remove selected track"}
            }
            if b.routing {button {onclick:move |_|send.call(Command::Select),"Cancel route"}}
        }
    }
}
