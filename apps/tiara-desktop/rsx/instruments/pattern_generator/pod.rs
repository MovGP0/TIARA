use super::{Command, Edit};
use crate::instruments::digital::NumberField;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Bank {
    Digital,
    Analog,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Pod {
    bank: Bank,
    digital_on: bool,
    analog_on: bool,
    #[serde(rename = "digitalV")]
    digital: f64,
    #[serde(rename = "analogV")]
    analog: f64,
    #[serde(rename = "rs232V")]
    rs232: f64,
}

pub(super) fn controls(pod: Pod, voltage: bool, serial: bool, send: Callback<Command>) -> Element {
    let mut custom = use_signal(|| false);
    let bank = if serial || matches!(pod.bank, Bank::Analog) {
        "analog"
    } else {
        "digital"
    };
    let preset = pod.digital.to_string();
    let level = if serial || !pod.digital_on {
        "off"
    } else if custom() || !matches!(preset.as_str(), "1.8" | "2.5" | "3.3" | "4") {
        "user"
    } else {
        &preset
    };
    let change = move |pod| {
        send.call(Command::ConfigureCommand {
            patch: Edit::Pod(pod),
        });
    };
    let digital_voltage = move |digital| {
        change(Pod {
            digital,
            analog: digital,
            digital_on: true,
            ..pod
        });
    };
    rsx! {
        div { class: "logic-pair",
            label { "Pod bank"
                select { value: "{bank}", disabled: !voltage || serial,
                    onchange: move |event| change(Pod { bank: if event.value() == "digital" { Bank::Digital } else { Bank::Analog }, ..pod }),
                    option { value: "digital", "Digital" } option { value: "analog", "Analog" }
                }
            }
            if !voltage {
                small { "Voltage controls require a transient circuit. Digital events preserve X and Z." }
            } else {
                label { "Digital level"
                    select { disabled: serial, value: "{level}",
                        onchange: move |event| {
                            let value = event.value();
                            custom.set(value == "user");
                            if value == "off" { change(Pod { digital_on: false, ..pod }); }
                            else { digital_voltage(value.parse().unwrap_or(pod.digital)); }
                        },
                        for v in [1.8, 2.5, 3.3, 4.0] { option { value: "{v}", selected: level == v.to_string(), "{v:.1} V" } }
                        option { value: "user", "User" } option { value: "off", "Off" }
                    }
                }
                if level == "user" {
                    NumberField { label: "Digital high (V)", fraction: true, min: 1.4, max: 4.2, value: pod.digital, oncommit: digital_voltage }
                }
                label { input { r#type: "checkbox", checked: pod.analog_on,
                    onchange: move |event| change(Pod { analog_on: event.checked(), ..pod }) } " Analog output" }
                if pod.analog_on && serial {
                    NumberField { label: "RS232 magnitude (V)", fraction: true, min: 2.0, max: 4.5, value: pod.rs232,
                        oncommit: move |rs232| change(Pod { rs232, ..pod }) }
                } else if pod.analog_on {
                    NumberField { label: "Analog high (V)", fraction: true, min: 1.4, max: 4.9, value: pod.analog,
                        oncommit: move |analog| change(Pod { analog, digital: if analog > 4.2 { analog * 3.0 / 8.0 } else { pod.digital }, ..pod }) }
                }
                small { if serial { "RS232 uses the analog bank. Idle and 1 are negative. Start and 0 are positive." }
                    else { "Low is 0 V. Digital edits set both levels. Above 4.2 V, digital high is 3/8 of analog high." } }
                small { "Ideal drive. Z releases the node. Replace X before running." }
            }
        }
    }
}

impl Pod {
    pub(super) const fn enabled(self, serial: bool) -> bool {
        if serial || matches!(self.bank, Bank::Analog) {
            self.analog_on
        } else {
            self.digital_on
        }
    }
}
