use super::{DialogCommand, STARTUP, Status, edit, form, radios, text_field, use_error};
use dioxus::prelude::*;
use js_sys::Number;
use serde::{Deserialize, Serialize};

crate::instrument_view!(FourierSeriesDialog, Model, DialogCommand<Settings>, render);

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    start_time: String,
    base_frequency: String,
    samples: String,
    harmonics: String,
    format: String,
    output: String,
    starting_point: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    settings: Settings,
    outputs: Vec<String>,
    source_name: Option<String>,
}

#[derive(Deserialize)]
struct Row {
    harmonic: usize,
    frequency: f64,
    values: [Option<f64>; 2],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Calculation {
    id: String,
    columns: [String; 2],
    rows: Vec<Row>,
    thd_percent: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Model {
    #[serde(flatten)]
    status: Status,
    info: Option<Info>,
    calculation: Option<Calculation>,
    opening_error: String,
    sample_counts: Vec<String>,
    formats: Vec<(String, String)>,
}

fn select_field<'a>(
    label: &str,
    value: &str,
    choices: impl Iterator<Item = (&'a str, &'a str)>,
    disabled: bool,
    change: impl Fn(String) + 'static,
) -> Element {
    rsx! {
        label { class: "dialog-field",
            "{label}"
            select {
                "aria-label": "{label}",
                value: "{value}",
                disabled,
                onchange: move |event| change(event.value()),
                for (key, caption) in choices {
                    option {
                        value: "{key}",
                        selected: value == key,
                        "{caption}"
                    }
                }
            }
        }
    }
}

fn fields(model: &Model, info: &Info, draft: &Settings, change: Callback<Settings>) -> Element {
    let source = info.source_name.as_deref().filter(|name| !name.is_empty());
    let harmonics = edit(draft, change, |s, value| s.harmonics = value);
    rsx! {
        if let Some(name) = source {
            p { class: "presentation-hint", "Source: {name}" }
        }
        {text_field(
            "Sampling start time",
            &draft.start_time,
            true,
            edit(draft, change, |s, value| s.start_time = value),
        )}
        {text_field(
            "Base frequency",
            &draft.base_frequency,
            false,
            edit(draft, change, |s, value| s.base_frequency = value),
        )}
        {select_field(
            "Number of samples",
            &draft.samples,
            model.sample_counts.iter().map(|name| (name.as_str(), name.as_str())),
            false,
            edit(draft, change, |s, value| s.samples = value),
        )}
        label {
            class: "dialog-field",
            "Number of harmonics"
            input {
                value: "{draft.harmonics}",
                maxlength: 16,
                oninput: move |event| harmonics(event.value()),
            }
        }
        {select_field(
            "Format",
            &draft.format,
            model.formats.iter().map(|(value, label)| (value.as_str(), label.as_str())),
            false,
            edit(draft, change, |s, value| s.format = value),
        )}
        {select_field(
            "Output",
            &draft.output,
            info.outputs.iter().map(|name| (name.as_str(), name.as_str())),
            source.is_some(),
            edit(draft, change, |s, value| s.output = value),
        )}
        if info.outputs.is_empty() {
            p { "No transient outputs are available." }
        }
        {radios(
            "Transient initial condition",
            "fourier-initial",
            &STARTUP,
            &draft.starting_point,
            source.is_some(),
            edit(draft, change, |s, value: &str| value.clone_into(&mut s.starting_point)),
        )}
    }
}

fn precision(value: f64, digits: u8) -> String {
    Number::from(value)
        .to_precision(digits)
        .map_or_else(|_| value.to_string(), String::from)
}

fn coefficients(result: &Calculation, mut page: Signal<usize>) -> Element {
    const PAGE: usize = 100;
    let count = result.rows.len();
    let start = (page() * PAGE).min(count);
    let end = (start + PAGE).min(count);
    rsx! {
        section {
            class: "fourier-coefficients",
            "aria-label": "Fourier coefficients",
            h3 { "Fourier coefficients" }
            table {
                thead {
                    tr {
                        th { "Harmonic" }
                        for heading in &result.columns {
                            th { "{heading}" }
                        }
                    }
                }
                tbody {
                    for row in &result.rows[start..end] {
                        tr { key: "{row.harmonic}",
                            th {
                                title: "Frequency: {row.frequency} Hz",
                                "{row.harmonic}"
                            }
                            for value in row.values {
                                if let Some(value) = value {
                                    td { title: "{value}", {precision(value, 7)} }
                                } else {
                                    td { title: "Undefined", "—" }
                                }
                            }
                        }
                    }
                }
            }
            if count > PAGE {
                div { class: "table-pages",
                    button {
                        r#type: "button",
                        disabled: start == 0,
                        onclick: move |_| page -= 1,
                        "Previous coefficients"
                    }
                    span { "{start + 1}–{end} of {count}" }
                    button {
                        r#type: "button",
                        disabled: end >= count,
                        onclick: move |_| page += 1,
                        "Next coefficients"
                    }
                }
            }
            p {
                "Harmonic distortion : "
                output {
                    if let Some(value) = result.thd_percent {
                        "{precision(value, 5)}%"
                    } else {
                        "—"
                    }
                }
            }
        }
    }
}

fn render(model: &Model, send: Callback<DialogCommand<Settings>>) -> Element {
    let mut error = use_error(&model.status);
    let mut draft = use_signal(|| {
        model
            .info
            .as_ref()
            .map_or_else(Settings::default, |info| info.settings.clone())
    });
    let mut page = use_signal(|| 0_usize);
    // Keep an old response hidden after any input changes. The next
    // calculation becomes eligible to draw only on an explicit Calculate.
    let mut current = use_signal(|| false);
    let change = use_callback(move |settings| {
        draft.set(settings);
        current.set(false);
        page.set(0);
        error.write().clear();
    });
    let result = model.calculation.as_ref().filter(|_| current());
    let contents = rsx! {
        if let Some(info) = &model.info {
            {fields(model, info, &draft.read(), change)}
        }
        if let Some(result) = result {
            {coefficients(result, page)}
        }
        if !model.opening_error.is_empty() && error.read().is_empty() {
            p { class: "dialog-error", role: "alert", "{model.opening_error}" }
        }
    };
    let id = result.map(|result| result.id.clone());
    let actions = rsx! {
        button {
            r#type: "button",
            disabled: model.status.busy || id.is_none(),
            onclick: move |_| {
                if let Some(id) = &id {
                    error.write().clear();
                    send.call(DialogCommand::Draw(id.clone()));
                }
            },
            "Draw"
        }
    };
    form(
        &model.status,
        error,
        contents,
        send,
        move || {
            current.set(true);
            page.set(0);
            Ok(draft.peek().clone())
        },
        actions,
        model
            .info
            .as_ref()
            .filter(|info| !info.outputs.is_empty())
            .map(|_| "Calculate"),
    )
}
