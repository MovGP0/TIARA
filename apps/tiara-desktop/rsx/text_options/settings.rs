use super::Properties;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(EquationSettings, Snapshot, Message, render);

const LABELS: [&str; 6] = [
    "Exponent relative size",
    "Exponent base overlap",
    "Index relative size",
    "Index label overlap",
    "Numerator/denominator distance",
    "Special overlap",
];

#[derive(Deserialize)]
struct Snapshot {
    initial: Properties,
    saved: Autoformat,
    request: Option<Request>,
}

#[derive(Deserialize)]
struct Request {
    sequence: u32,
    action: Action,
}

#[derive(Deserialize)]
enum Action {
    FontResponse(Properties),
    SubmitCommand,
}

#[derive(Clone, Deserialize, Serialize)]
struct Autoformat {
    enabled: bool,
    rules: Vec<Rule>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct Rule {
    source: String,
    target: String,
}

#[derive(Serialize)]
enum Message {
    PreviewEvent(Option<Properties>),
    FontQuery(Properties),
    SaveCommand {
        properties: Properties,
        autoformat: Autoformat,
    },
}

struct Draft {
    properties: Properties,
    ratios: [String; 6],
    autoformat: Autoformat,
}

const fn minimum(index: usize) -> u16 {
    if matches!(index, 0 | 2) { 1 } else { 0 }
}

impl Draft {
    fn new(model: &Snapshot) -> Self {
        let mut autoformat = model.saved.clone();
        let count = (autoformat.rules.len() + 1).max(6);
        autoformat.rules.resize_with(count, Rule::default);
        Self {
            properties: model.initial.clone(),
            ratios: model.initial.ratios.map(|value| value.to_string()),
            autoformat,
        }
    }

    fn validated(&self) -> Option<Properties> {
        let mut properties = self.properties.clone();
        for (index, input) in self.ratios.iter().enumerate() {
            let ratio = input.parse::<u16>().ok()?;
            if !(minimum(index)..=500).contains(&ratio) {
                return None;
            }
            properties.ratios[index] = ratio;
        }
        Some(properties)
    }
}

fn render(model: &Snapshot, send: Callback<Message>) -> Element {
    let mut draft = use_signal(|| Draft::new(model));
    let mut handled = use_signal(|| 0);
    let snapshot = use_context::<Signal<Snapshot>>();
    use_effect(move || {
        if let Some(request) = &snapshot.read().request
            && request.sequence != *handled.peek()
        {
            handled.set(request.sequence);
            match &request.action {
                Action::FontResponse(font) => draft.write().properties.clone_from(font),
                Action::SubmitCommand => {
                    let state = draft.peek();
                    if let Some(properties) = state.validated() {
                        send.call(Message::SaveCommand {
                            properties,
                            autoformat: state.autoformat.clone(),
                        });
                    }
                }
            }
        }
    });
    let state = draft.read();
    let properties = &state.properties;
    rsx! {
        div { class: "equation-settings-grid",
            section {
                div { class: "equation-font-summary",
                    strong { "Font" }
                    span { "{properties.font_family} · {properties.font_size} pt" }
                    button {
                        r#type: "button",
                        disabled: state.validated().is_none(),
                        onclick: move |_| {
                            if let Some(value) = draft.peek().validated() {
                                send.call(Message::FontQuery(value));
                            }
                        },
                        "Set…"
                    }
                }
                div { class: "equation-sample",
                    div { "data-rsx-slot": "sample" }
                }
                for (index, label) in LABELS.into_iter().enumerate() {
                    label { class: "equation-ratio",
                        "{label}"
                        input {
                            r#type: "number",
                            min: "{minimum(index)}",
                            max: 500,
                            required: true,
                            value: "{state.ratios[index]}",
                            onmounted: move |event| async move {
                                if index == 0 { let _ = event.set_focus(true).await; }
                            },
                            oninput: move |event| {
                                draft.write().ratios[index] = event.value();
                                send.call(Message::PreviewEvent(draft.peek().validated()));
                            },
                        }
                        span { aria_hidden: "true", "%" }
                    }
                }
            }
            {replacements(draft)}
        }
    }
}

fn replacements(mut draft: Signal<Draft>) -> Element {
    let settings = &draft.read().autoformat;
    rsx! {
        section {
            label { class: "equation-autoformat",
                input {
                    r#type: "checkbox",
                    checked: settings.enabled,
                    onchange: move |event| draft.write().autoformat.enabled = event.checked(),
                }
                "Autoformat Expression"
            }
            div { class: "equation-replacements",
                table {
                    thead { tr { th { "Replace" } th { "With" } } }
                    tbody {
                        for (index, rule) in settings.rules.iter().enumerate() {
                            tr {
                                td {
                                    input {
                                        aria_label: "Replace {index + 1}",
                                        value: "{rule.source}",
                                        oninput: move |event| {
                                            let rows = &mut draft.write().autoformat.rules;
                                            rows[index].source = event.value();
                                            if index + 1 == rows.len() && !rows[index].source.is_empty() {
                                                rows.push(Rule::default());
                                            }
                                        },
                                    }
                                }
                                td {
                                    input {
                                        aria_label: "With {index + 1}",
                                        value: "{rule.target}",
                                        oninput: move |event| draft.write().autoformat.rules[index].target = event.value(),
                                    }
                                }
                            }
                        }
                    }
                }
            }
            p { class: "dialog-hint",
                "OK saves shared rules for new symbolic results. Font and spacing apply to this text."
            }
        }
    }
}
