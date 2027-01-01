use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Header {
    reference: String,
    name: String,
    model: String,
    close: String,
    collapsed: Option<bool>,
}
#[derive(Serialize)]
enum PanelCommand {
    Close,
    Collapse(bool),
}
crate::instrument_view!(InstrumentHeader, Header, PanelCommand, header);

fn header(s: &Header, send: Callback<PanelCommand>) -> Element {
    let verb = if s.collapsed == Some(true) {
        "Restore"
    } else {
        "Minimize"
    };
    let action = format!("{verb} {}", s.name.to_lowercase());
    rsx! {
        strong {
            if !s.reference.is_empty() {
                "{s.reference} · "
            }
            "{s.name}"
        }
        span { "{s.model}" }
        if let Some(collapsed) = s.collapsed {
            button {
                r#type: "button",
                aria_label: "{action}",
                title: "{action}",
                aria_expanded: (!collapsed).to_string(),
                onclick: move |_| send.call(PanelCommand::Collapse(!collapsed)),
                if collapsed {
                    "□"
                } else {
                    "−"
                }
            }
        }
        button {
            r#type: "button",
            aria_label: "{s.close}",
            title: "{s.close}",
            onclick: move |_| send.call(PanelCommand::Close),
            "×"
        }
    }
}

#[derive(Deserialize)]
struct Log {
    name: String,
    recording: bool,
    live: bool,
    wrapped: bool,
    length: usize,
}
#[derive(Serialize)]
enum LogCommand {
    Toggle,
    Download,
    Clear,
}
crate::instrument_view!(InstrumentLog, Log, LogCommand, log);

fn log(s: &Log, send: Callback<LogCommand>) -> Element {
    log_view(s, move |cmd| send.call(cmd))
}

fn log_view(s: &Log, dispatch: impl Fn(LogCommand) + 'static) -> Element {
    let send = std::rc::Rc::new(dispatch);
    let empty = s.length == 0;
    rsx! {
        div {
            class: "vi-record",
            role: "group",
            aria_label: "{s.name} data log",
            button {
                r#type: "button",
                aria_pressed: "{s.recording}",
                disabled: !s.recording && !s.live,
                title: "Keep collecting data when this panel closes",
                onclick: {
                    let send = send.clone();
                    move |_| send(LogCommand::Toggle)
                },
                if s.recording {
                    "Stop log"
                } else {
                    "Log data"
                }
            }
            span { title: "Most recent 65,536 values",
                if s.wrapped {
                    "Latest "
                }
                "{s.length}"
            }
            button {
                r#type: "button",
                disabled: empty,
                onclick: {
                    let send = send.clone();
                    move |_| send(LogCommand::Download)
                },
                "CSV"
            }
            button {
                r#type: "button",
                disabled: s.recording || empty,
                onclick: move |_| send(LogCommand::Clear),
                "Clear log"
            }
            if s.recording && empty {
                small { "Waiting for data. Check the connections and start acquisition." }
            }
        }
    }
}

#[derive(Deserialize)]
struct Rack {
    picked: Option<Picked>,
    logs: Vec<Recording>,
}
#[derive(Deserialize)]
struct Picked {
    id: u64,
    name: String,
    model: String,
    pins: Option<Vec<bool>>,
}
#[derive(Deserialize)]
struct Recording {
    key: String,
    id: u64,
    log: Log,
    status: Option<String>,
    error: Option<String>,
    show: bool,
}
#[derive(Serialize)]
enum RackCommand {
    Open(u64),
    Log(String, LogCommand),
}
crate::instrument_view!(InstrumentRack, Rack, RackCommand, rack);

fn rack(s: &Rack, send: Callback<RackCommand>) -> Element {
    rsx! {
        section { class: "vi-rack", aria_label: "Schematic instruments",
            if let Some(p) = &s.picked {
                button {
                    r#type: "button",
                    onclick: {
                        let id = p.id;
                        move |_| send.call(RackCommand::Open(id))
                    },
                    "Open {p.name} · {p.model}"
                }
                if let Some(pins) = &p.pins {
                    small { "{pins.iter().filter(|v| **v).count()}/{pins.len()} pins connected" }
                }
            }
            for entry in &s.logs {
                div { key: "{entry.key}",
                    strong {
                        "{entry.log.name} · "
                        if entry.log.recording {
                            "Logging"
                        } else {
                            {entry.status.as_deref().unwrap_or("Recorded")}
                        }
                    }
                    if let Some(message) = &entry.error {
                        small { role: "alert", "{message}" }
                    }
                    if entry.show {
                        button {
                            r#type: "button",
                            onclick: {
                                let id = entry.id;
                                move |_| send.call(RackCommand::Open(id))
                            },
                            "Show {entry.log.name}"
                        }
                    }
                    {
                        let key = entry.key.clone();
                        log_view(&entry.log, move |cmd| send.call(RackCommand::Log(key.clone(), cmd)))
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Meter {
    Impedance,
    Lcr,
    Voltmeter,
    Ammeter,
}
impl Meter {
    const fn title(self) -> &'static str {
        match self {
            Self::Impedance => "impedance meter",
            Self::Lcr => "LCR meter",
            Self::Voltmeter => "voltmeter",
            Self::Ammeter => "ammeter",
        }
    }
}
#[derive(Deserialize)]
struct Launcher {
    device: Meter,
    available: bool,
    tabs: Vec<Meter>,
}
#[derive(Serialize)]
enum MeterCommand {
    Open(Meter),
}
crate::instrument_view!(MeterLauncher, Launcher, MeterCommand, launcher);
fn launcher(s: &Launcher, send: Callback<MeterCommand>) -> Element {
    let choices: &[Meter] = match s.device {
        Meter::Impedance | Meter::Lcr => &[Meter::Impedance, Meter::Lcr],
        _ => std::slice::from_ref(&s.device),
    };
    rsx! {
        section { class: "quick-meters", aria_label: "Quick measurements",
            for &device in choices {
                button {
                    class: "quick-open",
                    disabled: !s.available,
                    onclick: move |_| send.call(MeterCommand::Open(device)),
                    if s.tabs.contains(&device) {
                        "Show "
                    } else {
                        "Open "
                    }
                    "{device.title()}"
                }
            }
            if choices.len() > 1 && s.tabs.len() > 1 {
                small {
                    "Use the same frequency and mode in both views, or stop one meter before changing the other."
                }
            }
        }
    }
}
