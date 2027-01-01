use super::{Form, focus, form};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(AnalysisModeDialog, Snapshot, ModeCommand, render);
crate::instrument_view!(TemperatureList, ListSnapshot, ModeCommand, list);

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Single,
    TemperatureStepping,
    ParameterStepping,
    WorstCase,
    MonteCarlo,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The native draft stores independent display options for all four sweep modes"
)]
struct Settings {
    mode: Mode,
    temperature_start: String,
    temperature_end: String,
    temperature_cases: String,
    temperature_separate_views: bool,
    sweep_type: String,
    stepping: String,
    parameter_separate_views: bool,
    worst_case_cases: String,
    worst_case_draw_nominal: bool,
    worst_case_method: String,
    monte_carlo_population: String,
    monte_carlo_cases: String,
    monte_carlo_draw_nominal: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    settings: Settings,
    list: Option<Vec<String>>,
    help_available: bool,
    runtime_notice: String,
}

#[derive(Deserialize)]
struct Snapshot {
    info: Info,
    accepted: Option<u64>,
    busy: bool,
    error: String,
}

#[derive(Deserialize)]
struct ListSnapshot {
    rows: Vec<String>,
    revision: u64,
    busy: bool,
    error: String,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum ListCommand {
    Add,
    Remove,
    Clear,
    Accept,
    Cancel,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ModeCommand {
    Accept {
        settings: Settings,
    },
    ListOpen {
        settings: Settings,
    },
    Cancel,
    Help,
    List {
        command: ListCommand,
        edits: Vec<String>,
    },
}

fn field(
    mut draft: Signal<Settings>,
    label: &str,
    disabled: bool,
    read: fn(&Settings) -> &str,
    set: fn(&mut Settings, String),
) -> Element {
    rsx! {
        label {
            "{label}"
            input {
                value: read(&draft.read()).to_owned(),
                disabled,
                oninput: move |event| set(&mut draft.write(), event.value()),
            }
        }
    }
}

fn check(
    mut draft: Signal<Settings>,
    label: &str,
    checked: bool,
    set: fn(&mut Settings, bool),
) -> Element {
    rsx! {
        label {
            class: "mode-check",
            input {
                r#type: "checkbox",
                checked,
                onchange: move |event| set(&mut draft.write(), event.checked()),
            }
            "{label}"
        }
    }
}

fn radios(
    mut draft: Signal<Settings>,
    name: &'static str,
    choices: &'static [(&'static str, &'static str)],
    current: &str,
    set: fn(&mut Settings, String),
) -> Element {
    rsx! {
        for &(value, label) in choices {
            label { class: "mode-check",
                input {
                    r#type: "radio",
                    name,
                    checked: current == value,
                    onchange: move |_| set(&mut draft.write(), value.to_owned()),
                }
                "{label}"
            }
        }
    }
}

fn temperature(draft: Signal<Settings>, send: Callback<ModeCommand>) -> Element {
    let settings = draft.read();
    rsx! {
        fieldset {
            legend { "Temperature stepping" }
            {field(
                draft,
                "Start temperature",
                false,
                |s| &s.temperature_start,
                |s, text| s.temperature_start = text,
            )}
            {field(
                draft,
                "End temperature",
                false,
                |s| &s.temperature_end,
                |s, text| s.temperature_end = text,
            )}
            {field(
                draft,
                "Number of cases",
                false,
                |s| &s.temperature_cases,
                |s, text| s.temperature_cases = text,
            )}
            {check(
                draft,
                "Separate cases in diagram",
                settings.temperature_separate_views,
                |s, value| s.temperature_separate_views = value,
            )}
            fieldset {
                legend { "Sweep type" }
                {radios(
                    draft,
                    "temperature-sweep",
                    &[("linear", "Linear"), ("logarithmic", "Logarithmic"), ("list", "List")],
                    &settings.sweep_type,
                    |s, value| s.sweep_type = value,
                )}
                button {
                    r#type: "button",
                    disabled: settings.sweep_type != "list",
                    onclick: move |_| send.call(ModeCommand::ListOpen { settings: draft.peek().clone() }),
                    "Set List…"
                }
            }
        }
    }
}

fn mode_fields(draft: Signal<Settings>, send: Callback<ModeCommand>) -> Element {
    let settings = draft.read();
    match settings.mode {
        Mode::Single => rsx! {},
        Mode::TemperatureStepping => temperature(draft, send),
        Mode::ParameterStepping => rsx! {
            fieldset {
                legend { "Parameter stepping" }
                {radios(
                    draft,
                    "parameter-stepping",
                    &[("combinational", "Combinational stepping"), ("parallel", "Parallel stepping")],
                    &settings.stepping,
                    |s, value| s.stepping = value,
                )}
                {check(
                    draft,
                    "Separate cases in diagram",
                    settings.parameter_separate_views,
                    |s, value| s.parameter_separate_views = value,
                )}
            }
        },
        Mode::WorstCase => rsx! {
            fieldset {
                legend { "Worst Case" }
                {field(
                    draft,
                    "Number of cases",
                    settings.worst_case_method != "stochastic",
                    |s| &s.worst_case_cases,
                    |s, text| s.worst_case_cases = text,
                )}
                {check(
                    draft,
                    "Draw nominal value",
                    settings.worst_case_draw_nominal,
                    |s, value| s.worst_case_draw_nominal = value,
                )}
                fieldset {
                    legend { "Method" }
                    {radios(
                        draft,
                        "worst-case-method",
                        &[("stochastic", "Stochastic"), ("analytic", "Analytic")],
                        &settings.worst_case_method,
                        |s, value| s.worst_case_method = value,
                    )}
                }
            }
        },
        Mode::MonteCarlo => rsx! {
            fieldset {
                legend { "Monte Carlo" }
                {field(
                    draft,
                    "Percent of population",
                    false,
                    |s| &s.monte_carlo_population,
                    |s, text| s.monte_carlo_population = text,
                )}
                {field(
                    draft,
                    "Number of cases",
                    false,
                    |s| &s.monte_carlo_cases,
                    |s, text| s.monte_carlo_cases = text,
                )}
                {check(
                    draft,
                    "Draw nominal values",
                    settings.monte_carlo_draw_nominal,
                    |s, value| s.monte_carlo_draw_nominal = value,
                )}
            }
        },
    }
}

fn render(state: &Snapshot, send: Callback<ModeCommand>) -> Element {
    const MODES: [(Mode, &str); 5] = [
        (Mode::Single, "Single"),
        (Mode::TemperatureStepping, "Temperature stepping"),
        (Mode::ParameterStepping, "Parameter stepping"),
        (Mode::WorstCase, "Worst Case"),
        (Mode::MonteCarlo, "Monte Carlo"),
    ];
    let mut draft = use_signal(|| state.info.settings.clone());
    let source = use_context::<Signal<Snapshot>>();
    // List acknowledgements update only the case count. All other fields
    // belong to the parent draft until OK or Cancel.
    use_effect(use_reactive((&state.accepted,), move |(accepted,)| {
        if accepted.is_some() {
            draft
                .write()
                .temperature_cases
                .clone_from(&source.peek().info.settings.temperature_cases);
        }
    }));
    let selected = draft.read().mode;
    let contents = rsx! {
        fieldset {
            legend { "Current Mode" }
            div { class: "mode-choices",
                for (mode, label) in MODES {
                    label {
                        input {
                            r#type: "radio",
                            name: "analysis-current-mode",
                            checked: selected == mode,
                            onmounted: move |event| if selected == mode { focus(event); },
                            onchange: move |_| draft.write().mode = mode,
                        }
                        "{label}"
                    }
                }
            }
        }
        {mode_fields(draft, send)}
        p { class: "dialog-hint", "{state.info.runtime_notice}" }
    };
    let nested = state.info.list.is_some();
    form(
        &Form {
            title: "Analysis Mode Selection",
            submit_label: "OK",
            busy: state.busy || nested,
            unavailable: false,
            error: if nested { "" } else { &state.error },
            help_available: state.info.help_available,
        },
        contents,
        rsx! {},
        send,
        || ModeCommand::Cancel,
        Some(ModeCommand::Help),
        move || ModeCommand::Accept {
            settings: draft.peek().clone(),
        },
    )
}

fn list(state: &ListSnapshot, send: Callback<ModeCommand>) -> Element {
    let source = use_context::<Signal<ListSnapshot>>();
    let mut edits = use_signal(|| state.rows.clone());
    use_effect(use_reactive((&state.revision,), move |_| {
        edits.write().clone_from(&source.peek().rows);
    }));
    let count = edits.read().len();
    let command = move |command| ModeCommand::List {
        command,
        edits: edits.peek().clone(),
    };
    let contents = rsx! {
        div { class: "temperature-list-rows",
            for (index, value) in edits.read().iter().enumerate() {
                label {
                    key: "{index}",
                    "Temperature #{index + 1}"
                    input {
                        value: "{value}",
                        onmounted: move |event| if index == 0 { focus(event); },
                        oninput: move |event| edits.write()[index] = event.value(),
                    }
                }
            }
        }
        if count < 2 {
            p { class: "dialog-hint", "Add at least two rows before closing this list." }
        }
    };
    let actions = rsx! {
        button {
            r#type: "button",
            disabled: state.busy || count >= 1000,
            onclick: move |_| send.call(command(ListCommand::Add)),
            "Add New"
        }
        button {
            r#type: "button",
            disabled: state.busy || count <= 2,
            onclick: move |_| send.call(command(ListCommand::Remove)),
            "Remove Last"
        }
        button {
            r#type: "button",
            disabled: state.busy,
            onclick: move |_| send.call(command(ListCommand::Clear)),
            "Clear"
        }
    };
    form(
        &Form {
            title: "Temperature step list",
            submit_label: "OK",
            busy: state.busy,
            unavailable: false,
            error: &state.error,
            help_available: false,
        },
        contents,
        actions,
        send,
        move || command(ListCommand::Cancel),
        None,
        move || command(ListCommand::Accept),
    )
}
