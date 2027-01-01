//! Measurement preferences have a sheet-scoped draft. Device reservations
//! take effect immediately and must not overwrite staged preferences.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

crate::instrument_view!(MeasurementOptionsDialog, Snapshot, Message, render);

const CHANGED_OWNER: &str = "The active schematic changed. Close T&M Options and reopen it.";
const INCOMPLETE: &str = "The measurement options response is incomplete.";
const UNCONFIRMED: &str = "The requested measurement options could not be confirmed.";
const REFRESH: &str = "Select Refresh to check the current device and reservation.";

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    owner: String,
    busy: bool,
    services: std::collections::BTreeMap<String, String>,
    submit: u32,
    help: Option<HelpRequest>,
    reply: Option<Reply>,
}

#[derive(Deserialize)]
struct HelpRequest {
    sequence: u32,
    toggle: bool,
}

#[derive(Deserialize)]
struct Reply {
    sequence: u32,
    kind: Operation,
    result: Value,
    error: Option<String>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Operation {
    Read,
    Setup,
    Apply,
    Hardware,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Values {
    generator_matching: bool,
    disable_hardware: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Request {
    Refresh {
        owner: String,
    },
    Connect {
        owner: String,
        id: String,
    },
    Disconnect {
        owner: String,
        token: String,
    },
    Information {
        owner: String,
        token: String,
    },
    Read {
        owner: String,
    },
    Setup {
        owner: String,
    },
    Apply {
        owner: String,
        expected: Values,
        #[serde(flatten)]
        values: Values,
    },
}

#[derive(Serialize)]
enum Message {
    MeasurementQuery(Request),
    HelpEvent(bool),
    HardwareEvent(Value),
    EmptyEvent(bool),
    PreferenceEvent(bool),
    CloseCommand(bool),
    ErrorEvent(String),
}

struct Options {
    expected: Values,
    draft: Values,
    matching: Option<String>,
    setup: Option<String>,
}

#[derive(Default)]
struct Editor {
    options: Option<Options>,
    hardware: Option<Hardware>,
    selected: String,
    help: bool,
    failed: bool,
    reply: u32,
    submit: u32,
    help_sequence: u32,
}

fn reason(result: &Value, key: &str) -> Option<String> {
    result[key].as_str().map(str::to_owned)
}

impl Editor {
    fn hardware(&mut self, model: &Snapshot, info: &Value) -> Result<Message, &'static str> {
        if info["owner"] != model.owner {
            return Err(CHANGED_OWNER);
        }
        // A friendly name is not an identity. Keep only a surviving device ID.
        let hardware = Hardware::deserialize(info).map_err(|_| INCOMPLETE)?;
        if let Some(session) = &hardware.session {
            self.selected.clone_from(&session.id);
        } else if !hardware
            .devices
            .iter()
            .any(|device| device.id == self.selected)
        {
            self.selected.clear();
        }
        self.hardware = Some(hardware);
        Ok(Message::HardwareEvent(info.clone()))
    }

    fn receive(
        &mut self,
        model: &Snapshot,
        reply: &Reply,
        send: Callback<Message>,
    ) -> Result<(), &'static str> {
        let data = &reply.result;
        if data["owner"] != model.owner {
            return Err(CHANGED_OWNER);
        }
        if reply.kind == Operation::Hardware {
            send.call(self.hardware(model, data)?);
            return Ok(());
        }
        let values = Values::deserialize(data).map_err(|_| INCOMPLETE)?;
        let disabled = values.disable_hardware;
        match reply.kind {
            Operation::Read => {
                self.options = Some(Options {
                    expected: values,
                    draft: values,
                    matching: reason(data, "matchingUnavailable"),
                    setup: reason(data, "setupUnavailable"),
                });
                send.call(Message::PreferenceEvent(disabled));
            }
            Operation::Apply => {
                let options = self.options.as_ref().ok_or(INCOMPLETE)?;
                if values != options.draft {
                    return Err(UNCONFIRMED);
                }
                let changed = values.generator_matching != options.expected.generator_matching;
                if changed && data["documentOwner"] != model.owner {
                    return Err(CHANGED_OWNER);
                }
                send.call(Message::PreferenceEvent(disabled));
                send.call(Message::CloseCommand(changed));
            }
            Operation::Setup => {
                let update = if data["hardware"].is_null() {
                    Message::EmptyEvent(disabled)
                } else {
                    self.hardware(model, &data["hardware"])?
                };
                if let Some(options) = &mut self.options {
                    options.setup = reason(data, "setupUnavailable");
                }
                send.call(update);
            }
            Operation::Hardware => unreachable!(),
        }
        Ok(())
    }

    fn sync(&mut self, model: &Snapshot, send: Callback<Message>) {
        if let Some(request) = &model.help
            && self.help_sequence != request.sequence
        {
            self.help_sequence = request.sequence;
            self.help = !request.toggle || !self.help;
            send.call(Message::HelpEvent(self.help));
        }
        if let Some(reply) = &model.reply
            && self.reply != reply.sequence
        {
            self.reply = reply.sequence;
            let error = reply
                .error
                .clone()
                .or_else(|| self.receive(model, reply, send).err().map(str::to_owned));
            self.failed = error.is_some();
            if let Some(message) = error {
                if reply.kind != Operation::Apply
                    && message != CHANGED_OWNER
                    && let Some(hardware) = &mut self.hardware
                {
                    hardware.notice = Some(REFRESH.to_owned());
                }
                send.call(Message::ErrorEvent(message));
            }
        }
        if self.submit != model.submit {
            self.submit = model.submit;
            if let Some(options) = &self.options {
                send.call(Message::MeasurementQuery(Request::Apply {
                    owner: model.owner.clone(),
                    expected: options.expected,
                    values: options.draft,
                }));
            }
        }
    }
}

fn render(model: &Snapshot, send: Callback<Message>) -> Element {
    let mut editor = use_signal(Editor::default);
    let snapshot = use_context::<Signal<Snapshot>>();
    use_effect(move || {
        send.call(Message::MeasurementQuery(Request::Read {
            owner: snapshot.peek().owner.clone(),
        }));
    });
    use_effect(move || editor.write().sync(&snapshot.read(), send));
    let state = editor.read();
    let owner = model.owner.clone();
    rsx! {
        if let Some(options) = &state.options {
            {fields(model, options, editor, send)}
        } else if state.failed {
            button {
                r#type: "button",
                onclick: move |_| {
                    editor.write().failed = false;
                    send.call(Message::MeasurementQuery(Request::Read { owner: owner.clone() }));
                },
                "Retry"
            }
        } else {
            p { role: "status", "Reading measurement options…" }
        }
        for hardware in state.hardware.iter() {
            section {
                key: "{state.reply}-{model.busy}",
                class: "measurement-hardware",
                aria_label: "Hardware setup",
                {hardware_panel(model, hardware, editor, send)}
            }
        }
        div {
            id: "{model.id}-help",
            hidden: !state.help,
            class: "measurement-help",
            strong { "How these settings work" }
            p { "Generator matching records your choice for this schematic. Automatic synchronization is not yet available." }
            p { "Clearing Disable Hardware allows TIARA to use an installed hardware provider. It does not install a provider or connect a device." }
            p { "Choose OK to save both preferences. Cancel discards preference edits only." }
            if state.hardware.is_some() {
                p { "Reservations end when you release the device, change schematic or scope, disable hardware, exit TIARA, or TIARA detects device removal. Refresh checks for changes without choosing a different device." }
            }
        }
    }
}

fn fields(
    model: &Snapshot,
    options: &Options,
    mut editor: Signal<Editor>,
    send: Callback<Message>,
) -> Element {
    let owner = model.owner.clone();
    let unavailable = options
        .matching
        .as_ref()
        .is_some_and(|reason| !reason.is_empty());
    let disabled = options.draft.disable_hardware;
    let setup_disabled = disabled
        || options
            .setup
            .as_ref()
            .is_some_and(|reason| !reason.is_empty());
    let matching = options.matching.as_deref().unwrap_or(
        "This file stores your preference for matching signal sources to measurement generators. Live hardware synchronization is not yet available."
    );
    let setup = options.setup.as_deref().unwrap_or(if disabled {
        "Clear Disable Hardware to use hardware setup."
    } else {
        "Find USB measurement devices in Windows."
    });
    rsx! {
        div { class: "measurement-values",
            fieldset { class: "dialog-options",
                legend { "This schematic" }
                label {
                    input {
                        r#type: "checkbox",
                        disabled: unavailable,
                        checked: options.draft.generator_matching,
                        aria_describedby: "{model.id}-matching",
                        onmounted: move |event| async move {
                            if !unavailable { let _ = event.set_focus(true).await; }
                        },
                        onchange: move |event| {
                            if let Some(values) = &mut editor.write().options {
                                values.draft.generator_matching = event.checked();
                            }
                        },
                    }
                    "Generator matching"
                }
                p { id: "{model.id}-matching", "{matching}" }
            }
            fieldset { class: "dialog-options",
                legend { "All schematics" }
                label {
                    input {
                        r#type: "checkbox",
                        checked: disabled,
                        aria_describedby: "{model.id}-hardware",
                        onmounted: move |event| async move {
                            if unavailable { let _ = event.set_focus(true).await; }
                        },
                        onchange: move |event| {
                            if let Some(values) = &mut editor.write().options {
                                values.draft.disable_hardware = event.checked();
                            }
                        },
                    }
                    "Disable Hardware"
                }
                p { id: "{model.id}-hardware", "Simulated instruments remain available with either setting." }
                button {
                    r#type: "button",
                    aria_describedby: "{model.id}-setup",
                    disabled: setup_disabled,
                    onclick: move |_| send.call(Message::MeasurementQuery(Request::Setup { owner: owner.clone() })),
                    "HW Setup..."
                }
                p { id: "{model.id}-setup", "{setup}" }
            }
        }
    }
}

#[derive(Deserialize)]
struct Hardware {
    devices: Vec<Device>,
    session: Option<Session>,
    testcard: Option<Testcard>,
    notice: Option<String>,
    services: Vec<Service>,
}

#[derive(Deserialize)]
struct Device {
    id: String,
    name: String,
    unavailable: Option<String>,
}

#[derive(Deserialize)]
struct Session {
    id: String,
    token: String,
}

#[derive(Deserialize)]
struct Testcard {
    active: Option<Card>,
}

#[derive(Deserialize)]
struct Card {
    name: String,
}

#[derive(Deserialize)]
struct Service {
    command: String,
    unavailable: Option<String>,
}

fn choose_device(mut editor: Signal<Editor>, event: &KeyboardEvent) {
    if event.is_composing() || !event.modifiers().is_empty() {
        return;
    }
    let down = match event.key() {
        Key::ArrowDown => true,
        Key::ArrowUp => false,
        _ => return,
    };
    event.prevent_default();
    let state = editor.read();
    let Some(hardware) = &state.hardware else {
        return;
    };
    let devices = &hardware.devices;
    let current = devices.iter().position(|item| item.id == state.selected);
    let next = if down {
        let Some(device) = devices.get(current.map_or(0, |index| index + 1)) else {
            return;
        };
        device.id.clone()
    } else {
        current
            .and_then(|index| index.checked_sub(1))
            .map_or_else(String::new, |index| devices[index].id.clone())
    };
    drop(state);
    editor.write().selected = next;
}

fn hardware_panel(
    model: &Snapshot,
    hardware: &Hardware,
    editor: Signal<Editor>,
    send: Callback<Message>,
) -> Element {
    let state = editor.read();
    let disabling = state
        .options
        .as_ref()
        .is_some_and(|options| options.draft.disable_hardware);
    let selected = &state.selected;
    let device = hardware.devices.iter().find(|item| item.id == *selected);
    let unavailable = device
        .and_then(|item| item.unavailable.as_deref())
        .filter(|reason| !reason.is_empty());
    let reserve =
        !disabling && hardware.session.is_none() && device.is_some() && unavailable.is_none();
    rsx! {
        div { class: "hardware-heading",
            h3 { "Hardware setup" }
            output { aria_label: "Reservation",
                if hardware.session.is_some() { "Reserved for this schematic" }
                else { "Not reserved" }
            }
        }
        if let Some(active) = hardware.testcard.as_ref().and_then(|card| card.active.as_ref()) {
            output {
                aria_label: "Active testcard",
                class: "active-testcard",
                "Testcard · {active.name}"
            }
        }
        {picker(model, hardware, editor, send)}
        div { id: "{model.id}-device",
            if hardware.devices.is_empty() && hardware.notice.as_deref().is_none_or(str::is_empty) {
                p { "No USB measurement devices found." }
            }
            if !selected.is_empty() { code { "{selected}" } }
            if let Some(reason) = unavailable { p { "{reason}" } }
            if disabling { p { "Saving Disable Hardware will release any reservation." } }
        }
        div { class: "hardware-actions",
            {reserve_button(&model.owner, selected, reserve, send)}
            {session_button(&model.owner, hardware.session.as_ref(), false, send)}
            {session_button(&model.owner, hardware.session.as_ref(), true, send)}
        }
        if let Some(notice) = hardware.notice.as_deref().filter(|text| !text.is_empty()) {
            p {
                role: "status",
                class: "hardware-notice",
                "{notice}"
            }
        }
        p { "Reservations apply in TIARA only. Reserve and Release take effect immediately, even if you cancel. Streaming through vendor drivers is not available yet." }
        {services(model, &hardware.services)}
    }
}

fn picker(
    model: &Snapshot,
    hardware: &Hardware,
    mut editor: Signal<Editor>,
    send: Callback<Message>,
) -> Element {
    let owner = model.owner.clone();
    let disabled = hardware.session.is_some() || hardware.devices.is_empty();
    let busy = model.busy;
    let selected = &editor.read().selected;
    rsx! {
        div { class: "hardware-picker",
            label { r#for: "{model.id}-usb", "USB device" }
            select {
                id: "{model.id}-usb",
                disabled,
                aria_describedby: "{model.id}-device",
                onmounted: move |event| async move {
                    if !busy && !disabled { let _ = event.set_focus(true).await; }
                },
                onkeydown: move |event| choose_device(editor, &event),
                onchange: move |event| editor.write().selected = event.value(),
                option {
                    value: "",
                    selected: selected.is_empty(),
                    "Select a device"
                }
                for item in &hardware.devices {
                    option {
                        key: "{item.id}",
                        value: "{item.id}",
                        selected: item.id == *selected,
                        "{item.name} · {item.id}"
                    }
                }
            }
            button {
                r#type: "button",
                onmounted: move |event| async move {
                    if !busy && disabled { let _ = event.set_focus(true).await; }
                },
                onclick: move |_| send.call(Message::MeasurementQuery(Request::Refresh {owner: owner.clone()})),
                "Refresh"
            }
        }
    }
}

fn reserve_button(owner: &str, selected: &str, reserve: bool, send: Callback<Message>) -> Element {
    let owner = owner.to_owned();
    let id = selected.to_owned();
    rsx! {
        button {
            r#type: "button",
            disabled: !reserve,
            onclick: move |_| send.call(Message::MeasurementQuery(Request::Connect {
                owner: owner.clone(),
                id: id.clone(),
            })),
            "Reserve for this schematic"
        }
    }
}

fn session_button(
    owner: &str,
    session: Option<&Session>,
    information: bool,
    send: Callback<Message>,
) -> Element {
    let owner = owner.to_owned();
    let token = session.map(|value| value.token.clone());
    rsx! {
        button {
            r#type: "button",
            disabled: token.is_none(),
            onclick: move |_| {
                if let Some(token) = token.clone() {
                    let owner = owner.clone();
                    send.call(Message::MeasurementQuery(if information {
                        Request::Information {owner, token}
                    } else {
                        Request::Disconnect {owner, token}
                    }));
                }
            },
            if information { "HW Information" } else { "Release" }
        }
    }
}

fn services(model: &Snapshot, items: &[Service]) -> Element {
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for item in items {
        let reason = item
            .unavailable
            .as_deref()
            .unwrap_or("Provider available. TIARA has no live measurement handler yet.");
        let name = model.services.get(&item.command).unwrap_or(&item.command);
        if let Some((_, names)) = groups.iter_mut().find(|(key, _)| *key == reason) {
            names.push(name);
        } else {
            groups.push((reason, vec![name]));
        }
    }
    rsx! {
        div { class: "measurement-services",
            strong { "Real-time services" }
            if groups.is_empty() {
                p { "No real-time services reported." }
            } else {
                ul { aria_label: "Real-time services",
                    for (reason, names) in groups {
                        li {
                            span { {names.join(", ")} }
                            p { "{reason}" }
                        }
                    }
                }
            }
        }
    }
}
