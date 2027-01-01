#[path = "decoded.rs"]
mod decoded;
pub(super) use decoded::Decoded;

use super::fields::{choice, number};
use super::trigger::{options, title};
use crate::instruments::controls::key;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ScopeBus, Editor, BusCommand, controller);

#[derive(Deserialize)]
struct Editor {
    channels: Vec<String>,
    units: Vec<String>,
    bus: Bus,
    on: Match,
    decoded: Vec<Decoded>,
}
#[derive(Clone, Copy, Deserialize, Serialize)]
struct Input {
    channel: usize,
    threshold: f64,
}
#[derive(Deserialize, Serialize)]
#[serde(
    tag = "protocol",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Bus {
    Parallel {
        bits: Vec<Option<Input>>,
        clock: Option<Input>,
        edge: String,
    },
    Uart {
        input: Input,
        tx: bool,
        inverted: bool,
        baud: f64,
        width: u8,
        lsb: bool,
        parity: String,
        stop: f64,
    },
    Spi {
        clock: Input,
        data: Input,
        select: Option<Input>,
        active_low: bool,
        idle: f64,
        edge: String,
        width: u8,
        lsb: bool,
    },
    I2c {
        clock: Input,
        data: Input,
    },
    Can {
        input: Input,
        signal: String,
        baud: f64,
        position: f64,
    },
}
#[derive(Deserialize, Serialize)]
struct Match {
    event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    remote: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    extended: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mask: Option<f64>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Edit {
    Tx(bool),
    Inverted(bool),
    Baud(f64),
    Lsb(bool),
    Parity(String),
    Stop(f64),
    Signal(String),
    Position(f64),
    ActiveLow(bool),
    Idle(f64),
    Edge(String),
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum MatchEdit {
    Address(f64),
    Id(f64),
    Remote(bool),
    Extended(bool),
    Value(f64),
    Mask(f64),
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "type")]
enum Line {
    Bit { index: usize },
    Clock,
    Data,
    Select,
    Serial,
}
#[derive(Clone, Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Explicit message suffixes across the bridge"
)]
enum Command {
    ProtocolCommand { protocol: String },
    EventCommand { event: String },
    EditCommand { patch: Edit },
    MatchCommand { patch: MatchEdit },
    InputCommand { line: Line, input: Option<Input> },
    WidthCommand { width: f64 },
    RadixCommand { radix: String },
    OffsetCommand { offset: f64 },
    ExportCommand,
}

fn input(
    v: &Editor,
    send: Callback<Command>,
    label: &str,
    line: Line,
    value: Option<Input>,
    optional: Option<&str>,
) -> Element {
    let current = value.map_or_else(|| "-1".to_owned(), |i| i.channel.to_string());
    let channels = optional
        .map(|text| ("-1".to_owned(), text))
        .into_iter()
        .chain(
            v.channels
                .iter()
                .enumerate()
                .map(|(i, name)| (i.to_string(), name.as_str())),
        );
    let change = move |input| send.call(Command::InputCommand { line, input });
    rsx! {
        div {class:"scope-bank",
            {choice(label,&current,channels,move |s|change(s.parse().ok().map(|channel|Input{channel,threshold:value.map_or(1.65,|i|i.threshold)})))}
            if let Some(i)=value {
                {number(&format!("{label} ({})",v.units[i.channel]),i.threshold,None,None,false,
                    move |threshold|change(Some(Input{threshold,..i})))}
            }
        }
    }
}

fn lines(v: &Editor, send: Callback<Command>) -> Element {
    let edit = move |patch| send.call(Command::EditCommand { patch });
    let edge = |value: &str| {
        options("Sample edge", value, &["rising", "falling"], move |s| {
            edit(Edit::Edge(s));
        })
    };
    let serial = |i, baud| {
        rsx! {
            {input(v,send,"Serial input",Line::Serial,Some(i),None)}
            {number("Baud (bit/s)",baud,Some(1.0),None,true,move |n|edit(Edit::Baud(n)))}
            small {"Set the timebase for at least 4 samples per bit."}
        }
    };
    let width = |n: u8, lsb: bool, spi: bool| {
        rsx! {
            div {class:"scope-bank",
                {number("Data bits",f64::from(n),Some(if spi {1.0}else{5.0}),Some(if spi {32.0}else{9.0}),true,
                    move |width|send.call(Command::WidthCommand{width}))}
                {options("First bit",if lsb {"lsb"}else{"msb"},&["msb","lsb"],move |s|edit(Edit::Lsb(s=="lsb")))}
            }
        }
    };
    match &v.bus {
        Bus::Parallel {
            bits,
            clock,
            edge: slope,
        } => rsx! {
            for (index,bit) in bits.iter().enumerate() {
                {input(v,send,&format!("Bit {index}"),Line::Bit{index},*bit,Some("Unused"))}
            }
            {input(v,send,"Bus clock",Line::Clock,*clock,Some("Unclocked"))}
            if clock.is_some() { {edge(slope)} }
        },
        Bus::Uart {
            input: i,
            tx,
            inverted,
            baud,
            width: n,
            lsb,
            parity,
            stop,
        } => rsx! {
            div {class:"scope-bank",
                {options("Direction",if *tx {"tx"}else{"rx"},&["rx","tx"],move |s|edit(Edit::Tx(s=="tx")))}
                {options("Polarity",if *inverted {"inverted"}else{"normal"},&["normal","inverted"],move |s|edit(Edit::Inverted(s=="inverted")))}
                {options("Parity",parity,&["none","odd","even"],move |s|edit(Edit::Parity(s)))}
                {options("Stop bits",&stop.to_string(),&["1","1.5","2"],move |s|if let Ok(n)=s.parse(){edit(Edit::Stop(n));})}
            }
            {serial(*i,*baud)}
            {width(*n,*lsb,false)}
        },
        Bus::Can {
            input: i,
            baud,
            signal,
            position,
        } => rsx! {
            {serial(*i,*baud)}
            div {class:"scope-bank",
                {options("CAN signal",signal,&["high","low","transceiver","differential"],move |s|edit(Edit::Signal(s)))}
                {number("Sample point (%)",position*100.0,Some(5.0),Some(95.0),false,move |n|edit(Edit::Position(n/100.0)))}
            }
        },
        Bus::I2c { clock, data } => rsx! {
            {input(v,send,"SCL",Line::Clock,Some(*clock),None)}
            {input(v,send,"SDA",Line::Data,Some(*data),None)}
        },
        Bus::Spi {
            clock,
            data,
            select,
            active_low,
            idle,
            edge: slope,
            width: n,
            lsb,
        } => rsx! {
            {input(v,send,"SCLK",Line::Clock,Some(*clock),None)}
            {input(v,send,"SPI data",Line::Data,Some(*data),None)}
            {input(v,send,"Chip select",Line::Select,*select,Some("Idle timeout"))}
            if select.is_some() {
                {options("CS active",if *active_low {"low"}else{"high"},&["low","high"],move |s|edit(Edit::ActiveLow(s=="low")))}
            } else {
                {number("Clock idle (s)",*idle,Some(1e-12),Some(10.0),false,move |n|edit(Edit::Idle(n)))}
            }
            {edge(slope)}
            {width(*n,*lsb,true)}
        },
    }
}

fn table(v: &Editor, send: Callback<Command>, radix: &str, offset: u32) -> Element {
    let count = u32::try_from(v.decoded.len()).unwrap_or_default();
    let n = offset.min(count.saturating_sub(1));
    let rows = v.decoded.iter().skip(n as usize).take(8).map(|event| {
        [
            crate::instruments::units::reading(event.start_seconds, "s"),
            crate::instruments::units::reading(event.end_seconds, "s"),
            event.describe(radix),
        ]
    });
    rsx! {
        if count==0 {small {"No decoded events in this acquisition."}}
        else {
            div {class:"scope-bank",
                {options("Radix",radix,&["hex","decimal","binary"],move |radix|send.call(Command::RadixCommand{radix}))}
                {number(&format!("Event of {count}"),f64::from(n+1),Some(1.0),Some(f64::from(count)),true,
                    move |value|send.call(Command::OffsetCommand{offset:value-1.0}))}
            }
            div {class:"scope-row",
                {key("Previous",None,n==0,send,Command::OffsetCommand{offset:f64::from(n.saturating_sub(8))})}
                {key("Next",None,n+8>=count,send,Command::OffsetCommand{offset:f64::from(n+8)})}
                {key("Export events",None,false,send,Command::ExportCommand)}
            }
            table {aria_label:"Decoded events",style:"font-size:12px;text-align:left;overflow-wrap:anywhere",
                thead {tr {th {"Start"} th {"End"} th {"Event"}}}
                tbody {for row in rows {tr {for cell in row {td {"{cell}"}}}}}
            }
        }
    }
}

fn render(v: &Editor, send: Callback<Command>, radix: &str, offset: u32) -> Element {
    let on = &v.on;
    let (protocol, width) = match &v.bus {
        Bus::Parallel { .. } => ("parallel", 4),
        Bus::Can { .. } => ("can", 32),
        Bus::I2c { .. } => ("i2c", 8),
        Bus::Spi { width, .. } => ("spi", *width),
        Bus::Uart { width, .. } => ("uart", *width),
    };
    let events: &[&str] = match v.bus {
        Bus::Parallel { .. } | Bus::Spi { .. } => &["observe", "data"],
        Bus::Uart { .. } => &["observe", "start", "frame", "parity", "data"],
        Bus::I2c { .. } => &[
            "observe",
            "start",
            "repeat",
            "stop",
            "missingAck",
            "address",
            "data",
        ],
        Bus::Can { .. } => &[
            "observe",
            "start",
            "stop",
            "identifier",
            "data",
            "combined",
            "overload",
            "stuff",
        ],
    };
    let maximum = Some(2.0_f64.powi(i32::from(width)) - 1.0);
    let edit = move |patch| send.call(Command::MatchCommand { patch });
    rsx! {
        div {class:"scope-bank",
            {options("Protocol",protocol,&["parallel","uart","i2c","spi","can"],move |protocol|send.call(Command::ProtocolCommand{protocol}))}
            {choice("Bus trigger",&on.event,events.iter().map(|&event|(event,title(event))),move |event|send.call(Command::EventCommand{event}))}
        }
        if on.event=="observe" {small {"Observe decodes the captured waveform using the analog edge trigger."}}
        {lines(v,send)}
        if let Some(address)=on.address {
            {number("Address (decimal)",address,Some(0.0),Some(127.0),true,move |n|edit(MatchEdit::Address(n)))}
        }
        if let Some(id)=on.id {
            {number("Identifier (decimal)",id,Some(0.0),Some(if on.extended.unwrap_or_default(){536_870_911.0}else{2047.0}),true,move |n|edit(MatchEdit::Id(n)))}
            label {input {r#type:"checkbox",checked:on.extended.unwrap_or_default(),onchange:move |event|edit(MatchEdit::Extended(event.checked()))} " Extended ID"}
            if on.event=="identifier" {
                label {input {r#type:"checkbox",checked:on.remote.unwrap_or_default(),onchange:move |event|edit(MatchEdit::Remote(event.checked()))} " Remote frame"}
            }
        }
        if let (Some(value),Some(mask))=(on.value,on.mask){
            div {class:"scope-bank",
                {number("Word (decimal)",value,Some(0.0),maximum,true,move |n|edit(MatchEdit::Value(n)))}
                {number("Mask (decimal)",mask,Some(0.0),maximum,true,move |n|edit(MatchEdit::Mask(n)))}
            }
            small {"Zero mask bits ignore the corresponding word bits."
                if matches!(v.bus,Bus::Can{..}) {" The word uses up to the first four bytes, most significant first."}
            }
        }
        {table(v,send,radix,offset)}
    }
}

use super::merge_patch;
use crate::instruments::wave_math::trigger::scope_new_bus;
use serde_json::{Value, json};

#[derive(Serialize)]
#[serde(tag = "type")]
enum BusCommand {
    UpdateCommand { bus: Value, on: Value },
    DownloadCommand { csv: String },
}

fn matcher(event: &str, width: u8) -> Value {
    let mut on = json!({"event":event});
    if event == "address" {
        on["address"] = 0.into();
    }
    if event == "identifier" {
        on["remote"] = false.into();
    }
    if matches!(event, "identifier" | "combined") {
        on["id"] = 0.into();
        on["extended"] = false.into();
    }
    if matches!(event, "data" | "combined") {
        on["value"] = 0.into();
        on["mask"] = ((1_u64 << width) - 1).into();
    }
    on
}

impl Editor {
    fn apply(&self, command: Command) -> Option<BusCommand> {
        use self::Command::{
            EditCommand, EventCommand, ExportCommand, InputCommand, MatchCommand, OffsetCommand,
            ProtocolCommand, RadixCommand, WidthCommand,
        };
        let mut bus = serde_json::to_value(&self.bus).ok()?;
        let mut on = serde_json::to_value(&self.on).ok()?;
        match command {
            ProtocolCommand { protocol } => {
                bus = serde_json::from_str(&scope_new_bus(&protocol).ok()?).ok()?;
                on = json!({"event":"observe"});
            }
            EventCommand { event } => {
                let width = match self.bus {
                    Bus::Parallel { .. } => 4,
                    Bus::Can { .. } => 32,
                    Bus::I2c { .. } => 8,
                    Bus::Spi { width, .. } | Bus::Uart { width, .. } => width,
                };
                on = matcher(&event, width);
            }
            EditCommand { patch } => merge_patch(&mut bus, patch),
            MatchCommand { patch } => {
                if matches!(patch, MatchEdit::Extended(_)) {
                    on["id"] = 0.into();
                }
                merge_patch(&mut on, patch);
            }
            InputCommand { line, input } => {
                let target = match line {
                    Line::Bit { index } => &mut bus["bits"][index],
                    Line::Clock => &mut bus["clock"],
                    Line::Data => &mut bus["data"],
                    Line::Select => &mut bus["select"],
                    Line::Serial => &mut bus["input"],
                };
                *target = json!(input);
            }
            WidthCommand { width } => {
                let bits = width.to_string().parse::<u8>().ok()?;
                bus["width"] = bits.into();
                on = matcher(&self.on.event, bits);
            }
            ExportCommand => {
                return Some(BusCommand::DownloadCommand {
                    csv: decoded::csv(&self.decoded),
                });
            }
            RadixCommand { .. } | OffsetCommand { .. } => return None,
        }
        Some(BusCommand::UpdateCommand { bus, on })
    }
}

fn controller(v: &Editor, send: Callback<BusCommand>) -> Element {
    let mut radix = use_signal(|| "hex".to_owned());
    let mut offset = use_signal(|| 0_u32);
    let model = use_context::<Signal<Editor>>();
    let dispatch = use_callback(move |command| match command {
        Command::RadixCommand { radix: value } => radix.set(value),
        Command::OffsetCommand { offset: value } => {
            offset.set(value.to_string().parse().unwrap_or_default());
        }
        _ => {
            if let Some(action) = model.peek().apply(command) {
                send.call(action);
            }
        }
    });
    render(v, dispatch, &radix(), offset())
}
