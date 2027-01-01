use super::{
    DialogCommand, Snapshot, Status, check, edit, focus, form, radios, text_field, use_editor,
    use_error,
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(
    AcTransferDialog,
    AcModel,
    DialogCommand<AcSettings>,
    ac_dialog
);
crate::instrument_view!(AcTransferFields, AcControls, AcSettings, ac_controls);
crate::instrument_view!(
    NoiseAnalysisDialog,
    Snapshot<NoiseSettings>,
    DialogCommand<NoiseSettings>,
    noise_dialog
);
crate::instrument_view!(NoiseFields, NoiseSettings, NoiseSettings, noise_fields);
crate::instrument_view!(
    DcTransferDialog,
    DcModel,
    DialogCommand<(DcSettings, usize)>,
    dc_dialog
);
crate::instrument_view!(DcSweepFields, DcControls, SweepSettings, dc_controls);

const SPACING: [(&str, &str); 2] = [("linear", "Linear"), ("logarithmic", "Logarithmic")];
const AC_DIAGRAMS: [(&str, &str); 5] = [
    ("amplitude", "Amplitude"),
    ("phase", "Phase"),
    ("bode", "Ampl & Phase (Bode)"),
    ("nyquist", "Nyquist"),
    ("groupDelay", "Group Delay"),
];
const NOISE_DIAGRAMS: [(&str, &str); 4] = [
    ("output", "Output Noise"),
    ("input", "Input Noise"),
    ("total", "Total Noise"),
    ("signalToNoise", "Signal to Noise"),
];

#[derive(Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcSettings {
    pub start_frequency: String,
    pub end_frequency: String,
    pub points: String,
    pub sweep_type: String,
    pub diagrams: Vec<String>,
    #[serde(default)]
    pub loop_gain_only: bool,
}

#[derive(Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoiseSettings {
    pub start_frequency: String,
    pub end_frequency: String,
    pub points: String,
    pub signal_amplitude: String,
    pub diagrams: Vec<String>,
}

#[derive(Deserialize)]
struct AcModel {
    #[serde(flatten)]
    status: Status,
    #[serde(flatten)]
    controls: AcControls,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AcControls {
    settings: AcSettings,
    loop_gain_available: bool,
    #[serde(default)]
    normalize_points: bool,
}

fn diagrams(
    choices: &'static [(&'static str, &'static str)],
    current: &[String],
    change: impl Fn((&'static str, bool)) + Clone + 'static,
) -> Element {
    rsx! {
        fieldset { class: "dialog-options",
            legend { "Diagram" }
            for &(value, label) in choices {
                label {
                    input {
                        r#type: "checkbox",
                        checked: current.iter().any(|item| item == value),
                        onchange: {
                            let change = change.clone();
                            move |event: FormEvent| change((value, event.checked()))
                        },
                    }
                    "{label}"
                }
            }
        }
    }
}

fn normalize(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.parse::<u32>().is_ok() {
        trimmed.to_owned()
    } else {
        "100".to_owned()
    }
}

fn ac_inputs(
    settings: &AcSettings,
    change: Callback<AcSettings>,
    loop_gain: bool,
    normalize_points: bool,
) -> Element {
    let set_points = edit(settings, change, |s, value| s.points = value);
    let blur = set_points.clone();
    let points = settings.points.clone();
    rsx! {
        {text_field(
            "Start frequency [Hz]",
            &settings.start_frequency,
            normalize_points,
            edit(settings, change, |s, value| s.start_frequency = value),
        )}
        {text_field(
            "End frequency [Hz]",
            &settings.end_frequency,
            false,
            edit(settings, change, |s, value| s.end_frequency = value),
        )}
        label {
            class: "dialog-field",
            "Number of points"
            input {
                title: "Total samples across the sweep. One point samples only the start frequency.",
                value: "{settings.points}",
                maxlength: 256,
                oninput: move |event| set_points(event.value()),
                onblur: move |_| if normalize_points { blur(normalize(&points)); },
            }
        }
        {radios(
            "Sweep type",
            "ac-sweep",
            &SPACING,
            &settings.sweep_type,
            false,
            edit(settings, change, |s, value: &str| value.clone_into(&mut s.sweep_type)),
        )}
        {diagrams(
            &AC_DIAGRAMS,
            &settings.diagrams,
            edit(settings, change, |s, (key, checked)| {
                s.diagrams = AC_DIAGRAMS.iter()
                    .filter(|(value, _)| if *value == key {
                        checked
                    } else {
                        s.diagrams.iter().any(|item| item == value)
                    })
                    .map(|(value, _)| (*value).to_owned())
                    .collect();
            }),
        )}
        if loop_gain {
            {check(
                "Show Loop Gain output only",
                settings.loop_gain_only,
                edit(settings, change, |s, value| s.loop_gain_only = value),
            )}
        }
    }
}

pub fn ac_fields(settings: &AcSettings, change: Callback<AcSettings>) -> Element {
    ac_inputs(settings, change, false, false)
}

fn ac_controls(controls: &AcControls, change: Callback<AcSettings>) -> Element {
    ac_inputs(
        &controls.settings,
        change,
        controls.loop_gain_available,
        controls.normalize_points,
    )
}

fn ac_dialog(model: &AcModel, send: Callback<DialogCommand<AcSettings>>) -> Element {
    let error = use_error(&model.status);
    let (mut draft, change) = use_editor(&model.controls.settings, error);
    let contents = ac_inputs(
        &draft.read(),
        change,
        model.controls.loop_gain_available,
        true,
    );
    form(
        &model.status,
        error,
        contents,
        send,
        move || {
            let mut state = draft.write();
            state.points = normalize(&state.points);
            Ok(state.clone())
        },
        rsx! {},
        Some("OK"),
    )
}

fn noise_inputs(
    settings: &NoiseSettings,
    change: Callback<NoiseSettings>,
    initial: bool,
) -> Element {
    rsx! {
        {text_field(
            "Start frequency [Hz]",
            &settings.start_frequency,
            initial,
            edit(settings, change, |s, value| s.start_frequency = value),
        )}
        {text_field(
            "End frequency [Hz]",
            &settings.end_frequency,
            false,
            edit(settings, change, |s, value| s.end_frequency = value),
        )}
        {text_field(
            "Number of points",
            &settings.points,
            false,
            edit(settings, change, |s, value| s.points = value),
        )}
        {text_field(
            "S/N signal amplitude",
            &settings.signal_amplitude,
            false,
            edit(settings, change, |s, value| s.signal_amplitude = value),
        )}
        {diagrams(
            &NOISE_DIAGRAMS,
            &settings.diagrams,
            edit(settings, change, |s, (value, checked): (&str, bool)| {
                if checked {
                    s.diagrams.push(value.to_owned());
                } else {
                    s.diagrams.retain(|name| name != value);
                }
            }),
        )}
    }
}

pub fn noise_fields(settings: &NoiseSettings, change: Callback<NoiseSettings>) -> Element {
    noise_inputs(settings, change, false)
}

fn noise_dialog(
    model: &Snapshot<NoiseSettings>,
    send: Callback<DialogCommand<NoiseSettings>>,
) -> Element {
    let error = use_error(&model.status);
    let (draft, change) = use_editor(&model.settings, error);
    form(
        &model.status,
        error,
        noise_inputs(&draft.read(), change, true),
        send,
        move || Ok(draft.peek().clone()),
        rsx! {},
        Some("OK"),
    )
}

#[derive(Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SweepSettings {
    pub start: String,
    pub end: String,
    pub points: String,
    pub input: String,
    pub sweep_type: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct DcSettings {
    main: SweepSettings,
    nested: SweepSettings,
    hysteresis: bool,
    fine_dc: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DcModel {
    #[serde(flatten)]
    status: Status,
    settings: DcSettings,
    initial_tab: usize,
    sources: Vec<String>,
}

#[derive(Deserialize)]
struct DcControls {
    sweep: SweepSettings,
    nested: bool,
    sources: Vec<String>,
    batch: bool,
}

fn potentiometer(name: &str) -> bool {
    name.get(..4)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("POT "))
}

fn unit(name: &str) -> &'static str {
    if potentiometer(name) {
        return "%";
    }
    if name == "TEMP" {
        return "°C";
    }
    match name.as_bytes().first().map(u8::to_ascii_uppercase) {
        Some(b'V') => "V",
        Some(b'I') => "A",
        Some(b'R') => "Ω",
        _ => "",
    }
}

fn restore(model: &DcModel) -> DcSettings {
    let mut settings = model.settings.clone();
    for (nested, sweep) in [(false, &mut settings.main), (true, &mut settings.nested)] {
        if nested && sweep.input.is_empty() {
            continue;
        }
        let choices = model
            .sources
            .iter()
            .filter(|name| !nested || !potentiometer(name));
        let saved = sweep.input.to_uppercase();
        sweep.input = choices
            .clone()
            .find(|name| name.to_uppercase() == saved)
            .or_else(|| choices.into_iter().next())
            .cloned()
            .unwrap_or_default();
    }
    settings
}

fn sweep_fields(
    sweep: &SweepSettings,
    nested: bool,
    sources: &[String],
    batch: bool,
    initial: bool,
    change: Callback<SweepSettings>,
) -> Element {
    let unit = unit(&sweep.input);
    let set_input = edit(sweep, change, |s, value| s.input = value);
    let fields = [
        ("Start value", &sweep.start, unit),
        ("End value", &sweep.end, unit),
        ("Number of points", &sweep.points, ""),
    ];
    rsx! {
        section {
            role: "tabpanel",
            "aria-label": if nested { "Nested sweep" } else { "Main sweep" },
            for (index, (label, value, suffix)) in fields.into_iter().enumerate() {
                label {
                    class: "dialog-field",
                    "{label}"
                    input {
                        "aria-label": "{label}",
                        value: "{value}",
                        maxlength: 256,
                        onmounted: move |event| if initial && index == 0 { focus(event); },
                        oninput: {
                            let mut next = sweep.clone();
                            move |event: FormEvent| {
                                let target = match index {
                                    0 => &mut next.start,
                                    1 => &mut next.end,
                                    _ => &mut next.points,
                                };
                                *target = event.value();
                                change.call(next.clone());
                            }
                        },
                    }
                    if !suffix.is_empty() { span { "{suffix}" } }
                }
            }
            {radios(
                "Sweep type",
                "dc-spacing",
                &SPACING,
                &sweep.sweep_type,
                false,
                edit(sweep, change, |s, value: &str| value.clone_into(&mut s.sweep_type)),
            )}
            label { class: "dialog-field",
                "Input"
                select {
                    "aria-label": "Input",
                    value: "{sweep.input}",
                    onchange: move |event| set_input(event.value()),
                    option {
                        value: "",
                        if nested && !batch { "(No nested sweep)" } else { "Select an input" }
                    }
                    if !sweep.input.is_empty() && !sources.contains(&sweep.input) {
                        option { value: "{sweep.input}", selected: true, "{sweep.input} (unavailable)" }
                    }
                    for source in sources.iter().filter(|name| !nested || !potentiometer(name)) {
                        option {
                            value: "{source}",
                            selected: source == &sweep.input,
                            "{source}"
                        }
                    }
                }
            }
        }
    }
}

pub fn dc_fields(
    sweep: &SweepSettings,
    nested: bool,
    sources: &[String],
    change: Callback<SweepSettings>,
) -> Element {
    sweep_fields(sweep, nested, sources, true, false, change)
}

fn dc_controls(model: &DcControls, change: Callback<SweepSettings>) -> Element {
    sweep_fields(
        &model.sweep,
        model.nested,
        &model.sources,
        model.batch,
        false,
        change,
    )
}

fn dc_dialog(model: &DcModel, send: Callback<DialogCommand<(DcSettings, usize)>>) -> Element {
    let mut error = use_error(&model.status);
    let mut draft = use_signal(|| restore(model));
    let mut tab = use_signal(|| model.initial_tab);
    let nested = tab() == 1;
    let change = use_callback(move |sweep| {
        error.write().clear();
        if nested {
            draft.write().nested = sweep;
        } else {
            draft.write().main = sweep;
        }
    });
    let settings = draft.read();
    let contents = rsx! {
        div {
            class: "dialog-tabs",
            role: "tablist",
            "aria-label": "DC sweep settings",
            for (index, caption) in ["Main sweep", "Nested sweep"].into_iter().enumerate() {
                button {
                    r#type: "button",
                    role: "tab",
                    "aria-selected": (tab() == index).to_string(),
                    onclick: move |_| {
                        tab.set(index);
                        error.write().clear();
                    },
                    "{caption}"
                }
            }
        }
        {sweep_fields(
            if nested { &settings.nested } else { &settings.main },
            nested,
            &model.sources,
            false,
            true,
            change,
        )}
        {check(
            "Enable hysteresis run",
            settings.hysteresis,
            move |value| {
                draft.write().hysteresis = value;
                error.write().clear();
            },
        )}
        {check(
            "Enable fine DC",
            settings.fine_dc,
            move |value| {
                draft.write().fine_dc = value;
                error.write().clear();
            },
        )}
    };
    form(
        &model.status,
        error,
        contents,
        send,
        move || Ok((draft.peek().clone(), tab())),
        rsx! {},
        Some("OK"),
    )
}
