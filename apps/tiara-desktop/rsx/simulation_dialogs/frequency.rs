use super::{AcSettings, DialogCommand, STARTUP, Status, cycles, focus, form, use_error};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(FrequencyDialog, Model, DialogCommand<Box<Settings>>, render);

const MODES: [(&str, &str); 7] = [
    ("s", "S"),
    ("z", "Z"),
    ("y", "Y"),
    ("h", "H"),
    ("impedance", "Impedance"),
    ("transmission", "Transmission"),
    ("reflection", "Reflection"),
];
const PLOTS: [(&str, &str); 5] = [
    ("amplitude", "Amplitude"),
    ("phase", "Phase"),
    ("bode", "Bode"),
    ("groupDelay", "Group delay"),
    ("nyquist", "Nyquist"),
];

fn pairs(mode: &str) -> &'static [usize] {
    match mode {
        "transmission" => &[2, 1],
        "impedance" | "reflection" => &[0, 3],
        _ => &[0, 2, 1, 3],
    }
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Network,
    Multisine,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
enum Source {
    Network {
        analyzer: String,
        mode: String,
        entry: usize,
        reference: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        smith: bool,
    },
    Multisine {
        source: String,
        amplitude: String,
        cycles: u8,
        settling: String,
        starting_point: String,
        impulse_width: Option<String>,
    },
}

#[derive(Clone, Deserialize, Serialize)]
struct Settings {
    sweep: AcSettings,
    #[serde(flatten)]
    source: Source,
}

#[derive(Deserialize)]
struct Model {
    #[serde(flatten)]
    status: Status,
    kind: Kind,
    initial: Option<Settings>,
    sources: Vec<String>,
    analyzers: Vec<String>,
}

struct Draft {
    sweep: AcSettings,
    source: String,
    mode: String,
    smith: bool,
    entry: usize,
    reference: String,
    amplitude: String,
    cycles: String,
    settling: String,
    startup: String,
    impulse: bool,
    width: String,
}

impl Draft {
    fn new(model: &Model, choices: &[&str]) -> Self {
        let network = model.kind == Kind::Network;
        let mut draft = Self {
            sweep: model.initial.as_ref().map_or_else(
                || AcSettings {
                    start_frequency: "1k".into(),
                    end_frequency: if network { "1meg" } else { "8k" }.into(),
                    points: if network { "201" } else { "8" }.into(),
                    sweep_type: if network { "logarithmic" } else { "linear" }.into(),
                    diagrams: vec!["bode".into()],
                    loop_gain_only: false,
                },
                |initial| initial.sweep.clone(),
            ),
            source: String::new(),
            mode: "s".into(),
            entry: 2,
            smith: false,
            reference: "50".into(),
            amplitude: "10m".into(),
            cycles: "2".into(),
            settling: "1m".into(),
            startup: "calculateOperatingPoint".into(),
            impulse: false,
            width: "10u".into(),
        };
        match model.initial.as_ref().map(|settings| &settings.source) {
            Some(Source::Network {
                analyzer,
                mode,
                entry,
                reference,
                smith,
            }) => {
                draft.source.clone_from(analyzer);
                draft.mode.clone_from(mode);
                draft.entry = *entry;
                draft.reference.clone_from(reference);
                draft.smith = *smith;
            }
            Some(Source::Multisine {
                source,
                amplitude,
                cycles,
                settling,
                starting_point,
                impulse_width,
            }) => {
                draft.source.clone_from(source);
                draft.amplitude.clone_from(amplitude);
                draft.cycles = cycles.to_string();
                draft.settling.clone_from(settling);
                draft.startup.clone_from(starting_point);
                if let Some(width) = impulse_width {
                    draft.impulse = true;
                    draft.width.clone_from(width);
                }
            }
            None => {}
        }
        if !choices.contains(&draft.source.as_str()) {
            choices
                .first()
                .copied()
                .unwrap_or_default()
                .clone_into(&mut draft.source);
        }
        draft
    }

    fn accept(&self, network: bool) -> Result<Box<Settings>, &'static str> {
        if self.source.is_empty() {
            return Err(if network {
                "Place a Network analyzer and connect both port pairs."
            } else {
                "Place a voltage source."
            });
        }
        if !self.smith && self.sweep.diagrams.is_empty() {
            return Err("Choose at least one diagram.");
        }
        let source = if network {
            Source::Network {
                analyzer: self.source.clone(),
                mode: self.mode.clone(),
                entry: self.entry,
                reference: self.reference.clone(),
                smith: self.smith,
            }
        } else {
            Source::Multisine {
                source: self.source.clone(),
                amplitude: self.amplitude.clone(),
                cycles: cycles(&self.cycles, 128).ok_or("Choose 1 to 128 complete cycles.")?,
                settling: self.settling.clone(),
                starting_point: self.startup.clone(),
                impulse_width: self.impulse.then(|| self.width.clone()),
            }
        };
        Ok(Box::new(Settings {
            sweep: self.sweep.clone(),
            source,
        }))
    }
}

fn input(
    mut draft: Signal<Draft>,
    caption: &str,
    value: &str,
    update: fn(&mut Draft, String),
) -> Element {
    rsx! {
        label { class: "dialog-field",
            "{caption}"
            input {
                value: "{value}",
                oninput: move |event| update(&mut draft.write(), event.value()),
            }
        }
    }
}

fn network_fields(mut draft: Signal<Draft>) -> Element {
    let current = draft.read();
    let prefix = MODES
        .iter()
        .find(|(key, _)| *key == current.mode)
        .map_or("", |(_, label)| *label);
    let suffix = ["11", "12", "21", "22"];
    rsx! {
        {input(draft, "Reference (Ω)", &current.reference, |s, value| s.reference = value)}
        label { class: "dialog-field",
            "Mode"
            select {
                value: "{current.mode}",
                onchange: move |event| {
                    let mut state = draft.write();
                    state.mode = event.value();
                    if state.mode != "s" { state.smith = false; }
                    let entries = pairs(&state.mode);
                    if !entries.contains(&state.entry) {
                        state.entry = entries[0];
                    }
                },
                for (value, label) in MODES {
                    option {
                        value: "{value}",
                        selected: current.mode == value,
                        "{label}"
                    }
                }
            }
        }
        label { class: "dialog-field",
            "Port pair"
            select {
                disabled: current.smith,
                value: "{current.entry}",
                onchange: move |event| {
                    if let Ok(index) = event.value().parse() {
                        draft.write().entry = index;
                    }
                },
                for &index in pairs(&current.mode) {
                    option {
                        key: "{index}",
                        value: "{index}",
                        selected: current.entry == index,
                        "{prefix}{suffix[index]}"
                    }
                }
            }
        }
    }
}

fn signal_fields(mut draft: Signal<Draft>) -> Element {
    let current = draft.read();
    rsx! {
        {input(draft, "Cycles", &current.cycles, |s, value| s.cycles = value)}
        {input(draft, "Amplitude (V)", &current.amplitude, |s, value| s.amplitude = value)}
        {input(draft, "Steady-state (s)", &current.settling, |s, value| s.settling = value)}
        label { class: "dialog-field",
            "Input signal"
            select {
                value: if current.impulse { "impulse" } else { "multisine" },
                onchange: move |event| draft.write().impulse = event.value() == "impulse",
                option { value: "multisine", "Multisine" }
                option { value: "impulse", selected: current.impulse, "Impulse" }
            }
        }
        label { class: "dialog-field",
            "Impulse width (s)"
            input {
                disabled: !current.impulse,
                value: "{current.width}",
                oninput: move |event| draft.write().width = event.value(),
            }
        }
        label { class: "dialog-field startup",
            "Initial state"
            select {
                value: "{current.startup}",
                onchange: move |event| draft.write().startup = event.value(),
                for (value, label) in STARTUP {
                    option {
                        value: "{value}",
                        selected: current.startup == value,
                        "{label}"
                    }
                }
            }
        }
    }
}

fn plots(mut draft: Signal<Draft>, network: bool) -> Element {
    let state = draft.read();
    rsx! {
        if network && state.mode == "s" {
            label {
                input {
                    r#type: "checkbox",
                    checked: state.smith,
                    onchange: move |event| draft.write().smith = event.checked(),
                }
                "Smith chart only"
            }
        }
        p {
            if state.smith {
                "Plot S11 and S22 together. Use the cursors to inspect all four S parameters at each frequency."
            } else if network {
                "Connect P1 and P2 across a passive circuit. The first index is the receiving port."
            } else {
                "Place an output marker. Choose 2–64 tones that each complete whole periods during the selected cycles of the lowest tone."
            }
        }
        if !state.smith {
            div { class: "frequency-plots",
                for (value, label) in PLOTS {
                    label {
                        input {
                            r#type: "checkbox",
                            checked: state.sweep.diagrams.iter().any(|diagram| diagram == value),
                            onchange: move |event| {
                                let diagrams = &mut draft.write().sweep.diagrams;
                                if event.checked() {
                                    diagrams.push(value.to_owned());
                                } else {
                                    diagrams.retain(|diagram| diagram != value);
                                }
                            },
                        }
                        "{label}"
                    }
                }
            }
        }
    }
}

fn render(model: &Model, send: Callback<DialogCommand<Box<Settings>>>) -> Element {
    let network = model.kind == Kind::Network;
    let choices: Vec<_> = if network {
        model.analyzers.iter().map(String::as_str).collect()
    } else {
        model
            .sources
            .iter()
            .filter(|name| name.starts_with(['v', 'V']))
            .map(String::as_str)
            .collect()
    };
    let mut draft = use_signal(|| Draft::new(model, &choices));
    let error = use_error(&model.status);
    let state = draft.read();
    let contents = rsx! {
        div { class: "frequency-grid",
            label { class: "dialog-field",
                if network { "Analyzer" } else { "Voltage source" }
                select {
                    value: "{state.source}",
                    onmounted: focus,
                    onchange: move |event| draft.write().source = event.value(),
                    if choices.is_empty() {
                        option { value: "", "None placed" }
                    }
                    for name in choices {
                        option {
                            value: "{name}",
                            selected: state.source == name,
                            "{name}"
                        }
                    }
                }
            }
            label { class: "dialog-field",
                "Sweep"
                select {
                    value: "{state.sweep.sweep_type}",
                    onchange: move |event| draft.write().sweep.sweep_type = event.value(),
                    option { value: "linear", "Linear" }
                    option { value: "logarithmic", selected: state.sweep.sweep_type == "logarithmic", "Logarithmic" }
                }
            }
            {input(draft, "Start (Hz)", &state.sweep.start_frequency, |s, value| s.sweep.start_frequency = value)}
            {input(draft, "End (Hz)", &state.sweep.end_frequency, |s, value| s.sweep.end_frequency = value)}
            {input(draft, "Points", &state.sweep.points, |s, value| s.sweep.points = value)}
            if network {
                {network_fields(draft)}
            } else {
                {signal_fields(draft)}
            }
        }
        {plots(draft, network)}
    };
    form(
        &model.status,
        error,
        contents,
        send,
        move || draft.peek().accept(network),
        rsx! {},
        Some("OK"),
    )
}
