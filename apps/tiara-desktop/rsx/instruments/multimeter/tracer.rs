use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Trace {
    draft: BTreeMap<String, String>,
    error: Option<String>,
    busy: bool,
    captured: bool,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum TraceCommand {
    BackCommand,
    MeasureCommand,
    EditCommand { draft: BTreeMap<String, String> },
}

enum Edit {
    Device(&'static str),
    Characteristic(String),
    Field(&'static str, String),
}

fn preset(
    device: &str,
    mode: &str,
    previous: Option<&BTreeMap<String, String>>,
) -> Option<BTreeMap<String, String>> {
    let previous = previous.map(serde_json::to_string).transpose().ok()?;
    let result = super::meter_math::characteristic_preset(device, mode, previous).ok()?;
    serde_json::from_str(&result).ok()
}

impl Edit {
    fn apply(self, draft: &BTreeMap<String, String>) -> Option<BTreeMap<String, String>> {
        let device = &draft["device"];
        match self {
            Self::Device(next) => {
                if device == next {
                    return None;
                }
                let mode = if next == "diode" {
                    "diode"
                } else if device == "diode" {
                    "output"
                } else {
                    &draft["mode"]
                };
                let previous = (device != "diode" && next != "diode").then_some(draft);
                let mut updated = preset(next, mode, previous)?;
                for key in ["temperaturesC", "points"] {
                    updated.insert(key.into(), draft[key].clone());
                }
                Some(updated)
            }
            Self::Characteristic(mode) => preset(device, &mode, Some(draft)),
            Self::Field(key, value) => {
                let mut updated = draft.clone();
                updated.insert(key.into(), value);
                Some(updated)
            }
        }
    }
}

fn caption(mode: &str) -> &'static str {
    match mode {
        "input" => "Input · IB vs VBE",
        "output" => "Output · IC vs VCE",
        "transfer" => "Transfer · IC vs VBE",
        _ => "Diode I–V",
    }
}

crate::instrument_view!(CurveTracer, Trace, TraceCommand, tracer);

fn tracer(view: &Trace, send: Callback<TraceCommand>) -> Element {
    let draft = view.draft.clone();
    let edit = use_callback(move |action: Edit| {
        if let Some(draft) = action.apply(&draft) {
            send.call(TraceCommand::EditCommand { draft });
        }
    });
    let device = &view.draft["device"];
    let mode = &view.draft["mode"];
    let diode = device == "diode";
    let axis = match mode.as_str() {
        "diode" => "VAK",
        "output" => "VCE",
        _ => "VBE",
    };
    let field = |field: &'static str, label: &str| {
        let value = &view.draft[field];
        rsx! {
            label {"{label}"
                input {r#type:"text",spellcheck:"false",autocomplete:"off",value:"{value}",
                    oninput:move|e|edit.call(Edit::Field(field, e.value()))}
            }
        }
    };
    rsx! {
        div {class:"dmm-tracer",
            div {class:"dmm-trace-row",
                button {class:"vi-key",r#type:"button",onclick:move |_|send.call(TraceCommand::BackCommand),"← Meter"}
                strong {"Device characteristics"} small {"Isolated virtual fixture"}
            }
            div {class:"dmm-trace-body",
                form {onsubmit:move |e|{e.prevent_default();send.call(TraceCommand::MeasureCommand);},
                    div {class:"dmm-trace-row",
                        for (id,label) in [("diode","Diode"),("npn","NPN"),("pnp","PNP")]{
                            button {class:"vi-key",r#type:"button",aria_pressed:"{device==id}",
                                onclick:move |_|edit.call(Edit::Device(id)),
                                span {class:"vi-lamp",aria_hidden:"true"} "{label}"}
                        }
                    }
                    if !diode {
                        label {"Characteristic"
                            select {aria_label:"Characteristic",value:"{mode}",
                                onchange:move|e|edit.call(Edit::Characteristic(e.value())),
                                for id in ["output","input","transfer"] {option {value:id,selected:mode==id,{caption(id)}}}
                            }
                        }
                    }
                    div {class:"dmm-trace-fields",
                        {field("startV",&format!("{axis} start (V)"))}
                        {field("stopV",&format!("{axis} stop (V)"))}
                    }
                    if !diode {{field("biases",if mode=="output" {"Base currents IB (A)"}else{"Collector voltages VCE (V)"})}}
                    {field("temperaturesC","Junction temperatures (°C)")}
                    small {"Separate values with commas. Up to eight per list. The first temperature is the reference."}
                    details {
                        summary {"Model and resolution"}
                        div {class:"dmm-trace-fields",
                            {field("saturationA","IS (A)")} {field("emission","Emission N")}
                            if !diode {
                                {field("beta","Gain β")} {field("betaExponent","Gain exponent XTB")} {field("earlyV","Early VAF (V)")}
                            }
                            {field("points","Samples")}
                        }
                        small {"Nominal 27 °C. " if !diode {"Set VAF to 0 to disable the Early effect. "} "No breakdown or self-heating."}
                    }
                    if let Some(message)=&view.error {span {role:"alert","{message}"}}
                    button {r#type:"submit",class:"vi-key dmm-sweep",disabled:view.busy,
                        if view.busy {"Sweeping…"}else{"Trace curves"}}
                }
                div {class:"dmm-curve-display",
                    if view.captured {div {"data-rsx-slot":"plot"}}
                    else {div {class:"dmm-trace-empty",strong {{caption(mode)}} p {"Choose the bias and temperature steps, then trace the device."}}}
                    {ports(diode,device=="pnp")}
                }
            }
            small {"Uses the model values above. No current is injected into the schematic. The curve CSV is separate from the live meter log."}
        }
    }
}

fn ports(diode: bool, pnp: bool) -> Element {
    rsx! {
        div {class:"dmm-port-map",
            svg {view_box:"0 0 170 82",width:"170",role:"img",
                "aria-label":if diode {"Anode to cathode"}else{"Base–emitter input and collector–emitter output, shared emitter"},
                g {fill:"none",stroke:"currentColor",stroke_width:"2",stroke_linejoin:"round",
                    circle {cx:"18",cy:"40",r:"4"}
                    if diode {
                        path {d:"M22 40H148M69 22V58L101 40ZM101 22V58"} circle {cx:"152",cy:"40",r:"4"}
                    } else {
                        path {d:"M22 40H72M72 21V59M72 31L102 12H148M72 49L102 68H148M102 68H22"}
                        path {fill:"currentColor",d:if pnp {"M79 54L92 56L87 64Z"}else{"M98 65L86 63L90 55Z"}}
                        circle {cx:"18",cy:"68",r:"4"} circle {cx:"152",cy:"12",r:"4"} circle {cx:"152",cy:"68",r:"4"}
                        circle {cx:"102",cy:"68",r:"2",fill:"currentColor"}
                    }
                }
                g {fill:"currentColor",font_size:"13",font_weight:"bold",
                    text {x:"1",y:"44",if diode {"A"}else{"B"}}
                    text {x:"160",y:if diode {"44"}else{"16"},if diode {"K"}else{"C"}}
                    if !diode {text {x:"1",y:"72","E"} text {x:"160",y:"72","E"}}
                }
            }
            div {
                if diode {strong {"Two terminals"} p {"Sweep anode to cathode."}}
                else {
                    strong {"Common emitter · two ports"} p {"Input B–E · Output C–E"}
                    small {if pnp {"Use negative voltages and base currents."}else{"Use positive voltages and base currents."}}
                }
            }
        }
    }
}
