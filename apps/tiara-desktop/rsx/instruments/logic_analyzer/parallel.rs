use crate::instruments::digital::DigitalKey;
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

use super::PanelCommand;

struct Snapshot<'a> {
    config: &'a Config,
    missing: Option<String>,
    start: usize,
    count: usize,
    events: &'a [Word],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Config {
    pub(super) lanes: Vec<usize>,
    pub(super) clock: Option<usize>,
    pub(super) falling: bool,
    pub(super) inverted: bool,
    pub(super) msb_first: bool,
    pub(super) radix: u8,
}

#[derive(Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Word {
    pub(super) at_ps: f64,
    pub(super) bits: String,
    pub(super) value: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Edit {
    Clock(Option<usize>),
    Falling(bool),
    Inverted(bool),
    MsbFirst(bool),
    Radix(u8),
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The event bridge requires explicit command suffixes"
)]
enum Action {
    ConfigureCommand { patch: Edit },
    OpenCommand { open: bool },
    WidthCommand { width: usize },
    AssignCommand { index: usize, lane: usize },
    PageCommand { offset: usize },
    LocateCommand { at: f64 },
    ExportCommand,
}

fn render(view: &Snapshot<'_>, send: Callback<Action>) -> Element {
    let c = view.config;
    let width = c.lanes.len();
    let edit = move |patch| send.call(Action::ConfigureCommand { patch });
    let start = view.start;
    rsx! {
        details { class: "parallel-decode", ontoggle: move |event| {
            if let Some(node) = event.as_web_event().target().and_then(|n| n.dyn_into::<web_sys::Element>().ok()) {
                send.call(Action::OpenCommand {open:node.has_attribute("open")});
            }
        },
            summary { "Parallel decoder · {width} bits" }
            div {class:"parallel-fields",
                label {"Width"
                    select {value:"{width}", onchange: move |event| {
                        if let Ok(width) = event.value().parse() { send.call(Action::WidthCommand {width}); }
                    },
                        for i in 1..=16 {option {value:"{i}", selected:i == width, "{i}"}}
                    }
                }
                label {"Sample clock"
                    select {onchange: move |event| edit(Edit::Clock(event.value().parse().ok())),
                        option {value:"", selected:c.clock.is_none(), "On change"}
                        for i in 0..16 {option {value:"{i}", selected:c.clock == Some(i), "D{i}"}}
                    }
                }
                label {"Sample edge"
                    select {disabled:c.clock.is_none(), value:u8::from(c.falling).to_string(),
                        onchange:move |event| edit(Edit::Falling(event.value() == "1")),
                        option {value:"0","Rising"} option {value:"1","Falling"}
                    }
                }
                label {"Bit order"
                    select {value:u8::from(c.msb_first).to_string(), onchange:move |event| edit(Edit::MsbFirst(event.value() == "1")),
                        option {value:"0","LSB first"} option {value:"1","MSB first"}
                    }
                }
                label {"Data polarity"
                    select {value:u8::from(c.inverted).to_string(), onchange:move |event| edit(Edit::Inverted(event.value() == "1")),
                        option {value:"0","Normal"} option {value:"1","Inverted"}
                    }
                }
                label {"Radix"
                    select {value:"{c.radix}", onchange:move |event| {
                        if let Ok(radix) = event.value().parse() { edit(Edit::Radix(radix)); }
                    },
                        option {value:"2","Binary"} option {value:"8","Octal"} option {value:"10","Decimal"} option {value:"16","Hex"}
                    }
                }
            }
            div {class:"parallel-fields",
                for (index, selected) in c.lanes.iter().copied().enumerate() {
                    label {"Bit " {(if c.msb_first {width-index-1} else {index}).to_string()}
                        select {value:"{selected}", onchange:move |event| {
                            if let Ok(lane) = event.value().parse() {send.call(Action::AssignCommand {index,lane});}
                        },
                            for i in 0..16 {option {value:"{i}", selected:i == selected, "D{i}"}}
                        }
                    }
                }
            }
            if view.missing.is_none() {small {"Capture a trace to decode it."}}
            else if let Some(missing) = view.missing.as_ref().filter(|s| !s.is_empty()) {
                small {"Connect and enable {missing}."}
            } else {
                div {class:"logic-actions",
                    small {"{view.count} events · Select a time to move cursor A."}
                    DigitalKey {label:"Previous", disabled:start==0, onpress:move |()| send.call(Action::PageCommand{offset:start.saturating_sub(32)})}
                    DigitalKey {label:"Next", disabled:view.count<=start+32, onpress:move |()| send.call(Action::PageCommand{offset:start+32})}
                    DigitalKey {label:"Export events", disabled:view.count==0, onpress:move |()| send.call(Action::ExportCommand)}
                }
                table {aria_label:"Parallel events",
                    thead {tr {th {"Time (ps)"} th {"Bits"} th {"Value"}}}
                    tbody {
                        for word in view.events {
                            {
                                let at=word.at_ps;
                                rsx! {tr {
                                    td {button {r#type:"button", onclick:move |_| send.call(Action::LocateCommand{at}), "{at}"}}
                                    td {"{word.bits}"} td {"{word.value}"}
                                }}
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            lanes: vec![0, 1],
            clock: None,
            falling: false,
            inverted: false,
            msb_first: false,
            radix: 16,
        }
    }
}

impl Config {
    fn edit(&mut self, action: Action) {
        match action {
            Action::ConfigureCommand { patch } => match patch {
                Edit::Clock(value) => self.clock = value,
                Edit::Falling(value) => self.falling = value,
                Edit::Inverted(value) => self.inverted = value,
                Edit::MsbFirst(value) => self.msb_first = value,
                Edit::Radix(value) => self.radix = value,
            },
            Action::WidthCommand { width } => {
                self.lanes.truncate(width);
                for index in 0..16 {
                    if self.lanes.len() == width {
                        break;
                    }
                    if !self.lanes.contains(&index) {
                        self.lanes.push(index);
                    }
                }
            }
            Action::AssignCommand { index, lane } => {
                if let Some(other) = self.lanes.iter().position(|&i| i == lane) {
                    self.lanes.swap(other, index);
                }
                self.lanes[index] = lane;
            }
            _ => unreachable!(),
        }
    }
}

pub(super) fn panel(model: &super::Snapshot, reply: Callback<PanelCommand>) -> Element {
    let source = use_context::<Signal<super::Snapshot>>();
    let mut config = use_signal(Config::default);
    let mut open = use_signal(|| false);
    let mut offset = use_signal(|| 0_usize);
    let words = use_memo(move || {
        if open()
            && let Some(capture) = &source.read().capture
        {
            return config.read().decode(&capture.channels);
        }
        Vec::new()
    });
    let send = use_callback(move |action| match action {
        Action::OpenCommand { open: visible } => open.set(visible),
        Action::PageCommand { offset: page } => offset.set(page),
        Action::LocateCommand { at } => {
            let response = source.peek().locate(at);
            if let Some(command) = response {
                reply.call(command);
            }
        }
        Action::ExportCommand => {
            let header = format!("time_ps,bits,value_base_{}", config.peek().radix);
            let rows = words
                .peek()
                .iter()
                .map(|w| (w.at_ps, w.bits.clone(), w.value.clone()))
                .collect();
            reply.call(PanelCommand::ExportCommand { header, rows });
        }
        edit => {
            config.write().edit(edit);
            offset.set(0);
        }
    });
    let config = config.read();
    let missing = model.capture.as_ref().map(|capture| {
        config
            .lanes
            .iter()
            .copied()
            .chain(config.clock)
            .filter(|&i| capture.channels.get(i).is_none_or(Vec::is_empty))
            .map(|i| format!("D{i}"))
            .collect::<Vec<_>>()
            .join(", ")
    });
    let words = words.read();
    let count = words.len();
    let start = if offset() < count { offset() } else { 0 };
    render(
        &Snapshot {
            config: &config,
            missing,
            start,
            count,
            events: &words[start..(start + 32).min(count)],
        },
        send,
    )
}
