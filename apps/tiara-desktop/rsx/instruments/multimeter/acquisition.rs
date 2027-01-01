use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Trigger {
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<u16>,
    speed: String,
    interval_ms: u16,
}

#[derive(Deserialize)]
struct Schedule {
    armed: bool,
    completed: u32,
}

#[derive(Deserialize)]
struct Settings {
    trigger: Option<Trigger>,
    schedule: Option<Schedule>,
    held: bool,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum AcquisitionCommand {
    TriggerCommand { arm: bool },
    ChangeCommand { trigger: Trigger },
}

crate::instrument_view!(MeterAcquisition, Settings, AcquisitionCommand, acquisition);

fn minimum(speed: &str) -> u16 {
    match speed {
        "fast" => 8,
        "middle" => 50,
        _ => 400,
    }
}
fn acquisition(view: &Settings, send: Callback<AcquisitionCommand>) -> Element {
    let trigger = view.trigger.clone().unwrap_or_else(|| Trigger {
        count: None,
        speed: "slow".into(),
        interval_ms: 400,
    });
    let config = trigger.clone();
    let change = use_callback(move |update: Trigger| {
        send.call(AcquisitionCommand::ChangeCommand { trigger: update });
    });
    let single = trigger.count.is_some();
    let running = single && view.schedule.as_ref().is_some_and(|s| s.armed);
    let done = view.schedule.as_ref().map_or(0, |s| s.completed);
    let set_count = use_callback(move |count| {
        change.call(Trigger {
            count,
            ..config.clone()
        });
    });
    let interval = trigger.clone();

    let status = if running {
        "Running"
    } else if Some(done) == trigger.count.map(u32::from) {
        "Complete"
    } else if done > 0 {
        "Cancelled"
    } else {
        "Ready"
    };
    rsx! {
        details {class:"dmm-trigger",open:single,
            summary {"Trigger · " if single {"Single"}else{"Auto"} " · {trigger.speed} · {trigger.interval_ms} ms"
                if let Some(count)=trigger.count {" · {done}/{count}"}}
            fieldset {class:"dmm-footer",disabled:view.held || running,
                label {"Trigger mode"
                    select {value:if single {"single"}else{"auto"},onchange:move|e|set_count.call((e.value()=="single").then_some(1)),
                        option {value:"auto","Auto"} option {value:"single","Single"}
                    }
                }
                label {
                    "Speed"
                    select {
                        value: "{trigger.speed}",
                        onchange: move |event| {
                            let speed = event.value();
                            change.call(Trigger {
                                interval_ms: minimum(&speed),
                                speed,
                                count: trigger.count,
                            });
                        },
                        option { value: "fast", "Fast" }
                        option { value: "middle", "Middle" }
                        option { value: "slow", "Slow" }
                    }
                }
                {integer(
                    "Interval (ms)",
                    minimum(&trigger.speed),
                    trigger.interval_ms,
                    false,
                    move |interval_ms| change.call(Trigger { interval_ms, ..interval.clone() }),
                )}
                if let Some(count) = trigger.count {
                    {integer(
                        "Readings",
                        1,
                        count,
                        false,
                        move |value| set_count.call(Some(value)),
                    )}
                }
            }
            if let Some(count)=trigger.count {
                div {class:"dmm-footer",
                    small {aria_live:"polite",if view.schedule.is_some() {"{status} · {done} of {count}"}else{"Connect the meter"}}
                    button {r#type:"button",class:"vi-key",disabled:view.schedule.is_none() || (!running && view.held),
                        onclick:move |_|send.call(AcquisitionCommand::TriggerCommand { arm: !running }),
                        if running {"Cancel burst"}else if done>0 {"Rearm"}else{"Trigger"}}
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
