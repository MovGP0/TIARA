use super::{InputPoint, Item, Tool, Unit, complete, coordinates, factor, mm, show, suffix};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Snapshot {
    unit: Unit,
    origin: InputPoint,
    item: Option<Item>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum Message {
    OriginEvent { point: InputPoint },
    UpdateEvent { item: Item },
    CopyCommand,
    RemoveCommand,
}

crate::instrument_view!(ManualProperties, Snapshot, Message, render);

#[derive(Clone, Copy)]
struct Editor {
    state: Signal<Snapshot>,
    send: Callback<Message>,
    unit: Unit,
}

impl Editor {
    fn update(self, apply: impl FnOnce(&mut Item)) {
        if let Some(mut item) = self.state.peek().item.clone() {
            apply(&mut item);
            self.send.call(Message::UpdateEvent { item });
        }
    }

    fn set(self, field: &str, value: Value) {
        self.update(|item| item.fields[field] = value);
    }

    fn number(
        self,
        label: &str,
        value: Option<f64>,
        set: impl Fn(Option<f64>) + 'static,
    ) -> Element {
        let unit = self.unit;
        rsx! {
            label {
                "{label}"
                input {
                    r#type: "number",
                    step: "any",
                    value: show(value, unit),
                    oninput: move |event| {
                        let input = event.value().parse::<f64>().ok();
                        set(input.map(|n| mm(n * factor(unit))));
                    },
                }
            }
        }
    }

    fn scalar(self, item: &Item, field: &'static str, label: &str) -> Element {
        let unit = if field == "rotation" {
            Unit::Mm
        } else {
            self.unit
        };
        Self { unit, ..self }.number(label, item.fields[field].as_f64(), move |value| {
            self.set(field, json!(value));
        })
    }

    fn pair(self, field: &'static str, label: &str, point: InputPoint, axes: [&str; 2]) -> Element {
        rsx! {
            for (i, axis) in axes.into_iter().enumerate() {
                {self.number(&format!("{label} {axis}"), point[i], move |value| {
                    let mut next = point;
                    next[i] = value;
                    if field == "origin" {
                        self.send.call(Message::OriginEvent { point: next });
                    } else {
                        self.set(field, json!(next));
                    }
                })}
            }
        }
    }

    fn position(self, item: &Item, field: &'static str, label: &str) -> Element {
        self.pair(field, label, coordinates(&item.fields[field]), ["X", "Y"])
    }

    fn dimensions(self, item: &Item, field: &'static str, label: &str) -> Element {
        let point = coordinates(&item.fields[field]);
        if field != "drill" && item.fields["shape"] == "circle" {
            self.number(&format!("{label} diameter"), point[0], move |value| {
                self.set(field, json!([value, value]));
            })
        } else {
            self.pair(field, label, point, ["width", "height"])
        }
    }

    fn mount(self, mount: String) {
        self.update(|item| {
            let fields = &mut item.fields;
            if mount == "throughHole" {
                let drill = complete(coordinates(&fields["size"])).map(|[x, y]| mm(x.min(y) / 2.0));
                fields.insert("drill".into(), json!([drill, drill]));
                fields["paste"] = Value::Bool(false);
            } else {
                if fields.remove("drill").is_some() {
                    fields["paste"] = Value::Bool(true);
                }
                fields.remove("innerSize");
            }
            fields["mount"] = Value::String(mount);
        });
    }

    fn shape(self, shape: String) {
        self.update(|item| {
            if shape == "circle" {
                for key in ["size", "innerSize"] {
                    if let Some(size) = item.fields.get_mut(key) {
                        size[1] = size[0].clone();
                    }
                }
            }
            item.fields["shape"] = Value::String(shape);
        });
    }
}

fn render(snapshot: &Snapshot, send: Callback<Message>) -> Element {
    let editor = Editor {
        state: use_context::<Signal<Snapshot>>(),
        send,
        unit: snapshot.unit,
    };
    let title = snapshot
        .item
        .as_ref()
        .map_or("Origin", |item| item.kind.label());
    rsx! {
        section {
            class: "mf-properties",
            aria_label: "Item properties",
            h3 { "{title} · {suffix(snapshot.unit)}" }
            div {
                class: "mf-fields",
                if let Some(item) = &snapshot.item {
                    if item.kind == Tool::Pad {
                        {pad_fields(item, editor)}
                    } else {
                        {artwork_fields(item, editor)}
                    }
                } else {
                    {editor.pair("origin", "Origin", snapshot.origin, ["X", "Y"])}
                    button {
                        r#type: "button",
                        class: "mf-wide",
                        onclick: move |_| send.call(Message::OriginEvent { point: [Some(0.0); 2] }),
                        "Reset origin"
                    }
                    p { "Place the crosshair at the intended mounting point. Saving subtracts this origin from each position." }
                }
            }
            if snapshot.item.is_some() {
                div {
                    class: "mf-actions",
                    button {
                        r#type: "button",
                        onclick: move |_| send.call(Message::CopyCommand),
                        "Duplicate"
                    }
                    button {
                        r#type: "button",
                        onclick: move |_| send.call(Message::RemoveCommand),
                        "Remove"
                    }
                }
            }
        }
    }
}

fn pad_fields(item: &Item, editor: Editor) -> Element {
    let fields = &item.fields;
    let through = fields.contains_key("drill");
    let inner = fields.contains_key("innerSize");
    let mount = fields["mount"].as_str().unwrap_or_default();
    let shape = fields["shape"].as_str().unwrap_or_default();
    let copper = if through { "both sides" } else { mount };
    rsx! {
        label {
            "Pad number"
            input {
                maxlength: "64",
                value: fields["number"].as_str().unwrap_or_default(),
                oninput: move |event| editor.set("number", Value::String(event.value())),
            }
        }
        label {
            "Mount"
            select {
                aria_label: "Mount",
                value: "{mount}",
                onchange: move |event| editor.mount(event.value()),
                for (value, label) in [("throughHole", "Through-hole"), ("front", "Front SMD"), ("back", "Back SMD")] {
                    option {
                        value: "{value}",
                        selected: mount == value,
                        "{label}"
                    }
                }
            }
        }
        label {
            "Pad shape"
            select {
                aria_label: "Pad shape",
                value: "{shape}",
                onchange: move |event| editor.shape(event.value()),
                for (value, label) in [("circle", "Circle"), ("rect", "Rectangle"), ("roundrect", "Round rectangle"), ("oval", "Oval")] {
                    option {
                        value: "{value}",
                        selected: shape == value,
                        "{label}"
                    }
                }
            }
        }
        {editor.scalar(item, "rotation", "Rotation (°)")}
        {editor.position(item, "at", "Position")}
        h4 { "Copper · {copper}" }
        if through {
            label {
                class: "mf-check mf-wide",
                input {
                    r#type: "checkbox",
                    checked: inner,
                    onchange: move |event| editor.update(|pad| {
                        if event.checked() {
                            pad.fields.insert("innerSize".into(), pad.fields["size"].clone());
                        } else {
                            pad.fields.remove("innerSize");
                        }
                    }),
                }
                "Different inner copper"
            }
        }
        {editor.dimensions(item, "size", "Pad")}
        if through {
            if inner {
                {editor.dimensions(item, "innerSize", "Inner")}
            }
            h4 { "Drill" }
            {editor.dimensions(item, "drill", "Drill")}
            p { "Use equal dimensions for a round hole or different dimensions for a slot." }
        }
        for (field, label) in [("mask", "Solder mask"), ("paste", "Solder paste")] {
            if field == "mask" || !through {
                label {
                    class: "mf-check",
                    input {
                        r#type: "checkbox",
                        checked: fields[field] == true,
                        onchange: move |event| editor.set(field, Value::Bool(event.checked())),
                    }
                    "{label}"
                }
            }
        }
    }
}

fn artwork_fields(item: &Item, editor: Editor) -> Element {
    let layers = item.fields["layers"].as_array();
    rsx! {
        if item.kind == Tool::Text {
            label {
                class: "mf-wide",
                "Text content"
                input {
                    maxlength: "256",
                    value: item.fields["text"].as_str().unwrap_or_default(),
                    oninput: move |event| editor.set("text", Value::String(event.value())),
                }
            }
            {editor.position(item, "at", "Position")}
            {editor.scalar(item, "size", "Text size")}
            {editor.scalar(item, "rotation", "Rotation (°)")}
        } else {
            if item.kind == Tool::Circle {
                {editor.position(item, "center", "Center")}
            } else {
                {editor.position(item, "start", "Start")}
            }
            if item.kind == Tool::Arc {
                {editor.position(item, "mid", "Mid")}
            }
            {editor.position(item, "end", "End")}
        }
        {editor.scalar(item, "width", "Stroke width")}
        h4 { "Layers" }
        for layer in ["F.SilkS", "B.SilkS", "F.Fab", "B.Fab", "F.CrtYd", "B.CrtYd"] {
            label {
                class: "mf-check",
                input {
                    r#type: "checkbox",
                    checked: layers.is_some_and(|list| list.iter().any(|name| name == layer)),
                    onchange: move |event| editor.update(|draft| {
                        if let Some(list) = draft.fields["layers"].as_array_mut() {
                            if event.checked() {
                                list.push(Value::String(layer.into()));
                            } else {
                                list.retain(|name| name != layer);
                            }
                        }
                    }),
                }
                "{layer}"
            }
        }
    }
}
