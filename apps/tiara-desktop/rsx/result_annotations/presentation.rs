use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

crate::instrument_view!(ResultPresentation, Snapshot, Message, render);
crate::instrument_view!(ResultPenFields, PenModel, PenMessage, standalone);

#[derive(Deserialize)]
struct Snapshot {
    initial: Value,
    theme: String,
    submit: u32,
    options: Options,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Options {
    Drawing,
    Vector {
        index: usize,
        names: Vec<String>,
        group: String,
    },
    Curve {
        imported: bool,
        count: usize,
        analog: bool,
        #[serde(rename = "shiftEnabled")]
        shift_enabled: bool,
        members: Option<Vec<String>>,
    },
    Width,
    VectorStyle,
}

#[derive(Serialize)]
enum Message {
    DirtyEvent,
    SubmitCommand(Value),
    ErrorEvent(&'static str),
}

#[derive(Deserialize)]
struct PenModel {
    pen: Value,
    theme: String,
}

#[derive(Serialize)]
enum PenMessage {
    PenEvent(Value),
}

#[derive(Clone, Copy)]
struct Draft {
    value: Signal<Value>,
    send: Callback<Message>,
}

impl Draft {
    fn edit(mut self, change: impl FnOnce(&mut Value)) {
        change(&mut self.value.write());
        self.send.call(Message::DirtyEvent);
    }

    fn pen(self, theme: &str, focus: bool) -> Element {
        pen_fields(&self.value.read(), theme, focus, move |patch| {
            self.edit(|value| {
                if let (Some(target), Value::Object(fields)) = (value.as_object_mut(), patch) {
                    target.extend(fields);
                }
            });
        })
    }
}

fn standalone(model: &PenModel, send: Callback<PenMessage>) -> Element {
    pen_fields(&model.pen, &model.theme, false, move |change| {
        send.call(PenMessage::PenEvent(change));
    })
}

const STYLES: [(&str, &str); 7] = [
    ("solid", "Solid"),
    ("dash", "Dash"),
    ("dot", "Dot"),
    ("dashDot", "Dash-dot"),
    ("dashDotDot", "Dash-dot-dot"),
    ("clear", "Clear"),
    ("insideFrame", "Inside frame"),
];
const WIDTHS: [&str; 7] = ["Hairline", "1", "2", "3", "4", "5", "6"];

fn pen_fields(
    pen: &Value,
    theme: &str,
    focus: bool,
    change: impl Fn(Value) + Copy + 'static,
) -> Element {
    let custom = pen["color"].as_str();
    let color = custom.unwrap_or(theme);
    let fallback = theme.to_owned();
    rsx! {
        label { class: "dialog-check",
            input {
                r#type: "checkbox",
                checked: custom.is_none(),
                onchange: move |event| change(json!({"color": (!event.checked()).then_some(&fallback)})),
            }
            "Use theme color"
        }
        label { class: "dialog-field", "Color"
            input {
                r#type: "color",
                value: color,
                disabled: custom.is_none(),
                oninput: move |event| change(json!({"color": event.value()})),
            }
        }
        label { class: "dialog-field", "Line style"
            select {
                aria_label: "Line style",
                onmounted: move |event| async move {
                    if focus { let _ = event.set_focus(true).await; }
                },
                onchange: move |event| change(json!({"lineStyle": event.value()})),
                for (id, label) in STYLES {
                    option {
                        value: id,
                        selected: pen["lineStyle"] == id,
                        "{label}"
                    }
                }
            }
        }
        label { class: "dialog-field", "Line width"
            select {
                aria_label: "Line width",
                onchange: move |event| change(json!({"lineWidth": index_of(&event)})),
                for (index, label) in WIDTHS.into_iter().enumerate() {
                    option {
                        value: "{index}",
                        selected: pen["lineWidth"] == index,
                        "{label}"
                    }
                }
            }
        }
    }
}

fn index_of(event: &FormEvent) -> usize {
    event.value().parse().unwrap_or_default()
}

fn render(model: &Snapshot, send: Callback<Message>) -> Element {
    let draft = Draft {
        value: use_signal(|| model.initial.clone()),
        send,
    };
    let radius = use_signal(|| model.initial["arc"]["radius"].to_string());
    let mut handled = use_signal(|| 0);
    let snapshot = use_context::<Signal<Snapshot>>();
    use_effect(move || {
        let view = snapshot.read();
        if view.submit == *handled.peek() {
            return;
        }
        handled.set(view.submit);
        let mut value = draft.value.peek().clone();
        if matches!(view.options, Options::Vector { .. }) {
            let input = radius.peek();
            let text = input.trim();
            let Some(pixels) = text
                .parse::<i32>()
                .ok()
                .filter(|n| *n > 0 && text.bytes().all(|c| c.is_ascii_digit()))
            else {
                send.call(Message::ErrorEvent(
                    "Enter a positive whole number of pixels for the arc radius.",
                ));
                return;
            };
            value["arc"]["radius"] = json!(pixels);
        }
        send.call(Message::SubmitCommand(value));
    });
    match &model.options {
        Options::Drawing => draft.pen(&model.theme, true),
        Options::Vector {
            index,
            names,
            group,
        } => vector(draft, radius, &model.theme, *index, names, group),
        Options::Curve {
            imported,
            count,
            analog,
            shift_enabled,
            members,
        } => curve(
            draft,
            &model.theme,
            *imported,
            *count,
            *analog,
            *shift_enabled,
            members.as_deref(),
        ),
        Options::Width | Options::VectorStyle => {
            defaults(draft, matches!(model.options, Options::Width))
        }
    }
}

fn vector(
    draft: Draft,
    mut radius: Signal<String>,
    theme: &str,
    index: usize,
    names: &[String],
    group: &str,
) -> Element {
    let value = draft.value.read();
    let name = value["name"].as_str().unwrap_or_default();
    let arc = &value["arc"];
    let heads = [
        ("voltage", "Voltage"),
        ("current", "Current"),
        ("impedance", "Impedance"),
        ("power", "Power"),
        ("none", "None"),
    ];
    rsx! {
        label { class: "dialog-field", "Name"
            input {
                maxlength: 1024,
                value: name,
                onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                oninput: move |event| draft.edit(|v| v["name"] = json!(event.value())),
            }
        }
        fieldset { class: "dialog-options", legend { "Pen" }
            {draft.pen(theme, false)}
        }
        fieldset { class: "dialog-options", legend { "Vector head" }
            for (head, label) in heads {
                label {
                    input {
                        r#type: "radio",
                        name: group,
                        checked: value["head"] == head,
                        onchange: move |_| draft.edit(|v| v["head"] = json!(head)),
                    }
                    "{label}"
                }
            }
        }
        fieldset { class: "dialog-options", legend { "Arc" }
            label { class: "dialog-field", "Draw to"
                select {
                    onchange: move |event| draft.edit(|v| v["arc"]["target"] = json!(event.value().parse::<usize>().ok())),
                    option {
                        value: "-1",
                        selected: arc["target"].is_null(),
                        "None"
                    }
                    for (other, title) in names.iter().enumerate().filter(|(other, _)| *other != index) {
                        option {
                            value: "{other}",
                            selected: arc["target"] == other,
                            if title.is_empty() { "Vector {other + 1}" } else { "{title}" }
                        }
                    }
                }
            }
            label { class: "dialog-field", "Which"
                select {
                    onchange: move |event| draft.edit(|v| v["arc"]["sweep"] = json!(event.value())),
                    for (key, label) in [("smaller","Smaller"), ("bigger","Bigger")] {
                        option {
                            value: key,
                            selected: arc["sweep"] == key,
                            "{label}"
                        }
                    }
                }
            }
            label { class: "dialog-field", "Radius [px]"
                input {
                    inputmode: "numeric",
                    value: "{radius}",
                    oninput: move |event| {
                        radius.set(event.value());
                        draft.send.call(Message::DirtyEvent);
                    },
                }
            }
        }
    }
}

fn defaults(draft: Draft, width: bool) -> Element {
    let (title, labels, offset, target): (_, &[&str], usize, _) = if width {
        ("Default curve width", &WIDTHS, 0, "curves")
    } else {
        (
            "Vector label style",
            &["Amplitude", "Real + Imaginary", "Amplitude + Phase"],
            1,
            "vector labels",
        )
    };
    let value = draft.value.read();
    rsx! {
        p { class: "presentation-hint",
            "This default applies to new {target}. Existing results keep their presentation."
        }
        fieldset { class: "dialog-options", legend { "{title}" }
            for (index, label) in labels.iter().enumerate() {
                label {
                    input {
                        r#type: "radio",
                        name: "result-default",
                        checked: *value == index + offset,
                        onmounted: move |event| async move {
                            if *draft.value.peek() == index + offset { let _ = event.set_focus(true).await; }
                        },
                        onchange: move |_| draft.edit(|v| *v = json!(index + offset)),
                    }
                    "{label}"
                }
            }
        }
    }
}

fn curve(
    draft: Draft,
    theme: &str,
    imported: bool,
    count: usize,
    analog: bool,
    shift_enabled: bool,
    members: Option<&[String]>,
) -> Element {
    let value = draft.value.read();
    let title = value["title"].as_str().unwrap_or_default();
    rsx! {
        p { class: "presentation-hint",
            "Apply the staged presentation to {count} selected "
            if count == 1 { "curve." } else { "curves." }
        }
        label { class: "dialog-field", "Title"
            input {
                value: title,
                readonly: imported,
                maxlength: 1024,
                onmounted: move |event| async move {
                    use dioxus_web::WebEventExt;
                    // Dioxus removes empty boolean attributes. Use the native
                    // HTML presence form for titles owned by the archive.
                    if imported {
                        let _ = event.as_web_event().set_attribute("readonly", "");
                    }
                    let _ = event.set_focus(true).await;
                },
                oninput: move |event| draft.edit(|v| v["title"] = json!(event.value())),
            }
        }
        {draft.pen(theme, false)}
        label { class: "dialog-check",
            input {
                r#type: "checkbox",
                checked: value["visible"] == true,
                onchange: move |event| draft.edit(|v| v["visible"] = json!(event.checked())),
            }
            "Visible"
        }
        if analog {
            {markers(draft, shift_enabled)}
        }
        if let Some(labels) = members.filter(|labels| !labels.is_empty()) {
            {bus_fields(draft, labels, count)}
        }
    }
}

fn marker_change(draft: Draft, key: &str, number: usize) {
    draft.edit(|value| {
        if value["markers"].is_null() {
            value["markers"] = json!({"marker":0,"count":7,"size":7});
        }
        value["markers"][key] = json!(number);
    });
}

fn markers(draft: Draft, shift_enabled: bool) -> Element {
    let value = draft.value.read();
    let marker = &value["markers"];
    let shape = marker["marker"].as_u64().unwrap_or_default();
    let mut dimensions =
        use_signal(|| ["count", "size"].map(|key| marker[key].as_u64().unwrap_or(7).to_string()));
    let mut shift = use_signal(|| value["shift"].as_f64().unwrap_or_default().to_string());
    rsx! {
        fieldset { class: "curve-extra", legend { "Markers" }
            label { class: "dialog-field", "Marker type"
                select {
                    onchange: move |event| marker_change(draft, "marker", index_of(&event)),
                    for (index, name) in ["None", "Circle", "Triangle", "Square", "Line", "Cross", "Plus"].into_iter().enumerate() {
                        option {
                            value: "{index}",
                            selected: shape == index as u64,
                            "{name}"
                        }
                    }
                }
            }
            div { class: "marker-dimensions",
                for (index, (key, label)) in [("count","Count"), ("size","Size")].into_iter().enumerate() {
                    label { class: "dialog-field", "{label}"
                        input {
                            r#type: "number",
                            aria_label: "Marker {key}",
                            min: 1,
                            max: i32::MAX,
                            required: true,
                            value: "{dimensions.read()[index]}",
                            oninput: move |event| {
                                dimensions.write()[index] = event.value();
                                marker_change(draft, key, index_of(&event));
                            },
                        }
                    }
                }
            }
            label { class: "dialog-field", "Shift"
                input {
                    r#type: "number",
                    step: "any",
                    disabled: !shift_enabled,
                    required: true,
                    value: "{shift}",
                    oninput: move |event| {
                        shift.set(event.value());
                        draft.edit(|v| v["shift"] = json!(event.value().parse::<f64>().ok()));
                    },
                }
            }
            p { class: "presentation-hint",
                if shift_enabled { "Shift moves the curve along X for this session. Saved samples keep their original coordinates." }
                else { "This signal does not support horizontal shift." }
            }
        }
    }
}

fn bus_fields(draft: Draft, members: &[String], count: usize) -> Element {
    let bus = &draft.value.read()["bus"];
    if bus.is_null() {
        return rsx! {
            p { class: "presentation-hint",
                "This archive uses an unsupported bus selector. Its original settings will be preserved."
            }
        };
    }
    rsx! {
        fieldset { class: "curve-extra", legend { "Bus members" }
            label { class: "dialog-field", "Numbers"
                select {
                    onchange: move |event| draft.edit(|v| v["bus"]["numbers"] = json!(index_of(&event))),
                    for (index, label) in ["Binary", "Octal", "Decimal", "Hexadecimal"].into_iter().enumerate() {
                        option {
                            value: "{index}",
                            selected: bus["numbers"] == index,
                            "{label}"
                        }
                    }
                }
            }
            if bus["numbers"] == 2 {
                p { class: "presentation-hint", "Decimal shows 0 through 2,147,483,647. A question mark indicates an unknown or out-of-range value." }
            }
            div { class: "bus-members",
                for (index, name) in members.iter().enumerate().rev() {
                    label { class: "dialog-check",
                        input {
                            r#type: "checkbox",
                            checked: bus["checked"][index] == true,
                            onchange: move |event| draft.edit(|v| {
                                if let Some(check) = v["bus"]["checked"].get_mut(index) {
                                    *check = json!(event.checked());
                                }
                            }),
                        }
                        "{name}"
                    }
                }
            }
            p { class: "presentation-hint",
                if count > 1 { "Bus settings apply to the first selected lane. " }
                "Clear every check to display all members."
            }
        }
    }
}
