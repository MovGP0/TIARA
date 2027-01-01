use super::super::fields::choice;
use crate::instruments::controls::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Monitor {
    use_dvm: bool,
    use_counter: bool,
    voltage: String,
    limits: String,
    mode: String,
    edge: String,
    digits: u8,
    reading: String,
    alert: bool,
    result: String,
    duration: String,
    count: u64,
}
#[derive(Serialize, Clone)]
#[serde(tag = "type")]
enum Command {
    DvmCommand,
    CounterCommand,
    ClearCommand,
    VoltageCommand { mode: String },
    LimitCommand { limits: String },
    CountCommand { mode: String },
    EdgeCommand { edge: String },
    ResolutionCommand { digits: u8 },
}
crate::instrument_view!(AnalysisMonitor, Monitor, Command, monitor);
fn monitor(view: &Monitor, send: Callback<Command>) -> Element {
    rsx! {
        small {"Samples the raw voltage inputs independently, even while the sweep is stopped."}
        div {class:"sa-grid",
            {key("DVM",Some(view.use_dvm),false,send,Command::DvmCommand)}
            {key("Counter",Some(view.use_counter),false,send,Command::CounterCommand)}
        }
        if view.use_dvm {
            div {class:"sa-result",
                div {class:"sa-grid",
                    {slot("dvm")}
                    {choice("Voltage",&view.voltage,[("mean","DC"),("ac","AC RMS"),("rms","AC+DC RMS")],move|mode|send.call(Command::VoltageCommand{mode}))}
                    {choice("Alert when",&view.limits,[("off","Off"),("inside","Inside limits"),("outside","Outside limits")],move|limits|send.call(Command::LimitCommand{limits}))}
                    if view.limits!="off" {{slot("low")} {slot("high")}}
                }
                output {"data-alert":"{view.alert}","{view.reading}" if view.alert {" · Limit alert"}}
                if view.limits!="off" {small {"Inside includes both boundaries."}}
            }
        }
        if view.use_counter {
            div {class:"sa-result",
                div {class:"sa-grid",
                    {slot("counter")}
                    {choice("Count",&view.mode,[("frequency","Frequency"),("period","Period"),("total","Totalize")],move|mode|send.call(Command::CountCommand{mode}))}
                    {slot("level")}
                    {choice("Count edge",&view.edge,[("rising","Rising"),("falling","Falling")],move|edge|send.call(Command::EdgeCommand{edge}))}
                    if view.mode!="total" {
                        {choice("Resolution",&view.digits.to_string(),(3..=6).map(|d|(d,format!("{d} digits"))),move|s|if let Ok(digits)=s.parse(){send.call(Command::ResolutionCommand{digits})})}
                    }
                    {key("Clear count",None,false,send,Command::ClearCommand)}
                }
                output {"{view.result}"}
                if view.mode!="total" {small {"Simulation gate {view.duration} · {view.count} edges total"}}
            }
        }
    }
}
