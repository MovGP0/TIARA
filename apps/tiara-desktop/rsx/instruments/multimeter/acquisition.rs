use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    count: Option<u16>,
    speed: String,
    interval_ms: u16,
    done: u32,
    running: bool,
    connected: bool,
    held: bool,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum Command {
    BurstCommand,
    SpeedCommand { speed: String, interval: u16 },
    IntervalCommand { value: u16 },
    CountCommand { value: u16 },
    SingleCommand { single: bool },
}

crate::instrument_view!(MeterAcquisition, Settings, Command, acquisition);

fn minimum(speed: &str) -> u16 {
    match speed {
        "fast" => 8,
        "middle" => 50,
        _ => 400,
    }
}
fn acquisition(view: &Settings, send: Callback<Command>) -> Element {
    let single = view.count.is_some();
    let status = if view.running {
        "Running"
    } else if Some(view.done) == view.count.map(u32::from) {
        "Complete"
    } else if view.done > 0 {
        "Cancelled"
    } else {
        "Ready"
    };
    rsx! {
        details {class:"dmm-trigger",open:single,
            summary {"Trigger · " if single {"Single"}else{"Auto"} " · {view.speed} · {view.interval_ms} ms"
                if let Some(count)=view.count {" · {view.done}/{count}"}}
            fieldset {class:"dmm-footer",disabled:view.held || view.running,
                label {"Trigger mode"
                    select {value:if single {"single"}else{"auto"},onchange:move|e|send.call(Command::SingleCommand{single:e.value()=="single"}),
                        option {value:"auto","Auto"} option {value:"single","Single"}
                    }
                }
                label {"Speed"
                    select {value:"{view.speed}",onchange:move|e|send.call(Command::SpeedCommand{speed:e.value(),interval:minimum(&e.value())}),
                        option {value:"fast","Fast"} option {value:"middle","Middle"} option {value:"slow","Slow"}
                    }
                }
                {integer("Interval (ms)",minimum(&view.speed),view.interval_ms,false,move|value|send.call(Command::IntervalCommand{value}))}
                if let Some(count)=view.count {{integer("Readings",1,count,false,move|value|send.call(Command::CountCommand{value}))}}
            }
            if let Some(count)=view.count {
                div {class:"dmm-footer",
                    small {aria_live:"polite",if view.connected {"{status} · {view.done} of {count}"}else{"Connect the meter"}}
                    button {r#type:"button",class:"vi-key",disabled:!view.connected || (!view.running && view.held),
                        onclick:move |_|send.call(Command::BurstCommand),
                        if view.running {"Cancel burst"}else if view.done>0 {"Rearm"}else{"Trigger"}}
                }
            }
        }
    }
}

pub(super) fn integer(
    label: &str,
    min: u16,
    value: u16,
    disabled: bool,
    set: impl Fn(u16) + 'static,
) -> Element {
    use crate::instruments::controls::{commit_on_enter, input_element};
    rsx! {
        label {"{label}"
            input {r#type:"number",disabled,step:"1",min:"{min}",max:"2000",value:"{value}",
                onkeydown:move |event|commit_on_enter(&event),
                onblur:move |event|{
                    let Some(input)=input_element(&event) else {return};
                    let next=input.value_as_number();
                    if next.fract()==0.0 && (f64::from(min)..=2000.0).contains(&next) {
                        #[allow(clippy::cast_possible_truncation,clippy::cast_sign_loss,reason="Integer checked and bounded to 1..=2000")]
                        let next=next as u16;
                        set(next);
                    }else{input.set_value(&value.to_string());}
                }
            }
        }
    }
}
