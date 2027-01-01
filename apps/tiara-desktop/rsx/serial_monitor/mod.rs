//! Modeless simulated UART terminal. The native session serializes polls and commands.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(SerialMonitor, Snapshot, MonitorCommand, render);

#[derive(Deserialize)]
struct Channel {
    net: u32,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    title: String,
    inputs: Vec<Channel>,
    outputs: Vec<Channel>,
    issue: Option<String>,
    sequence_issue: Option<String>,
    enabled: bool,
    connected: bool,
    busy: bool,
    error: String,
    received: String,
    sent: u32,
}

impl Snapshot {
    fn available(&self) -> bool {
        self.issue.as_deref().is_none_or(str::is_empty) && !self.outputs.is_empty()
    }

    fn diagnostic(&self) -> Option<&str> {
        if !self.error.is_empty() {
            return Some(&self.error);
        }
        (!self.available()).then(|| {
            self.issue.as_deref().filter(|s| !s.is_empty()).unwrap_or(
                "Choose a digital circuit with a readable gate output, then reopen the monitor.",
            )
        })
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Parity {
    None,
    Even,
    Odd,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    tx: u32,
    rx: u32,
    baud: u32,
    data_bits: u8,
    stop_bits: u8,
    parity: Parity,
}

impl Config {
    fn new(view: &Snapshot) -> Self {
        Self {
            tx: view.inputs.first().map_or(0, |port| port.net),
            rx: view.outputs.first().map_or(0, |port| port.net),
            baud: 115_200,
            data_bits: 8,
            stop_bits: 1,
            parity: Parity::None,
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Action {
    Connect { config: Config },
    Disconnect,
    Advance,
    Send { text: String, cr: bool, lf: bool },
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum MonitorCommand {
    MountedEvent,
    CloseCommand,
    EditCommand,
    ClearCommand,
    RunCommand { action: Action },
}

fn settings(view: &Snapshot, mut config: Signal<Config>) -> Element {
    let uart = config();
    let baud = if uart.baud == 0 {
        String::new()
    } else {
        uart.baud.to_string()
    };
    rsx! {
        fieldset {
            disabled: view.busy || view.connected || !view.available(),
            aria_label: "UART configuration",
            label {
                "TX · Drive input"
                select {
                    value: "{uart.tx}",
                    onchange: move |event| if let Ok(net) = event.value().parse() {
                        config.write().tx = net;
                    },
                    option {
                        value: "0",
                        selected: uart.tx == 0,
                        "Listen only"
                    }
                    for port in &view.inputs {
                        option {
                            value: "{port.net}",
                            selected: uart.tx == port.net,
                            "{port.name} · N{port.net}"
                        }
                    }
                }
            }
            label {
                "RX · Read output"
                select {
                    value: "{uart.rx}",
                    onchange: move |event| if let Ok(net) = event.value().parse() {
                        config.write().rx = net;
                    },
                    for port in &view.outputs {
                        option {
                            value: "{port.net}",
                            selected: uart.rx == port.net,
                            "{port.name} · N{port.net}"
                            if uart.tx == port.net { " (loopback)" }
                        }
                    }
                }
            }
            label {
                "Baud"
                input {
                    r#type: "number",
                    min: "1",
                    max: "100000000",
                    required: true,
                    list: "{view.title}-rates",
                    value: baud,
                    oninput: move |event| config.write().baud = event.value().parse().unwrap_or_default(),
                }
            }
            datalist {
                id: "{view.title}-rates",
                for rate in [1200, 2400, 4800, 9600, 19_200, 38_400, 57_600, 115_200, 230_400, 460_800, 921_600] {
                    option { value: "{rate}" }
                }
            }
            {framing(config)}
        }
    }
}

fn framing(mut config: Signal<Config>) -> Element {
    let uart = config();
    rsx! {
        label {
            "Data bits"
            select {
                value: "{uart.data_bits}",
                onchange: move |event| if let Ok(bits) = event.value().parse() {
                    config.write().data_bits = bits;
                },
                for bits in 5..=8 {
                    option {
                        selected: uart.data_bits == bits,
                        value: "{bits}",
                        "{bits}"
                    }
                }
            }
        }
        label {
            "Parity"
            select {
                value: match uart.parity { Parity::None => "none", Parity::Odd => "odd", Parity::Even => "even" },
                onchange: move |event| config.write().parity = match event.value().as_str() {
                    "odd" => Parity::Odd,
                    "even" => Parity::Even,
                    _ => Parity::None,
                },
                option {
                    value: "none",
                    "None"
                }
                option {
                    value: "even",
                    "Even"
                }
                option {
                    value: "odd",
                    "Odd"
                }
            }
        }
        label {
            "Stop bits"
            select {
                value: "{uart.stop_bits}",
                onchange: move |event| if let Ok(bits) = event.value().parse() {
                    config.write().stop_bits = bits;
                },
                option { "1" }
                option { "2" }
            }
        }
    }
}

fn connection(view: &Snapshot, config: Signal<Config>, send: Callback<MonitorCommand>) -> Element {
    let connected = view.connected;
    let listening = config().tx == 0;
    let issue = view.sequence_issue.as_deref().filter(|s| !s.is_empty());
    rsx! {
        form {
            class: "serial-settings",
            onsubmit: move |event| {
                event.prevent_default();
                let action = if connected { Action::Disconnect } else { Action::Connect { config: config() } };
                send.call(MonitorCommand::RunCommand { action });
            },
            {settings(view, config)}
            div {
                class: "serial-row",
                button {
                    r#type: "submit",
                    class: "serial-primary",
                    disabled: view.busy || !view.available(),
                    if connected { "Disconnect" } else { "Connect" }
                }
                span { class: "toolbar-spacer" }
                span {
                    "Timed sequence · "
                    if issue.is_some() { "Unavailable" } else if !listening && view.enabled { "On" } else { "Off" }
                }
                button {
                    r#type: "button",
                    disabled: view.busy || listening || issue.is_some(),
                    onclick: move |_| send.call(MonitorCommand::EditCommand),
                    "Set…"
                }
            }
        }
        if let Some(message) = issue { p { "{message}" } }
        if let Some(message) = view.diagnostic() {
            p { role: "alert", "{message}" }
        }
    }
}

fn receiver(view: &Snapshot, send: Callback<MonitorCommand>) -> Element {
    rsx! {
        div {
            class: "serial-row",
            label { r#for: "{view.title}-rx", "Received data" }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                title: "Advance the simulation by 16 UART frames without sending data",
                disabled: view.busy || !view.connected,
                onclick: move |_| send.call(MonitorCommand::RunCommand { action: Action::Advance }),
                "Receive"
            }
            button {
                r#type: "button",
                onclick: move |_| send.call(MonitorCommand::ClearCommand),
                "Clear received"
            }
        }
        textarea {
            id: "{view.title}-rx",
            readonly: true,
            spellcheck: "false",
            value: "{view.received}",
            placeholder: "Waiting for simulated RX data…",
        }
    }
}

fn transmitter(view: &Snapshot, listening: bool, send: Callback<MonitorCommand>) -> Element {
    let mut text = use_signal(String::new);
    let mut cr = use_signal(|| true);
    let mut lf = use_signal(|| false);
    let disabled = view.busy || !view.connected || listening;
    use_effect(use_reactive((&view.sent,), move |_| text.write().clear()));
    rsx! {
        form {
            onsubmit: move |event| {
                event.prevent_default();
                if !disabled {
                    send.call(MonitorCommand::RunCommand {
                        action: Action::Send { text: text(), cr: cr(), lf: lf() },
                    });
                }
            },
            div {
                class: "serial-row",
                label { r#for: "{view.title}-tx", "Send now" }
                span { class: "toolbar-spacer" }
                label {
                    input {
                        r#type: "checkbox",
                        disabled: listening,
                        checked: cr(),
                        onchange: move |event| cr.set(event.checked()),
                    }
                    "Add CR"
                }
                label {
                    input {
                        r#type: "checkbox",
                        disabled: listening,
                        checked: lf(),
                        onchange: move |event| lf.set(event.checked()),
                    }
                    "Add LF"
                }
            }
            div {
                class: "serial-row",
                input {
                    id: "{view.title}-tx",
                    disabled: listening,
                    readonly: view.busy,
                    r#type: "text",
                    spellcheck: "false",
                    value: text(),
                    oninput: move |event| text.set(event.value()),
                }
                button {
                    class: "serial-primary",
                    r#type: "submit",
                    disabled,
                    "Send"
                }
            }
        }
    }
}

fn render(view: &Snapshot, send: Callback<MonitorCommand>) -> Element {
    let config = use_signal(|| Config::new(view));
    rsx! {
        section {
            class: "serial-monitor island",
            role: "dialog",
            aria_modal: "false",
            aria_labelledby: "{view.title}",
            tabindex: "-1",
            onmounted: move |_| send.call(MonitorCommand::MountedEvent),
            header {
                class: "serial-row",
                tabindex: "0",
                aria_label: "Move Serial monitor",
                h2 { id: "{view.title}", "Serial monitor" }
                span {
                    class: "serial-state",
                    "data-connected": "{view.connected}",
                    role: "status",
                    if view.connected { "Connected" } else { "Disconnected" }
                }
                button {
                    r#type: "button",
                    aria_label: "Close Serial monitor",
                    disabled: view.busy,
                    onclick: move |_| send.call(MonitorCommand::CloseCommand),
                    "×"
                }
            }
            div {
                class: "serial-body",
                {connection(view, config, send)}
                {receiver(view, send)}
                {transmitter(view, config().tx == 0, send)}
                small { "Simulated UART · Windows-1252 · Up to 4,096 bytes per connection, including line endings and timed data." }
            }
            div { "data-rsx-slot": "sequence" }
        }
    }
}
