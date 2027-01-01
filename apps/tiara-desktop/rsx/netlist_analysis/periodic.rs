use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

crate::instrument_view!(PeriodicControls, Snapshot, PeriodicCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    draft: Draft,
    outputs: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Draft {
    SteadyState {
        steady: Steady,
    },
    FourierSeries {
        transient: Option<Transient>,
        series: Series,
    },
    FourierSpectrum {
        transient: Option<Transient>,
        spectrum: Spectrum,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Steady {
    values: [String; 4],
    transient_control: String,
    draw_excitation: bool,
    integration_method: String,
    integration_order: u8,
    options: Option<Options>,
}

#[derive(Deserialize)]
struct Options {
    values: [String; 7],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transient {
    start_display: String,
    end_display: String,
    starting_point: String,
}

#[derive(Deserialize)]
struct Sampling {
    output: String,
    start: String,
    samples: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Series {
    #[serde(flatten)]
    sampling: Sampling,
    base_frequency: String,
    harmonics: Option<f64>,
    format: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Spectrum {
    #[serde(flatten)]
    sampling: Sampling,
    stop: String,
    mode: String,
    window: String,
    phase_correction: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Group {
    Transient,
    Steady,
    Series,
    Spectrum,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum PeriodicCommand {
    ChangeCommand { group: Group, patch: Value },
    FocusCommand,
}

#[derive(Clone, Copy)]
struct Edit {
    group: Group,
    send: Callback<PeriodicCommand>,
}

impl Edit {
    fn apply(self, patch: Value) {
        self.send.call(PeriodicCommand::ChangeCommand {
            group: self.group,
            patch,
        });
    }

    fn text(
        self,
        label: &str,
        key: &'static str,
        value: &str,
        placeholder: Option<&str>,
    ) -> Element {
        rsx! {
            label {
                "{label}"
                input {
                    value,
                    placeholder,
                    required: placeholder.is_none(),
                    oninput: move |event| self.apply(json!({(key): event.value()})),
                }
            }
        }
    }

    fn select(
        self,
        label: &str,
        key: &'static str,
        value: &str,
        choices: &[(&str, &str)],
    ) -> Element {
        rsx! {
            label {
                "{label}"
                select {
                    onchange: move |event| self.apply(json!({(key): event.value()})),
                    for &(code, caption) in choices {
                        option {
                            value: code,
                            selected: code == value,
                            "{caption}"
                        }
                    }
                }
            }
        }
    }

    fn startup(self, key: &'static str, current: &str) -> Element {
        self.select(
            "Initial state",
            key,
            current,
            &[
                ("calculateOperatingPoint", "Operating point"),
                ("useInitialConditions", "Saved initial conditions"),
                ("zeroInitialValues", "Zero initial values"),
            ],
        )
    }
}

fn steady_fields(steady: &Steady, edit: Edit, model: Signal<Snapshot>) -> Element {
    let labels = [
        "Start display (s)",
        "Max searching time (s)",
        "Final checking time (s)",
        "Final accuracy (%)",
    ];
    let trapezoidal = steady.integration_method == "trapezoidal";
    let max_order = if trapezoidal { 2 } else { 6 };
    let order = steady.integration_order;
    let limit = steady
        .options
        .as_ref()
        .map_or("0", |options| options.values[6].as_str());
    rsx! {
        for (index, label) in labels.into_iter().enumerate() {
            label {
                "{label}"
                input {
                    required: true,
                    value: "{steady.values[index]}",
                    oninput: move |event| {
                        if let Draft::SteadyState { steady } = &model.peek().draft {
                            let mut values = steady.values.clone();
                            values[index] = event.value();
                            edit.apply(json!({ "values": values }));
                        }
                    },
                }
            }
        }
        {edit.startup("transientControl", &steady.transient_control)}
        label {
            "Integration"
            select {
                onchange: move |event| edit.apply(json!({
                    "integrationMethod": event.value(),
                    "integrationOrder": order.min(2),
                })),
                option {
                    value: "trapezoidal",
                    selected: trapezoidal,
                    "Trapezoidal"
                }
                option {
                    value: "gear",
                    selected: !trapezoidal,
                    "Gear"
                }
            }
        }
        label {
            "Order"
            select {
                onchange: move |event| edit.apply(json!({ "integrationOrder": event.value().parse::<u8>().ok() })),
                for n in 1..=max_order {
                    option {
                        selected: n == order,
                        "{n}"
                    }
                }
            }
        }
        label {
            "Iteration limit"
            input {
                r#type: "number",
                min: "0",
                required: true,
                value: limit,
                oninput: move |event| edit.apply(json!({
                    "options": { "values": ["0", "0", "0", "0", "0", "0", event.value()] }
                })),
            }
        }
        label {
            input {
                r#type: "checkbox",
                checked: steady.draw_excitation,
                onchange: move |event| edit.apply(json!({ "drawExcitation": event.checked() })),
            }
            " Draw excitation"
        }
        small { "Transient iteration requires constant sources and a positive RLC network with storage. Use 0 for the default iteration limit." }
    }
}

fn sampling_fields(sampling: &Sampling, outputs: &[String], edit: Edit) -> Element {
    rsx! {
        label {
            "Output"
            select {
                onchange: move |event| edit.apply(json!({ "output": event.value() })),
                if outputs.is_empty() {
                    option {
                        value: "",
                        "First available signal"
                    }
                }
                for name in outputs {
                    option {
                        selected: name == &sampling.output,
                        "{name}"
                    }
                }
            }
        }
        label {
            "Sample count"
            select {
                onchange: move |event| edit.apply(json!({ "samples": event.value().parse::<u32>().ok() })),
                for n in (0..10).map(|i| 128_u32 << i) {
                    option {
                        selected: n == sampling.samples,
                        "{n}"
                    }
                }
            }
        }
        {edit.text("Window start (s)", "start", &sampling.start, Some("First sample"))}
    }
}

fn series_fields(series: &Series, edit: Edit) -> Element {
    let maximum = series.sampling.samples / 2;
    let harmonic = series.harmonics.map_or_else(String::new, |n| n.to_string());
    rsx! {
        {edit.text("Base frequency (Hz)", "baseFrequency", &series.base_frequency, Some("One full interval"))}
        label {
            "Last harmonic"
            input {
                r#type: "number",
                min: "1",
                max: "{maximum}",
                placeholder: "Nyquist",
                value: harmonic,
                oninput: move |event| edit.apply(json!({ "harmonics": event.value().parse::<f64>().ok() })),
            }
        }
        {edit.select("Coefficients", "format", &series.format, &[
            ("cosinePhase", "Amplitude and phase"),
            ("complexPhase", "Complex magnitude and phase"),
            ("sineCosine", "Cosine and sine"),
            ("rmsPhase", "RMS and phase"),
            ("effectiveComponents", "RMS cosine and sine"),
        ])}
    }
}

fn spectrum_fields(spectrum: &Spectrum, edit: Edit) -> Element {
    rsx! {
        {edit.text("Window end (s)", "stop", &spectrum.stop, Some("Last sample"))}
        {edit.select("FFT window", "window", &spectrum.window, &[
            ("uniform", "Uniform"),
            ("hanning", "Hanning"),
            ("flattop", "Flattop"),
            ("blackman", "Blackman"),
            ("hamming", "Hamming"),
            ("bartlet", "Bartlett"),
        ])}
        {edit.select("Scaling", "mode", &spectrum.mode, &[
            ("spectralDensity", "Spectral density"),
            ("spectrum", "Spectrum"),
        ])}
        label {
            input {
                r#type: "checkbox",
                checked: spectrum.phase_correction,
                onchange: move |event| edit.apply(json!({ "phaseCorrection": event.checked() })),
            }
            " Phase correction"
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<PeriodicCommand>) -> Element {
    let model = use_context::<Signal<Snapshot>>();
    use_effect(move || send.call(PeriodicCommand::FocusCommand));
    let edit = |group| Edit { group, send };
    let (transient, sampling, group) = match &snapshot.draft {
        Draft::SteadyState { steady } => return steady_fields(steady, edit(Group::Steady), model),
        Draft::FourierSeries { transient, series } => (transient, &series.sampling, Group::Series),
        Draft::FourierSpectrum {
            transient,
            spectrum,
        } => (transient, &spectrum.sampling, Group::Spectrum),
    };
    let timing = edit(Group::Transient);
    rsx! {
        if let Some(fields) = transient {
            {timing.text("Transient start (s)", "startDisplay", &fields.start_display, None)}
            {timing.text("Transient end (s)", "endDisplay", &fields.end_display, None)}
            {timing.startup("startingPoint", &fields.starting_point)}
        }
        {sampling_fields(sampling, &snapshot.outputs, edit(group))}
        if let Draft::FourierSeries { series, .. } = &snapshot.draft {
            {series_fields(series, edit(group))}
        }
        if let Draft::FourierSpectrum { spectrum, .. } = &snapshot.draft {
            {spectrum_fields(spectrum, edit(group))}
        }
        small {
            if transient.is_some() {
                "Transient settings apply to this run only."
            } else {
                "Timing follows the edited .TRAN directive."
            }
            " The FFT resamples the interval and excludes its endpoint."
        }
    }
}
