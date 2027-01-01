use super::font::{self, Font, FontEvent};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(AxisDialog, Snapshot, AxisCommand, render);

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Scale {
    Linear,
    Logarithmic,
    Decibels,
}

impl Scale {
    const fn value(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Logarithmic => "logarithmic",
            Self::Decibels => "decibels",
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum FontKey {
    Axis,
    Number,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Presentation {
    title: String,
    lower: f64,
    upper: f64,
    scale: Scale,
    manual_scale: bool,
    divisions: f64,
    precision: f64,
    number_format: String,
    divide_by_factor: f64,
    axis_font: Font,
    number_font: Font,
}

impl Presentation {
    const fn font(&mut self, key: FontKey) -> &mut Font {
        match key {
            FontKey::Axis => &mut self.axis_font,
            FontKey::Number => &mut self.number_font,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lane {
    name: String,
    source_name: Option<String>,
    #[serde(default)]
    shared_axis: bool,
}

#[derive(Deserialize)]
struct Range {
    title: String,
    limits: [f64; 2],
}

#[derive(Deserialize)]
struct Ranges {
    linear: Range,
    logarithmic: Range,
    decibels: Range,
}

#[derive(Deserialize)]
struct FontResponse {
    id: usize,
    key: FontKey,
    font: Font,
}

#[derive(Deserialize)]
struct Snapshot {
    presentation: Presentation,
    imported: bool,
    lane: Option<Lane>,
    ranges: Option<Ranges>,
    picked: Option<FontResponse>,
    submit: usize,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum AxisCommand {
    Apply { value: Box<Presentation> },
    Cancel,
    Invalid { message: &'static str },
    Pick { key: FontKey, font: Font },
}

struct Draft {
    value: Presentation,
    lower: String,
    upper: String,
    factor: String,
    edited_title: bool,
    picked: usize,
    submitted: usize,
}

impl Draft {
    fn new(value: &Presentation) -> Self {
        Self {
            lower: value.lower.to_string(),
            upper: value.upper.to_string(),
            factor: value.divide_by_factor.to_string(),
            value: value.clone(),
            edited_title: false,
            picked: 0,
            submitted: 0,
        }
    }

    fn change_scale(&mut self, snapshot: &Snapshot, scale: Scale) {
        self.value.scale = scale;
        let Some(ranges) = &snapshot.ranges else {
            return;
        };
        // Logarithmic limits cannot reuse a linear zero or negative dB limits.
        let range = match scale {
            Scale::Linear => &ranges.linear,
            Scale::Logarithmic => &ranges.logarithmic,
            Scale::Decibels => &ranges.decibels,
        };
        self.lower = range.limits[0].to_string();
        self.upper = range.limits[1].to_string();
        if !self.edited_title {
            let original = &snapshot.presentation;
            let changed_units = (scale == Scale::Decibels) != (original.scale == Scale::Decibels);
            self.value.title.clone_from(if changed_units {
                &range.title
            } else {
                &original.title
            });
        }
    }

    fn apply(&self, snapshot: &Snapshot) -> AxisCommand {
        let [Some(lower), Some(upper), Some(factor)] = [&self.lower, &self.upper, &self.factor]
            .map(|s| s.trim().parse::<f64>().ok().filter(|n| n.is_finite()))
        else {
            return AxisCommand::Invalid {
                message: "Axis limits and division factor must be finite numbers.",
            };
        };
        let value = Presentation {
            lower,
            upper,
            divide_by_factor: factor,
            ..self.value.clone()
        };
        if snapshot.imported && value == snapshot.presentation {
            AxisCommand::Cancel
        } else {
            AxisCommand::Apply {
                value: Box::new(value),
            }
        }
    }
}

fn font_controls(
    label: &str,
    key: FontKey,
    state: Signal<Draft>,
    send: Callback<AxisCommand>,
) -> Element {
    let draft = state.read();
    let (field, font) = match key {
        FontKey::Axis => ("axis", &draft.value.axis_font),
        FontKey::Number => ("number", &draft.value.number_font),
    };
    font::fields(label, font, field, move |event| {
        let mut state = state;
        let mut current = state.write();
        let font = current.value.font(key);
        if matches!(event, FontEvent::Pick) {
            send.call(AxisCommand::Pick {
                key,
                font: font.clone(),
            });
        } else {
            font.change(event);
        }
    })
}

fn fonts(lane: bool, state: Signal<Draft>, send: Callback<AxisCommand>) -> Element {
    let (title, number) = if lane {
        ("Caption", "State")
    } else {
        ("Title", "Number")
    };
    rsx! {
        div {
            class: "axis-fonts",
            {font_controls(title, FontKey::Axis, state, send)}
            {font_controls(number, FontKey::Number, state, send)}
        }
    }
}

fn title_field(label: &str, mut state: Signal<Draft>) -> Element {
    let draft = state.read();
    rsx! {
        label {
            class: "dialog-field",
            "{label}"
            input {
                value: "{draft.value.title}",
                maxlength: 1024,
                onmounted: super::focus,
                oninput: move |event| {
                    let mut data = state.write();
                    data.edited_title = true;
                    data.value.title = event.value();
                },
            }
        }
    }
}

fn lane_fields(lane: &Lane, state: Signal<Draft>, send: Callback<AxisCommand>) -> Element {
    let name = lane
        .source_name
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&lane.name);
    rsx! {
        p {
            class: "presentation-hint",
            "Source signal "
            strong { "{name}" }
            if lane.shared_axis { ". This axis is shared and can only be viewed." }
            else { ". Leave the caption empty to display the signal name." }
        }
        fieldset {
            class: "digital-lane-fields",
            disabled: lane.shared_axis,
            {title_field("Caption", state)}
            {fonts(true, state, send)}
        }
        p {
            class: "presentation-hint",
            "The state font applies to bus values and special logic states. Formatting keeps all recorded transitions."
        }
    }
}

fn limits(source: Signal<Snapshot>, mut state: Signal<Draft>) -> Element {
    let draft = state.read();
    let amplitude = source.read().ranges.is_some();
    let scale = draft.value.scale;
    let db = scale == Scale::Decibels;
    rsx! {
        label {
            class: "dialog-check",
            input {
                r#type: "checkbox",
                checked: draft.value.manual_scale,
                onchange: move |event| state.write().value.manual_scale = event.checked(),
            }
            "Manual scale"
        }
        label {
            class: "dialog-field",
            "Lower limit"
            input {
                value: "{draft.lower}",
                oninput: move |event| state.write().lower = event.value(),
            }
        }
        label {
            class: "dialog-field",
            "Upper limit"
            input {
                value: "{draft.upper}",
                oninput: move |event| state.write().upper = event.value(),
            }
        }
        label {
            class: "dialog-field",
            "Scale"
            select {
                aria_label: "Scale",
                value: scale.value(),
                disabled: db && !amplitude,
                onchange: move |event| {
                    let selected = match event.value().as_str() {
                        "logarithmic" => Scale::Logarithmic,
                        "decibels" => Scale::Decibels,
                        _ => Scale::Linear,
                    };
                    state.write().change_scale(&source.peek(), selected);
                },
                option {
                    value: "linear",
                    selected: scale == Scale::Linear,
                    "Linear"
                }
                option {
                    value: "logarithmic",
                    selected: scale == Scale::Logarithmic,
                    "Logarithmic"
                }
                if amplitude || db {
                    option {
                        value: "decibels",
                        selected: db,
                        "Decibels (dB)"
                    }
                }
            }
        }
        if db {
            p {
                class: "presentation-hint",
                if amplitude {
                    "Limits are in dB. Zero magnitude leaves a gap. Linear scale restores the original magnitudes."
                } else {
                    "This saved scale requires AC magnitude samples on every curve sharing the axis to change units."
                }
            }
        }
    }
}

fn labels(imported: bool, mut state: Signal<Draft>) -> Element {
    let draft = state.read();
    let formats = if imported {
        [
            ("decimal", "Decimal"),
            ("engineering", "Engineering"),
            ("archiveScientific", "Scientific"),
        ]
    } else {
        [
            ("general", "General"),
            ("fixed", "Fixed"),
            ("scientific", "Scientific"),
        ]
    };
    rsx! {
        label {
            class: "dialog-field",
            "Divisions"
            input {
                r#type: "number",
                min: "1",
                max: "20",
                value: "{draft.value.divisions}",
                oninput: move |event| state.write().value.divisions = event.value().parse().unwrap_or_default(),
            }
        }
        label {
            class: "dialog-field",
            "Precision"
            input {
                r#type: "number",
                min: if draft.value.number_format == "general" { "1" } else { "0" },
                max: "15",
                value: "{draft.value.precision}",
                oninput: move |event| state.write().value.precision = event.value().parse().unwrap_or_default(),
            }
        }
        label {
            class: "dialog-field",
            "Number format"
            select {
                aria_label: "Number format",
                value: "{draft.value.number_format}",
                onchange: move |event| state.write().value.number_format = event.value(),
                for (value, title) in formats {
                    option {
                        value,
                        selected: value == draft.value.number_format,
                        "{title}"
                    }
                }
            }
        }
        label {
            class: "dialog-field",
            "Divide labels by"
            input {
                value: "{draft.factor}",
                oninput: move |event| state.write().factor = event.value(),
            }
        }
        p {
            class: "presentation-hint",
            if imported { "Use 0 for automatic division. " }
            "Without Manual scale, limits follow the data. The table keeps all source values."
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<AxisCommand>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let mut state = use_signal(|| Draft::new(&snapshot.presentation));
    use_effect(move || {
        let view = source.read();
        let picked = state.peek().picked;
        if let Some(response) = &view.picked
            && response.id != picked
        {
            let mut draft = state.write();
            draft.value.font(response.key).clone_from(&response.font);
            draft.picked = response.id;
        }
        if view.submit != state.peek().submitted {
            let mut draft = state.write();
            draft.submitted = view.submit;
            send.call(draft.apply(&view));
        }
    });
    if let Some(lane) = &snapshot.lane {
        return lane_fields(lane, state, send);
    }
    rsx! {
        {title_field("Title", state)}
        {limits(source, state)}
        {labels(snapshot.imported, state)}
        {fonts(false, state, send)}
    }
}
