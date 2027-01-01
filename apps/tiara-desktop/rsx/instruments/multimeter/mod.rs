//! Bench multimeter. Acquisition sessions and connection state live in the host.
#![allow(
    clippy::enum_variant_names,
    reason = "Explicit Command suffixes identify messages across the bridge"
)]
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    DcVolts,
    AcVolts,
    DcAmperes,
    AcAmperes,
    Resistance,
    Kelvin,
    Continuity,
    Capacitance,
    Frequency,
    Period,
    Diode,
}
impl Mode {
    const ALL: [Self; 11] = [
        Self::DcVolts,
        Self::AcVolts,
        Self::DcAmperes,
        Self::AcAmperes,
        Self::Resistance,
        Self::Kelvin,
        Self::Continuity,
        Self::Capacitance,
        Self::Frequency,
        Self::Period,
        Self::Diode,
    ];
    const fn label(self) -> &'static str {
        match self {
            Self::DcVolts => "DCV",
            Self::AcVolts => "ACV",
            Self::DcAmperes => "DCI",
            Self::AcAmperes => "ACI",
            Self::Resistance => "Ω",
            Self::Kelvin => "4W Ω",
            Self::Continuity => "Cont",
            Self::Capacitance => "CAP",
            Self::Frequency => "Hz",
            Self::Period => "Period",
            Self::Diode => "Diode",
        }
    }
    const fn dc(self) -> bool {
        matches!(self, Self::DcVolts | Self::DcAmperes)
    }
    const fn choices(self) -> &'static [Self] {
        match self {
            Self::DcVolts | Self::DcAmperes => &[
                Self::DcVolts,
                Self::DcAmperes,
                Self::AcVolts,
                Self::AcAmperes,
            ],
            Self::AcVolts | Self::AcAmperes => &[
                Self::DcVolts,
                Self::DcAmperes,
                Self::AcVolts,
                Self::AcAmperes,
                Self::Frequency,
                Self::Period,
            ],
            Self::Frequency | Self::Period => &[Self::AcVolts, Self::Frequency, Self::Period],
            Self::Resistance => &[Self::Resistance],
            Self::Kelvin => &[Self::Kelvin],
            Self::Capacitance => &[Self::Capacitance],
            Self::Continuity | Self::Diode => &[],
        }
    }
    fn value(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Hold, run state, filter and wiring requirements vary independently"
)]
struct Panel {
    mode: Mode,
    paused: bool,
    held: bool,
    armed: bool,
    tolerance: String,
    can_add: bool,
    ammeter: bool,
    issue: Option<String>,
    connected: bool,
    needs_current: bool,
    needs_voltage: bool,
    branch: String,
    legacy: bool,
    threshold: u16,
    filter: bool,
    meters: Vec<(String, String)>,
    secondary: Option<Mode>,
    input: String,
    range: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(tag = "type")]
enum PanelCommand {
    ModeCommand { value: Mode },
    ThresholdCommand { value: u16 },
    SecondaryCommand { value: String },
    InputCommand { value: String },
    RangeCommand { value: String },
    ToleranceCommand { value: String },
    BranchCommand { value: String },
    FilterCommand,
    ArmCommand,
    TracerCommand,
    AddCommand,
    PauseCommand,
}

crate::instrument_view!(Multimeter, Panel, PanelCommand, panel);
fn panel(view: &Panel, send: Callback<PanelCommand>) -> Element {
    let held = view.held;
    let choices = view.mode.choices();
    let filterable = view.mode.dc() || view.secondary.is_some_and(Mode::dc);
    rsx! {
        if view.paused {
            div {class:"vi-screen",{crate::instruments::controls::status("stopped")} output {"—"}}
        } else {div {"data-rsx-slot":"live"}}
        div {class:"dmm-keys",
            for mode in Mode::ALL {
                button {r#type:"button",class:"vi-key",disabled:held,aria_pressed:"{mode==view.mode}",
                    onclick:move |_|send.call(PanelCommand::ModeCommand{value:mode}),
                    span {class:"vi-lamp",aria_hidden:"true"} "{mode.label()}"}
            }
            button {r#type:"button",class:"vi-key",disabled:held,onclick:move |_|send.call(PanelCommand::TracerCommand),"Device characteristics"}
        }
        if !choices.is_empty(){
            div {class:"dmm-footer",
                label {"Second display"
                    select {disabled:held,value:view.secondary.map_or_else(String::new,Mode::value),onchange:move|e|send.call(PanelCommand::SecondaryCommand{value:e.value()}),
                        option {value:"","Off"}
                        for &mode in choices {option {value:mode.value(),selected:Some(mode)==view.secondary,"{mode.label()}" if mode==view.mode {" · raw"}}}
                    }
                }
                if filterable{
                    button {r#type:"button",class:"vi-key",disabled:held,aria_pressed:"{view.filter}",
                        onclick:move |_|send.call(PanelCommand::FilterCommand),
                        span {class:"vi-lamp",aria_hidden:"true"} "AC filter"}
                } else if view.secondary.is_some(){small {if view.secondary==Some(view.mode) {"Same reading"}else{"Alternating"}}}
            }
        }
        if view.filter && filterable {small {"Simulated DC filter · average of up to 8 readings"}}
        if view.mode==Mode::Continuity{
            div {class:"dmm-footer",{acquisition::integer("Threshold (Ω)",1,view.threshold,held,move|value|send.call(PanelCommand::ThresholdCommand{value}))} small {"1 mA · Pass at ≤ {view.threshold} Ω" br {} "Range 1–2000 Ω"}}
        }
        if view.needs_current{
            fieldset {class:"dmm-leads",disabled:held,
                label {"Series ammeter"
                    select {value:"{view.branch}",onchange:move|e|send.call(PanelCommand::BranchCommand{value:e.value()}),
                        option {value:"","Disconnected"}
                        for (id,label) in &view.meters {option {value:"{id}",selected:id==&view.branch,"{label}"}}
                    }
                }
            }
        }
        if view.needs_voltage {fieldset {class:"dmm-leads",disabled:held,div {"data-rsx-slot":"leads"}}}
        if view.mode==Mode::Kelvin{
            if view.legacy {small {role:"alert","This saved meter has two pins. Place a new bench multimeter for 4W Ω."}}
            else {fieldset {class:"dmm-leads",disabled:held,div {"data-rsx-slot":"sense"}}}
        }
        {footer(view,send)}
    }
}

fn footer(view: &Panel, send: Callback<PanelCommand>) -> Element {
    let current = matches!(view.mode, Mode::AcAmperes | Mode::DcAmperes);
    let dc = view.mode == Mode::DcVolts || current && view.secondary == Some(Mode::DcVolts);
    let hint = match view.mode {
        Mode::Kelvin => Some(if view.connected {
            "1 mA · unpowered resistors"
        } else {
            "Connect both force and sense pairs."
        }),
        Mode::Diode => Some("1 mA · HI to anode, LO to cathode"),
        Mode::Capacitance => Some("1 kHz · isolated, discharged capacitors"),
        Mode::Resistance | Mode::Continuity => Some("Use an unpowered passive circuit."),
        _ if !view.needs_voltage => Some(
            view.issue
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(if view.ammeter {
                    "Series current"
                } else {
                    "Choose a schematic ammeter."
                }),
        ),
        _ => None,
    };
    rsx! {
        div {class:"dmm-footer",
            button {r#type:"button",class:"vi-key",disabled:view.held || view.paused,aria_pressed:"{view.armed}",
                onclick:move |_|send.call(PanelCommand::ArmCommand),span {class:"vi-lamp",aria_hidden:"true"} "Reading Hold"}
            label {"Stability"
                select {disabled:view.held,value:"{view.tolerance}",onchange:move|e|send.call(PanelCommand::ToleranceCommand{value:e.value()}),
                    for value in ["0.01%","0.1%","1%","10%"] {option {value,selected:view.tolerance==value,"{value}"}}
                }
            }
            small {if !view.armed {"4 readings"}else if view.held {"Captured · press Hold to release"}else{"Waiting for 4 stable readings"}}
        }
        if dc && !view.armed && view.input=="high" {
            if let Some(range)=&view.range {
                div {class:"dmm-footer",
                    label {"DC range"
                        select {disabled:view.held,value:"{range}",onchange:move|e|send.call(PanelCommand::RangeCommand{value:e.value()}),
                            for (value,label) in [("200mV","200 mV"),("2V","2 V"),("20V","20 V"),("200V","200 V"),("1000V","1000 V")]{
                                option {value,selected:range==value,"{label}"}
                            }
                        }
                    }
                    small {if matches!(range.as_str(),"200mV"|"2V") {"20 GΩ simulated load"}else{"10 MΩ on this range"}}
                }
            }
        }
        div {class:"dmm-footer",
            if let Some(hint)=hint {small {"{hint}"}}
            else if dc && view.armed {small {"Reading Hold · 10 MΩ"}}
            else if dc {
                label {"Input model"
                    select {disabled:view.held,value:"{view.input}",onchange:move|e|send.call(PanelCommand::InputCommand{value:e.value()}),
                        option {value:"realistic","Realistic · 10 MΩ"} option {value:"high","High Z · DC"} option {value:"ideal","Ideal · ∞ Ω"}
                    }
                }
            } else {div {"data-rsx-slot":"voltage"}}
            if view.can_add {button {r#type:"button",class:"vi-key",onclick:move |_|send.call(PanelCommand::AddCommand),"+ Meter"}}
            button {r#type:"button",class:"vi-key",onclick:move |_|send.call(PanelCommand::PauseCommand),if view.paused {"Run"}else{"Stop"}}
        }
    }
}

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Hold, reading validity, frequency acquisition and overrange are independent"
)]
struct Live {
    state: String,
    mode: Mode,
    alternate: Option<Mode>,
    valid: bool,
    held: bool,
    secondary: Option<String>,
    hint: Option<String>,
    error: String,
    above: bool,
    value: String,
    waiting: bool,
}
#[derive(Serialize)]
#[serde(tag = "type")]
struct HoldCommand {}
crate::instrument_view!(MultimeterLive, Live, HoldCommand, live);
fn live(view: &Live, send: Callback<HoldCommand>) -> Element {
    rsx! {
        div {class:"vi-screen",
            div {role:"status",class:"vi-status","data-state":"{view.state}",strong {"{view.state}"} span {"{view.mode.label()}" if matches!(view.mode,Mode::AcVolts|Mode::AcAmperes) {" · AC RMS"}}}
            button {r#type:"button",class:"vi-key",disabled:!view.valid,aria_pressed:"{view.held}",
                onclick:move |_|send.call(HoldCommand{}),span {class:"vi-lamp",aria_hidden:"true"} "Hold"}
            if view.above {small {"Above selected range"}}
            output {"{view.value}"}
            if let (Some(mode),Some(secondary))=(view.alternate,&view.secondary) {strong {class:"dmm-secondary",aria_label:"Secondary reading","{mode.label()} · {secondary}"}}
            if view.waiting {small {"Waiting for two rising crossings · at least 8 samples per cycle"}}
            if let Some(hint)=&view.hint {small {aria_live:"polite","{hint}"}}
        }
        div {"data-rsx-slot":"math"}
        div {"data-rsx-slot":"acquisition"}
        if !view.error.is_empty() {span {role:"alert","{view.error}"}}
    }
}
mod acquisition;
mod plot;
mod tracer;

#[path = "../meter_math/mod.rs"]
mod meter_math;
