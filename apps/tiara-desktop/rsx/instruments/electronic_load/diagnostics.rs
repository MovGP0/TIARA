use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Report {
    failed: bool,
    label: String,
    elapsed: String,
    capacity: Option<f64>,
    demand: Option<String>,
    trip: Option<String>,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum Action {
    DismissCommand,
    ModeCommand { mode: String },
    PreferenceCommand { key: &'static str, checked: bool },
    CutoffCommand { key: &'static str, checked: bool },
}
crate::instrument_view!(LoadDiagnosticStatus, Report, Action, report);
fn report(view: &Report, _: Callback<Action>) -> Element {
    rsx! {
        div {class:"load-status","data-failure":"{view.failed}",
            b {role:"status","{view.label}"}
            span {"Elapsed {view.elapsed}"}
            if let Some(value)=view.capacity {span {"{value} mAh"}}
            if let Some(value)=&view.demand {span {"Demand {value}"}}
            if let Some(value)=&view.trip {span {"Trip {value}"}}
        }
    }
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
enum Diagnostic {
    Charger,
    Battery {
        stop_volts: Option<f64>,
        stop_seconds: Option<f64>,
        stop_mah: Option<f64>,
    },
    Ocp,
    Opp,
}
crate::instrument_view!(LoadDiagnostics, Diagnostic, Action, diagnostics);
fn diagnostics(view: &Diagnostic, send: Callback<Action>) -> Element {
    let fields = match view {
        Diagnostic::Charger => {
            rsx! {div {"data-rsx-slot":"current"} div {"data-rsx-slot":"voltage"}}
        }
        Diagnostic::Battery {
            stop_volts,
            stop_seconds,
            stop_mah,
        } => rsx! {
            div {"data-rsx-slot":"current"}
            for (key,label,value) in [("stopVolts","Voltage",stop_volts),("stopSeconds","Time",stop_seconds),("stopMah","Capacity",stop_mah)] {
                div {class:"load-cutoff",
                    label {input {r#type:"checkbox",checked:value.is_some(),
                        onchange:move|e|send.call(Action::CutoffCommand{key,checked:e.checked()})} "{label}"}
                    if value.is_some(){div {"data-rsx-slot":"{key}"}}
                }
            }
        },
        Diagnostic::Ocp | Diagnostic::Opp => rsx! {
            for key in ["start","delaySeconds","step","stepSeconds","tripVolts","timeoutSeconds","minimum","maximum"] {
                div {"data-rsx-slot":"{key}"}
            }
        },
    };
    rsx! {
        div {class:"load-grid",{fields}}
        if matches!(view,Diagnostic::Battery{..}){
            small {"Discharge stops at the first selected cutoff. Each start resets elapsed time and capacity."}
        }
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The four preferences can be toggled independently"
)]
struct Factory {
    mode: String,
    pass_tip: bool,
    fail_tip: bool,
    pass_sound: bool,
    fail_sound: bool,
}
crate::instrument_view!(FactoryControls, Factory, Action, factory);
fn factory(view: &Factory, send: Callback<Action>) -> Element {
    let quantity = if view.mode == "cc" {
        "voltage"
    } else {
        "current"
    };
    rsx! {
        div {class:"load-grid",
            label {"Factory mode"
                select {value:"{view.mode}",onchange:move|e|send.call(Action::ModeCommand{mode:e.value()}),
                    option {value:"cc","CC · Check voltage"} option {value:"cv","CV · Check current"}
                }
            }
            div {"data-rsx-slot":"working"} div {"data-rsx-slot":"minimum"} div {"data-rsx-slot":"maximum"}
        }
        div {class:"load-grid",
            for (key,label,checked) in [("passTip","Pass prompt",view.pass_tip),("failTip","Fail prompt",view.fail_tip),
                ("passSound","Pass sound",view.pass_sound),("failSound","Fail sound",view.fail_sound)] {
                label {class:"load-check",
                    input {r#type:"checkbox",checked,onchange:move|e|send.call(Action::PreferenceCommand{key,checked:e.checked()})}
                    "{label}"
                }
            }
        }
        small {"Each settled {quantity} is checked against both limits. The input stays on until stopped or protected."}
    }
}
#[derive(Deserialize)]
struct TestResult {
    passed: Option<bool>,
    measured: Option<String>,
    window: Option<String>,
}
crate::instrument_view!(FactoryResult, TestResult, Action, result);
fn result(view: &TestResult, _: Callback<Action>) -> Element {
    rsx! {
        if let Some(passed)=view.passed {
            div {class:"load-status","data-failure":"{!passed}",
                b {if passed {"PASS"} else {"FAIL"}}
                if let Some(measured)=&view.measured {span {"{measured}"}}
                span {"{view.window.as_deref().unwrap_or_default()}"}
            }
        } else {div {class:"load-status","Factory test stopped"}}
    }
}

#[derive(Deserialize)]
struct Alert {
    passed: bool,
    prompt: bool,
    muted: bool,
    message: String,
}
crate::instrument_view!(FactoryAlert, Alert, Action, alert);
fn alert(view: &Alert, send: Callback<Action>) -> Element {
    rsx! {
        if view.prompt{
            div {role:if view.passed {"status"}else{"alert"},class:"load-status","data-failure":"{!view.passed}",
                b {"{view.message}"} button {r#type:"button",onclick:move |_|send.call(Action::DismissCommand),"Dismiss"}
            }
        }
        if view.muted {small {"Factory sound unavailable"}}
    }
}
