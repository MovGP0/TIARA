use crate::instruments::digital::{DigitalKey, NumberField};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(SerialDecoder, Snapshot, Action, render);

#[derive(Deserialize)]
struct Snapshot {
    disabled: bool,
    protocols: Vec<(String, String)>,
    missing: String,
    serial: Option<Serial>,
    captured: bool,
    start: usize,
    count: usize,
    events: Vec<Event>,
}

#[derive(Deserialize)]
struct Event {
    start: f64,
    end: f64,
    kind: String,
    details: String,
    status: String,
}

#[derive(Deserialize)]
struct Serial {
    bus: Bus,
    summary: String,
    on: String,
    compare: String,
    value: f64,
    min: f64,
    max: f64,
    qualifiers: Vec<(String, String)>,
    used: Vec<usize>,
}

#[derive(Deserialize)]
#[serde(
    tag = "protocol",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Bus {
    Uart {
        rx: Option<usize>,
        tx: Option<usize>,
        inverted: bool,
        parity: String,
        stop_halves: u8,
        baud: f64,
        width: f64,
        lsb: bool,
    },
    I2c {
        clock: usize,
        data: usize,
    },
    Spi {
        clock: usize,
        mosi: Option<usize>,
        miso: Option<usize>,
        select: Option<usize>,
        active_low: bool,
        timeout_ps: f64,
        width: f64,
        lsb: bool,
        falling: bool,
    },
    Can {
        input: usize,
        baud: f64,
        sample_percent: f64,
    },
    Lin {
        input: usize,
        baud: f64,
        length: f64,
        enhanced: bool,
    },
    FlexRay {
        input: usize,
        channel_b: bool,
        baud: f64,
    },
    I2s {
        clock: usize,
        ws: usize,
        data: usize,
        alignment: String,
        width: f64,
        falling: bool,
    },
}

impl Bus {
    const fn protocol(&self) -> &'static str {
        match self {
            Self::Uart { .. } => "uart",
            Self::I2c { .. } => "i2c",
            Self::Spi { .. } => "spi",
            Self::Can { .. } => "can",
            Self::Lin { .. } => "lin",
            Self::FlexRay { .. } => "flexRay",
            Self::I2s { .. } => "i2s",
        }
    }
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum Lane {
    Rx,
    Tx,
    Clock,
    Data,
    Mosi,
    Miso,
    Select,
    Input,
    Ws,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Edit {
    Inverted(bool),
    Parity(String),
    StopHalves(u8),
    ActiveLow(bool),
    TimeoutPs(f64),
    ChannelB(bool),
    Baud(f64),
    SamplePercent(f64),
    Length(f64),
    Enhanced(bool),
    Alignment(String),
    Width(f64),
    Lsb(bool),
    Falling(bool),
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The event bridge requires explicit command suffixes"
)]
enum Action {
    ProtocolCommand { protocol: String },
    AssignCommand { key: Lane, lane: Option<usize> },
    ConfigureCommand { patch: Edit },
    ArmCommand { on: String },
    CompareCommand { compare: String },
    ValueCommand { value: f64 },
    PageCommand { offset: usize },
    LocateCommand { at: f64 },
}

fn render(view: &Snapshot, send: Callback<Action>) -> Element {
    let protocol = view.serial.as_ref().map_or("", |s| s.bus.protocol());
    let summary = view.serial.as_ref().map_or("Off", |s| s.summary.as_str());
    rsx! {
        details {class:"parallel-decode",
            summary {"Serial decoder · {summary}"}
            fieldset {class:"parallel-fields",aria_label:"Serial configuration",disabled:view.disabled,
                label {"Protocol"
                    select {value:"{protocol}",onchange:move |event| send.call(Action::ProtocolCommand{protocol:event.value()}),
                        option {value:"", "Off"}
                        for (id,name) in &view.protocols {option {value:"{id}",selected:id==protocol,"{name}"}}
                    }
                }
                if let Some(serial)=&view.serial {{inputs(serial,send)}}
            }
            if let Some(serial)=&view.serial {
                if matches!(serial.bus,Bus::Can{..}) && serial.on=="data" {
                    small {"Compare the first four payload bytes or all bytes of a shorter frame, most significant byte first."}
                }
                if !view.missing.is_empty() {small {"Connect and enable {view.missing}."}}
                else if !view.captured {small {"Use Run or Single to acquire " if serial.on=="observe" {"a trace"} else {"matching traffic"} "."}}
                else {{events(view,send)}}
            }
        }
    }
}

fn events(view: &Snapshot, send: Callback<Action>) -> Element {
    let start = view.start;
    rsx! {
        div {class:"logic-actions",
            small {"{view.count} " if view.count==1 {"event"} else {"events"} " · Select an end time to move cursor A."}
            DigitalKey {label:"Previous page",disabled:start==0,onpress:move |()|send.call(Action::PageCommand{offset:start.saturating_sub(32)})}
            DigitalKey {label:"Next page",disabled:view.count<=start+32,onpress:move |()|send.call(Action::PageCommand{offset:start+32})}
        }
        table {aria_label:"Serial events",
            thead {tr {th {"End (ps)"} th {"Event"} th {"Details"} th {"Status"}}}
            tbody {
                for event in &view.events {
                    {
                        let at=event.end;
                        rsx! {tr {
                            td { button {r#type:"button",title:"Start {event.start} ps",onclick:move |_|send.call(Action::LocateCommand{at}), "{at}"} }
                            td {"{event.kind}"} td {"{event.details}"} td {"{event.status}"}
                        }}
                    }
                }
            }
        }
    }
}

fn choice(
    label: &str,
    value: &str,
    options: &[(&str, &str)],
    change: impl Fn(String) + 'static,
) -> Element {
    rsx! {
        label {"{label}"
            select {value:"{value}",onchange:move |event|change(event.value()),
                for (id,name) in options.iter().copied() {option {value:"{id}",selected:id==value,"{name}"}}
            }
        }
    }
}

fn bus_fields(s: &Serial, send: Callback<Action>) -> Element {
    let update = move |patch| send.call(Action::ConfigureCommand { patch });
    let lane = |key, label, selected, optional| lane_field(s, send, key, label, selected, optional);
    let integer =
        |label, value, min, max, patch| integer_field(send, label, value, min, max, patch);
    let toggle = |label, value, off, on, patch| toggle_field(send, label, value, off, on, patch);
    match &s.bus {
        Bus::Uart {
            rx,
            tx,
            inverted,
            parity,
            stop_halves,
            baud,
            width,
            lsb,
        } => rsx! {
            {lane(Lane::Rx,"RX",*rx,tx.is_some().then_some("Off"))}
            {lane(Lane::Tx,"TX",*tx,rx.is_some().then_some("Off"))}
            {toggle("Polarity",*inverted,"Idle high","Idle low",Edit::Inverted)}
            {choice("Parity",parity,&[("none","None"),("even","Even"),("odd","Odd")],move |v|update(Edit::Parity(v)))}
            {choice("Stop bits",&stop_halves.to_string(),&[("2","1"),("3","1.5"),("4","2")],move |v|if let Ok(n)=v.parse(){update(Edit::StopHalves(n));})}
            {integer("Baud",*baud,1.,1e8,Edit::Baud)}
            {integer("Word bits",*width,5.,9.,Edit::Width)}
            {toggle("Bit order",*lsb,"MSB first","LSB first",Edit::Lsb)}
        },
        Bus::I2c { clock, data } => rsx! {
            {lane(Lane::Clock,"SCL",Some(*clock),None)}
            {lane(Lane::Data,"SDA",Some(*data),None)}
        },
        Bus::Spi {
            clock,
            mosi,
            miso,
            select,
            active_low,
            timeout_ps,
            width,
            lsb,
            falling,
        } => rsx! {
            {lane(Lane::Clock,"SCLK",Some(*clock),None)}
            {lane(Lane::Mosi,"MOSI",*mosi,miso.is_some().then_some("Off"))}
            {lane(Lane::Miso,"MISO",*miso,mosi.is_some().then_some("Off"))}
            {lane(Lane::Select,"Chip select",*select,Some("Timeout"))}
            if select.is_some() {{toggle("CS active",*active_low,"High","Low",Edit::ActiveLow)}}
            else {{integer("Timeout (ps)",*timeout_ps,1.,9_007_199_254_740_991.,Edit::TimeoutPs)}}
            {integer("Word bits",*width,1.,32.,Edit::Width)}
            {toggle("Bit order",*lsb,"MSB first","LSB first",Edit::Lsb)}
            {toggle("Sampling edge",*falling,"Rising","Falling",Edit::Falling)}
        },
        Bus::Can {
            input,
            baud,
            sample_percent,
        } => rsx! {
            {lane(Lane::Input,"Bus input",Some(*input),None)}
            {integer("Baud",*baud,1.,1e6,Edit::Baud)}
            {integer("Sample (%)",*sample_percent,5.,95.,Edit::SamplePercent)}
        },
        Bus::Lin {
            input,
            baud,
            length,
            enhanced,
        } => rsx! {
            {lane(Lane::Input,"Bus input",Some(*input),None)}
            {integer("Baud",*baud,1.,20000.,Edit::Baud)}
            {integer("Data bytes",*length,1.,8.,Edit::Length)}
            {toggle("Checksum",*enhanced,"Classic","Enhanced",Edit::Enhanced)}
        },
        Bus::FlexRay {
            input,
            channel_b,
            baud,
        } => rsx! {
            {lane(Lane::Input,"Bus input",Some(*input),None)}
            {toggle("Channel",*channel_b,"A","B",Edit::ChannelB)}
            {choice("Rate",&baud.to_string(),&[("2500000","2.5 Mbps"),("5000000","5 Mbps"),("10000000","10 Mbps")],move |v|if let Ok(n)=v.parse(){update(Edit::Baud(n));})}
        },
        Bus::I2s {
            clock,
            ws,
            data,
            alignment,
            width,
            falling,
        } => rsx! {
            {lane(Lane::Clock,"SCLK",Some(*clock),None)}
            {lane(Lane::Ws,"Word select",Some(*ws),None)}
            {lane(Lane::Data,"Serial data",Some(*data),None)}
            {choice("Alignment",alignment,&[("i2s","I²S"),("left","Left justified"),("right","Right justified")],move |v|update(Edit::Alignment(v)))}
            {integer("Word bits",*width,1.,32.,Edit::Width)}
            {toggle("Sampling edge",*falling,"Rising","Falling",Edit::Falling)}
        },
    }
}

fn lane_field(
    s: &Serial,
    send: Callback<Action>,
    key: Lane,
    label: &str,
    selected: Option<usize>,
    optional: Option<&str>,
) -> Element {
    rsx! {
        label { "{label}"
            select { onchange: move |event| send.call(Action::AssignCommand { key, lane: event.value().parse().ok() }),
                if let Some(text) = optional { option { value: "", selected: selected.is_none(), "{text}" } }
                for i in 0..16 { option { value: "{i}", selected: selected == Some(i), disabled: selected.is_none() && s.used.contains(&i), "D{i}" } }
            }
        }
    }
}

fn integer_field(
    send: Callback<Action>,
    label: &'static str,
    value: f64,
    min: f64,
    max: f64,
    patch: fn(f64) -> Edit,
) -> Element {
    rsx! {
        NumberField { label, value, min, max, oncommit: move |v| send.call(Action::ConfigureCommand { patch: patch(v) }) }
    }
}

fn toggle_field(
    send: Callback<Action>,
    label: &str,
    value: bool,
    off: &str,
    on: &str,
    patch: fn(bool) -> Edit,
) -> Element {
    choice(
        label,
        if value { "true" } else { "false" },
        &[("false", off), ("true", on)],
        move |v| {
            send.call(Action::ConfigureCommand {
                patch: patch(v == "true"),
            });
        },
    )
}

fn inputs(s: &Serial, send: Callback<Action>) -> Element {
    rsx! {
        {bus_fields(s,send)}
        label {"Arm on"
            select {value:"{s.on}",onchange:move |event|send.call(Action::ArmCommand{on:event.value()}),
                for (id,name) in &s.qualifiers {option {value:"{id}",selected:*id==s.on,"{name}"}}
            }
        }
        if matches!(s.on.as_str(),"left"|"right") {
            {choice("Compare",&s.compare,&[("equal","Equal"),("less","Less than"),("greater","Greater than")],move |compare|send.call(Action::CompareCommand{compare}))}
        }
        if matches!(s.on.as_str(),"address"|"identifier"|"data"|"rx"|"tx"|"mosi"|"miso"|"left"|"right") {
            NumberField {label:"Value (dec)",value:s.value,min:s.min,max:s.max,oncommit:move |value|send.call(Action::ValueCommand{value})}
        }
    }
}
