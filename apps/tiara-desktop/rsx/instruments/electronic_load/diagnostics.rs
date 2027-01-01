use super::{
    model::{Controller, Settings},
    setup::Mode,
};
use crate::instruments::{
    power::{PowerNumber, Tick, interval},
    units::{quantity, reading},
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub(super) enum Test {
    Battery {
        amperes: f64,
        stop_volts: Option<f64>,
        stop_seconds: Option<f64>,
        stop_mah: Option<f64>,
    },
    Charger {
        amperes: f64,
        volts: f64,
    },
    Factory(Factory),
    Ocp(Ramp),
    Opp(Ramp),
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each factory notification is individually selectable"
)]
pub(super) struct Factory {
    mode: Mode,
    value: f64,
    minimum: f64,
    maximum: f64,
    pass_tip: bool,
    fail_tip: bool,
    pass_sound: bool,
    fail_sound: bool,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ramp {
    start: f64,
    step: f64,
    step_seconds: f64,
    delay_seconds: f64,
    trip_volts: f64,
    minimum: f64,
    maximum: f64,
    timeout_seconds: f64,
}

impl Test {
    pub fn new(kind: &str) -> Self {
        match kind {
            "factory" => Self::Factory(Factory {
                mode: Mode::CC,
                value: 1.,
                minimum: 4.75,
                maximum: 5.25,
                pass_tip: true,
                fail_tip: true,
                pass_sound: false,
                fail_sound: false,
            }),
            "battery" => Self::Battery {
                amperes: 1.,
                stop_volts: Some(3.),
                stop_seconds: None,
                stop_mah: None,
            },
            "charger" => Self::Charger {
                amperes: 1.,
                volts: 4.2,
            },
            _ => {
                let scale = if kind == "opp" { 5. } else { 1. };
                let ramp = Ramp {
                    start: 0.5 * scale,
                    step: 0.1 * scale,
                    step_seconds: 0.1,
                    delay_seconds: 0.1,
                    trip_volts: 3.,
                    minimum: 0.9 * scale,
                    maximum: 1.1 * scale,
                    timeout_seconds: 5.,
                };
                if kind == "opp" {
                    Self::Opp(ramp)
                } else {
                    Self::Ocp(ramp)
                }
            }
        }
    }

    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Battery { .. } => "battery",
            Self::Charger { .. } => "charger",
            Self::Factory(_) => "factory",
            Self::Ocp(_) => "ocp",
            Self::Opp(_) => "opp",
        }
    }
}

impl Controller {
    fn test(self, update: impl FnOnce(&mut Test) + 'static) {
        self.edit(move |settings| {
            if let Some(test) = settings.test.as_mut() {
                update(test);
                if let Test::Factory(f) = test {
                    settings.mode = f.mode;
                }
            }
        });
    }
    fn factory(self, update: impl FnOnce(&mut Factory) + 'static) {
        self.test(move |test| {
            if let Test::Factory(f) = test {
                update(f);
            }
        });
    }
}

pub(super) fn controls(settings: &Settings, seconds: f64, edit: Controller) -> Element {
    let max = settings.limits().max;
    match settings.test {
        Some(Test::Factory(f)) => factory(f, max, edit),
        Some(Test::Charger { amperes, volts }) => rsx! {
            div {class:"load-grid",
                {current(amperes,max,edit)}
                PowerNumber {
                    label:"CV setpoint",
                    compact:false,
                    unit:"V",
                    min:1e-6,
                    max:150.,
                    value:volts,
                    change:move |v|edit.test(move |test|if let Test::Charger{volts,..}=test{*volts=v;}),
                }
            }
        },
        Some(Test::Battery {
            amperes,
            stop_volts,
            stop_seconds,
            stop_mah,
        }) => rsx! {
            div {class:"load-grid",
                {current(amperes,max,edit)}
                {cutoff("Voltage","V",stop_volts,(0.,150.,3.),edit,|t,v| if let Test::Battery{stop_volts,..}=t{*stop_volts=v;})}
                {cutoff("Time","s",stop_seconds,(1e-6,seconds,3600.),edit,|t,v|if let Test::Battery{stop_seconds,..}=t{*stop_seconds=v;})}
                {cutoff("Capacity","mAh",stop_mah,(1e-6,100_000.,1000.),edit,|t,v|if let Test::Battery{stop_mah,..}=t{*stop_mah=v;})}
            }
            small {"Discharge stops at the first selected cutoff. Each start resets elapsed time and capacity."}
        },
        Some(Test::Opp(r)) => ramp(r, "W", max, seconds, edit),
        Some(Test::Ocp(r)) => ramp(r, "A", max, seconds, edit),
        None => rsx! {},
    }
}

fn current(amperes: f64, max: f64, edit: Controller) -> Element {
    rsx! {
        PowerNumber {
            label:"Test current",
            compact:false,
            unit:"A",
            min:1e-6,
            max,
            value:amperes,
            change:move |v|edit.test(move |test|if let Test::Battery{amperes,..}|Test::Charger{amperes,..}=test{*amperes=v;}),
        }
    }
}

fn cutoff(
    label: &str,
    unit: &str,
    value: Option<f64>,
    (min, max, fallback): (f64, f64, f64),
    edit: Controller,
    set: fn(&mut Test, Option<f64>),
) -> Element {
    rsx! {
        div {class:"load-cutoff",
            label {
                input {
                    r#type:"checkbox",
                    checked:value.is_some(),
                    onchange:move|e|edit.test(move |test|set(test,e.checked().then_some(fallback))),
                }
                "{label}"
            }
            if let Some(value)=value {
                PowerNumber {
                    label:"{label} cutoff",
                    compact:true,
                    unit:unit.to_owned(),
                    min,max,value,
                    change:move |v|edit.test(move |test|set(test,Some(v))),
                }
            }
        }
    }
}

fn ramp(r: Ramp, unit: &str, max: f64, seconds: f64, edit: Controller) -> Element {
    let field = |label: &str, unit: &str, min: f64, max: f64, get: fn(&mut Ramp) -> &mut f64| {
        let mut copy = r;
        let value = *get(&mut copy);
        rsx! {
            PowerNumber {
                label:label.to_owned(),
                compact:false,
                unit:unit.to_owned(),
                min,max,value,
                change:move |v|edit.test(move |test|if let Test::Ocp(row)|Test::Opp(row)=test{
                    *get(row)=v;
                }),
            }
        }
    };
    rsx! {
        div {class:"load-grid",
            {field("Initial demand",unit,0.,max,|r|&mut r.start)}
            {field("Start delay","s",0.,seconds,|r|&mut r.delay_seconds)}
            {field("Step size",unit,1e-6,max,|r|&mut r.step)}
            {field("Step time","s",1e-6,seconds,|r|&mut r.step_seconds)}
            {field("Trip voltage","V",0.,150.,|r|&mut r.trip_volts)}
            {field("Timeout","s",1e-6,seconds,|r|&mut r.timeout_seconds)}
            {field("Pass minimum",unit,0.,r.maximum,|r|&mut r.minimum)}
            {field("Pass maximum",unit,r.minimum,max,|r|&mut r.maximum)}
        }
    }
}

fn factory(f: Factory, max: f64, edit: Controller) -> Element {
    let cc = f.mode == Mode::CC;
    let unit = if cc { "V" } else { "A" };
    let quantity = if cc { "voltage" } else { "current" };
    let option = |label: &str, checked: bool, set: fn(&mut Factory, bool)| {
        rsx! {
            label {
                class:"load-check",
                input {
                    r#type:"checkbox",
                    checked,
                    onchange:move |e|edit.factory(move |f|set(f,e.checked())),
                }
                "{label}"
            }
        }
    };
    rsx! {
        div {class:"load-grid",
            label {"Factory mode"
                select {
                    value:if cc{"cc"}else{"cv"},
                    onchange:move|e|edit.factory(move |f|{
                        (f.mode,f.value,f.minimum,f.maximum)=if e.value()=="cc" {
                            (Mode::CC,1.,4.75,5.25)
                        } else {
                            (Mode::CV,4.,0.9,1.1)
                        };
                    }),
                    option {value:"cc","CC · Check voltage"}
                    option {value:"cv","CV · Check current"}
                }
            }
            for mode in [f.mode] {
                div {
                    key:"{mode:?}",
                    style:"display:contents",
                    PowerNumber {
                        label:(if cc{"Working current"}else{"Working voltage"}).to_owned(),
                        compact:false,
                        unit:(if cc{"A"}else{"V"}).to_owned(),
                        min:0.,
                        max,
                        value:f.value,
                        change:move |v|edit.factory(move |f|f.value=v),
                    }
                    PowerNumber {
                        label:"Window minimum",
                        compact:false,
                        unit:unit.to_owned(),
                        min:0.,
                        max:f.maximum,
                        value:f.minimum,
                        change:move |v|edit.factory(move |f|f.minimum=v),
                    }
                    PowerNumber {
                        label:"Window maximum",
                        compact:false,
                        unit:unit.to_owned(),
                        min:f.minimum,
                        max:if cc{150.}else{40.},
                        value:f.maximum,
                        change:move |v|edit.factory(move |f|f.maximum=v),
                    }
                }
            }
        }
        div {class:"load-grid",
            {option("Pass prompt",f.pass_tip,|f,v|f.pass_tip=v)}
            {option("Fail prompt",f.fail_tip,|f,v|f.fail_tip=v)}
            {option("Pass sound",f.pass_sound,|f,v|f.pass_sound=v)}
            {option("Fail sound",f.fail_sound,|f,v|f.fail_sound=v)}
        }
        small {"Each settled {quantity} is checked against both limits. The input stays on until stopped or protected."}
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Status {
    pub phase: String,
    reason: Option<Reason>,
    elapsed_seconds: f64,
    elapsed_ps: Option<Tick>,
    mah: f64,
    target: Option<f64>,
    measured: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Reason {
    Pass,
    Below,
    Above,
    Timeout,
    Voltage,
    Time,
    Capacity,
    Interrupted,
    Protection,
}

impl Reason {
    const fn label(self) -> &'static str {
        match self {
            Self::Pass => "PASS · Trip in window",
            Self::Below => "FAIL · Below minimum",
            Self::Above => "FAIL · Above maximum",
            Self::Timeout => "FAIL · Timeout",
            Self::Voltage => "Voltage cutoff",
            Self::Time => "Time cutoff",
            Self::Capacity => "Capacity cutoff",
            Self::Interrupted => "Interrupted",
            Self::Protection => "Load protection",
        }
    }
}

pub(super) fn report(settings: &Settings, status: Option<&Status>) -> Element {
    let (Some(test), Some(status)) = (settings.test, status.filter(|s| s.phase != "idle")) else {
        return rsx! {};
    };
    if let Test::Factory(f) = test {
        return factory_report(f, status);
    }
    let failed = matches!(
        status.reason,
        Some(Reason::Below | Reason::Above | Reason::Timeout | Reason::Protection)
    );
    let label = status.reason.map_or_else(
        || {
            let mut label = status.phase.to_uppercase();
            if matches!(test, Test::Charger { .. }) {
                label.push_str(" phase");
            }
            label
        },
        |r| r.label().to_owned(),
    );
    let elapsed = status.elapsed_ps.map_or_else(
        || reading(status.elapsed_seconds, "s"),
        |t| interval(t.ps()),
    );
    let unit = if matches!(test, Test::Opp(_)) {
        "W"
    } else {
        "A"
    };
    rsx! {
        div {
            class:"load-status",
            "data-failure":"{failed}",
            b {role:"status","{label}"}
            span {"Elapsed {elapsed}"}
            if matches!(test,Test::Battery{..}){
                span {{quantity(status.mah,"",6).parse::<f64>().unwrap_or_default().to_string()} " mAh"}
            }
            if matches!(test,Test::Ocp(_)|Test::Opp(_)){
                if let Some(value)=status.target {span {"Demand " {reading(value,unit)}}}
                if let Some(value)=status.measured {span {"Trip " {reading(value,unit)}}}
            }
        }
    }
}

fn factory_report(f: Factory, status: &Status) -> Element {
    let Some(reason) = status.reason else {
        return rsx! {};
    };
    if reason == Reason::Interrupted {
        return rsx! {div {class:"load-status","Factory test stopped"}};
    }
    let passed = reason == Reason::Pass;
    let unit = if f.mode == Mode::CC { "V" } else { "A" };
    rsx! {
        div {
            class:"load-status",
            "data-failure":"{!passed}",
            b {if passed {"PASS"} else {"FAIL"}}
            if let Some(value)=status.measured {span {{reading(value,unit)}}}
            span {{reading(f.minimum,unit)} " – " {reading(f.maximum,unit)}}
        }
        for result in [reason] {
            FactoryAlert {
                key:"{result:?}",
                reason:result,
                prompt:if passed{f.pass_tip}else{f.fail_tip},
                sound:if passed{f.pass_sound}else{f.fail_sound},
            }
        }
    }
}

#[component]
fn FactoryAlert(reason: Reason, prompt: bool, sound: bool) -> Element {
    let mut dismissed = use_signal(|| false);
    let passed = reason == Reason::Pass;
    let message = match reason {
        Reason::Protection => "Load protection tripped",
        Reason::Pass => "Reading within limits",
        Reason::Below => "Reading below minimum",
        _ => "Reading above maximum",
    };
    rsx! {
        if prompt && !dismissed(){
            div {
                role:if passed{"status"}else{"alert"},
                class:"load-status",
                "data-failure":"{!passed}",
                b {"{message}"}
                button {
                    r#type:"button",
                    onclick:move |_|dismissed.set(true),
                    "Dismiss"
                }
            }
        }
        if sound {
            div {"data-rsx-slot":if passed{"passSound"}else{"failSound"}}
        }
    }
}
