use super::{Form, focus, form};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(FrequencySpectrumDialog, Snapshot, SpectrumCommand, render);

const WINDOWS: [(&str, &str); 6] = [
    ("uniform", "Uniform"),
    ("hanning", "Hanning"),
    ("flattop", "Flattop"),
    ("blackman", "Blackman"),
    ("hamming", "Hamming"),
    ("bartlet", "Bartlet"),
];
const SCALES: [(&str, &str); 3] = [
    ("linear", "Linear"),
    ("linearDb", "Linear-dB"),
    ("logarithmic", "Logarithmic"),
];
const MODES: [(&str, &str); 2] = [
    ("spectralDensity", "Spectral density"),
    ("spectrum", "Spectrum"),
];
const DIAGRAMS: [(&str, &str); 6] = [
    ("complexAmplitude", "Complex Amplitude"),
    ("phase", "Phase"),
    ("real", "Real part"),
    ("imaginary", "Imaginary part"),
    ("energy", "Energy spectrum"),
    ("amplitude", "Amplitude"),
];
const CONDITIONS: [(&str, &str); 3] = [
    ("calculateOperatingPoint", "Calculate operating point"),
    ("useInitialConditions", "Use initial conditions"),
    ("zeroInitialValues", "Zero initial values"),
];

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    start_time: String,
    end_time: String,
    minimum_frequency: String,
    maximum_frequency: String,
    samples: String,
    window: String,
    mode: String,
    scale: String,
    reference_voltage: String,
    phase_correction: bool,
    diagrams: Vec<String>,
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
struct Failure {
    attempt: u32,
    message: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    info: Option<Info>,
    fixed: bool,
    sample_counts: Vec<String>,
    help_available: bool,
    busy: bool,
    failure: Failure,
}

#[derive(Clone, Serialize)]
enum SpectrumCommand {
    Run(Box<Settings>),
    Help,
    Cancel,
}

#[derive(Clone, Copy)]
struct Draft {
    settings: Signal<Settings>,
    dismissed: Signal<u32>,
    attempt: u32,
}

impl Draft {
    fn change(mut self, edit: impl FnOnce(&mut Settings)) {
        edit(&mut self.settings.write());
        self.dismissed.set(self.attempt);
    }
}

fn text_input(
    draft: Draft,
    label: &str,
    value: &str,
    disabled: bool,
    placeholder: Option<&str>,
    initial: bool,
    update: fn(&mut Settings, String),
) -> Element {
    rsx! {
        label {
            class: "dialog-field",
            "{label}"
            input {
                value: "{value}",
                maxlength: 256,
                placeholder,
                disabled,
                onmounted: move |event| if initial { focus(event); },
                oninput: move |event| draft.change(|s| update(s, event.value())),
            }
        }
    }
}

fn sampling(draft: Draft) -> Element {
    let settings = draft.settings.read();
    rsx! {
        {text_input(
            draft,
            "Sampling start time",
            &settings.start_time,
            false,
            None,
            true,
            |s, text| s.start_time = text,
        )}
        {text_input(
            draft,
            "Sampling end time",
            &settings.end_time,
            false,
            None,
            false,
            |s, text| s.end_time = text,
        )}
        {text_input(
            draft,
            "Minimum frequency",
            &settings.minimum_frequency,
            false,
            None,
            false,
            |s, text| s.minimum_frequency = text,
        )}
        {text_input(
            draft,
            "Maximum frequency",
            &settings.maximum_frequency,
            false,
            Some("Nyquist"),
            false,
            |s, text| s.maximum_frequency = text,
        )}
    }
}

fn select_field<'a>(
    draft: Draft,
    label: &str,
    current: &str,
    choices: impl Iterator<Item = (&'a str, &'a str)>,
    disabled: bool,
    update: fn(&mut Settings, String),
) -> Element {
    rsx! {
        label {
            class: "dialog-field",
            "{label}"
            select {
                "aria-label": "{label}",
                value: "{current}",
                disabled,
                onchange: move |event| draft.change(|s| update(s, event.value())),
                for (value, name) in choices {
                    option {
                        value: "{value}",
                        selected: current == value,
                        "{name}"
                    }
                }
            }
        }
    }
}

fn options(draft: Draft, fixed: bool) -> Element {
    let settings = draft.settings.read();
    rsx! {
        fieldset { class: "dialog-options",
            legend { "Mode" }
            for (value, label) in MODES {
                label {
                    input {
                        r#type: "radio",
                        name: "spectrum-mode",
                        checked: settings.mode == value,
                        onchange: move |_| draft.change(|s| value.clone_into(&mut s.mode)),
                    }
                    "{label}"
                }
            }
        }
        fieldset { class: "dialog-options",
            legend { "Diagrams" }
            for (value, label) in DIAGRAMS {
                label {
                    input {
                        r#type: "checkbox",
                        checked: settings.diagrams.iter().any(|name| name == value),
                        onchange: move |event| draft.change(|s| {
                            if event.checked() {
                                s.diagrams.push(value.to_owned());
                            } else {
                                s.diagrams.retain(|name| name != value);
                            }
                        }),
                    }
                    "{label}"
                }
            }
        }
        fieldset {
            class: "dialog-options",
            disabled: fixed,
            legend { "Transient initial condition" }
            for (value, label) in CONDITIONS {
                label {
                    input {
                        r#type: "radio",
                        name: "spectrum-initial",
                        checked: settings.starting_point == value,
                        onchange: move |_| draft.change(|s| value.clone_into(&mut s.starting_point)),
                    }
                    "{label}"
                }
            }
        }
    }
}

fn fields(state: &Snapshot, info: &Info, draft: Draft) -> Element {
    let settings = draft.settings.read();
    let outputs = (!state.fixed).then_some(("", "All")).into_iter().chain(
        info.outputs
            .iter()
            .map(|name| (name.as_str(), name.as_str())),
    );
    rsx! {
        if let Some(name) = info.source_name.as_deref().filter(|name| !name.is_empty()) {
            p { class: "presentation-hint", "Source: {name}" }
        }
        {sampling(draft)}
        {select_field(
            draft,
            "Number of samples",
            &settings.samples,
            state.sample_counts.iter().map(|count| (count.as_str(), count.as_str())),
            false,
            |s, value| s.samples = value,
        )}
        {select_field(
            draft,
            "Window function",
            &settings.window,
            WINDOWS.into_iter(),
            false,
            |s, value| s.window = value,
        )}
        {select_field(
            draft,
            "Output",
            &settings.output,
            outputs,
            state.fixed,
            |s, value| s.output = value,
        )}
        {select_field(
            draft,
            "Scale",
            &settings.scale,
            SCALES.into_iter(),
            false,
            |s, value| s.scale = value,
        )}
        {text_input(
            draft,
            "Reference voltage",
            &settings.reference_voltage,
            settings.scale != "linearDb",
            None,
            false,
            |s, text| s.reference_voltage = text,
        )}
        label {
            input {
                r#type: "checkbox",
                checked: settings.phase_correction,
                onchange: move |event| draft.change(|s| s.phase_correction = event.checked()),
            }
            "Phase correction"
        }
        {options(draft, state.fixed)}
    }
}

fn render(state: &Snapshot, send: Callback<SpectrumCommand>) -> Element {
    let draft = Draft {
        settings: use_signal(|| {
            state
                .info
                .as_ref()
                .map_or_else(Settings::default, |info| info.settings.clone())
        }),
        dismissed: use_signal(|| 0),
        attempt: state.failure.attempt,
    };
    let error = if state.busy || (draft.dismissed)() == draft.attempt {
        ""
    } else {
        &state.failure.message
    };
    form(
        &Form {
            title: "Frequency Spectrum",
            submit_label: "Run",
            busy: state.busy,
            unavailable: state.info.is_none(),
            error,
            help_available: state.help_available,
        },
        state
            .info
            .as_ref()
            .map_or_else(|| rsx! {}, |info| fields(state, info, draft)),
        rsx! {},
        send,
        || SpectrumCommand::Cancel,
        Some(SpectrumCommand::Help),
        move || SpectrumCommand::Run(Box::new(draft.settings.peek().clone())),
    )
}
