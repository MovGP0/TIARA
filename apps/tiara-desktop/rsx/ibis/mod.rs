//! IBIS pin, model and process corner selection for a single import token.
use crate::instruments::units::reading;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

crate::instrument_view!(IbisDialog, Snapshot, Message, render);

#[derive(Deserialize)]
struct Snapshot {
    draft: Draft,
    details: Option<Details>,
    failed: bool,
}

#[derive(Deserialize)]
struct Draft {
    token: String,
    file: String,
    components: Vec<Part>,
    selectors: Vec<Selector>,
    models: Vec<(String, String)>,
}

#[derive(Deserialize)]
struct Part {
    name: String,
    pins: Vec<Pin>,
}

#[derive(Deserialize)]
struct Pin {
    number: String,
    signal: String,
    model: String,
}

#[derive(Deserialize)]
struct Selector {
    name: String,
    choices: Vec<(String, String)>,
}

#[derive(Serialize, Clone, Copy, Default)]
#[serde(rename_all = "lowercase")]
enum Corner {
    #[default]
    Typical,
    Minimum,
    Maximum,
}

impl Corner {
    const fn value(self) -> &'static str {
        match self {
            Self::Typical => "typical",
            Self::Minimum => "minimum",
            Self::Maximum => "maximum",
        }
    }
}

#[derive(Serialize)]
struct Selection {
    token: String,
    component: String,
    pin: String,
    model: String,
    corner: Corner,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum Message {
    InspectQuery { spec: Selection },
    LabelEvent { label: &'static str },
}

#[derive(Clone, Copy, Default)]
struct Pick {
    component: usize,
    pin: usize,
    choice: usize,
    corner: Corner,
}

#[derive(Clone, Copy, PartialOrd, Ord, PartialEq, Eq)]
enum Preference {
    Input,
    Supported,
    Other,
}

impl Preference {
    fn from_type(kind: &str) -> Self {
        match kind.to_ascii_lowercase().as_str() {
            "input" => Self::Input,
            "output" | "3-state" | "i/o" | "terminator" => Self::Supported,
            _ => Self::Other,
        }
    }
}

// The parent keys the dialog by import token. Cache the index for that token
// while the adapter updates the inspection result.
struct Catalog {
    types: HashMap<String, String>,
    selectors: HashMap<String, (usize, usize, Preference)>,
}

impl Catalog {
    fn new(draft: &Draft) -> Self {
        let types: HashMap<_, _> = draft.models.iter().cloned().collect();
        let selectors = draft
            .selectors
            .iter()
            .enumerate()
            .map(|(index, selector)| {
                let (choice, preference) = selector
                    .choices
                    .iter()
                    .enumerate()
                    .map(|(i, (name, _))| {
                        (
                            i,
                            types
                                .get(name)
                                .map_or(Preference::Other, |kind| Preference::from_type(kind)),
                        )
                    })
                    .min_by_key(|&(_, preference)| preference)
                    .unwrap_or((0, Preference::Other));
                (selector.name.clone(), (index, choice, preference))
            })
            .collect();
        Self { types, selectors }
    }

    fn component(&self, draft: &Draft, component: usize, corner: Corner) -> Pick {
        let pin = draft.components[component]
            .pins
            .iter()
            .enumerate()
            .min_by_key(|(_, pin)| {
                self.selectors.get(&pin.model).map_or_else(
                    || {
                        self.types
                            .get(&pin.model)
                            .map_or(Preference::Other, |kind| Preference::from_type(kind))
                    },
                    |entry| entry.2,
                )
            })
            .map_or(0, |(index, _)| index);
        self.pin(
            draft,
            Pick {
                component,
                corner,
                ..Pick::default()
            },
            pin,
        )
    }

    fn pin(&self, draft: &Draft, pick: Pick, pin: usize) -> Pick {
        let model = &draft.components[pick.component].pins[pin].model;
        let choice = self.selectors.get(model).map_or(0, |entry| entry.1);
        Pick {
            pin,
            choice,
            ..pick
        }
    }

    fn choices<'a>(&self, draft: &'a Draft, pick: Pick) -> Vec<(&'a str, &'a str)> {
        let key = &draft.components[pick.component].pins[pick.pin].model;
        self.selectors.get(key).map_or_else(
            || vec![(key.as_str(), "")],
            |entry| {
                draft.selectors[entry.0]
                    .choices
                    .iter()
                    .map(|(name, description)| (name.as_str(), description.as_str()))
                    .collect()
            },
        )
    }

    fn selection(&self, draft: &Draft, pick: Pick) -> Selection {
        let part = &draft.components[pick.component];
        let choices = self.choices(draft, pick);
        Selection {
            token: draft.token.clone(),
            component: part.name.clone(),
            pin: part.pins[pick.pin].number.clone(),
            model: choices
                .get(pick.choice)
                .map_or("", |choice| choice.0)
                .to_owned(),
            corner: pick.corner,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Details {
    ground: f64,
    power: Option<f64>,
    resistance: f64,
    inductance: f64,
    capacitance: f64,
    die_capacitance: f64,
    input_low: Option<f64>,
    input_high: Option<f64>,
    #[serde(flatten)]
    model: Model,
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
enum Model {
    Receiver,
    Driver {
        inverting: bool,
        enable_active_high: Option<bool>,
        bidirectional: bool,
        ground_clamp: Option<f64>,
        power_clamp: Option<f64>,
        rise_seconds: f64,
        fall_seconds: f64,
        load_ohms: f64,
    },
    Terminator {
        ground_reference: Option<f64>,
        rgnd: Option<f64>,
        rpower: Option<f64>,
        rac: Option<f64>,
        cac: Option<f64>,
        package_only: bool,
    },
}

impl Model {
    const fn label(&self) -> &'static str {
        match self {
            Self::Driver {
                bidirectional: true,
                ..
            } => "Place I/O buffer",
            Self::Driver { .. } => "Place driver",
            Self::Terminator { .. } => "Place terminator",
            Self::Receiver => "Place receiver",
        }
    }

    fn hint(&self) -> String {
        match self {
            Self::Driver { enable_active_high, bidirectional, .. } => {
                let level = if *enable_active_high == Some(true) { "0 V" } else { "1 V" };
                if *bidirectional {
                    format!("Drive DATA and EN with 0 V or 1 V relative to LO. Set EN to {level} to receive on SIG. The input load and clamps stay connected.")
                } else if enable_active_high.is_none() {
                    "Drive DATA with 0 V or 1 V relative to LO. The output follows a first-order approximation of the measured ramp.".into()
                } else {
                    format!("Drive DATA and EN with 0 V or 1 V relative to LO. Set EN to {level} for high impedance. The clamps remain connected.")
                }
            }
            Self::Terminator { package_only: true, .. } => "This pin has package parasitics only. The model declares no termination resistor or clamp.".into(),
            Self::Terminator { .. } => "Connect the signal to SIG and the return to LO. Wire each additional reference to the indicated voltage.".into(),
            Self::Receiver => "Use voltages within the measured clamp ranges. TIARA embeds the input load in the draft.".into(),
        }
    }
}

impl Details {
    fn connections(&self) -> Element {
        rsx! {
            dl {
                class: "ibis-terminals",
                dt { "SIG" }
                dd { "Signal net" }
                dt { "LO" }
                dd { "Ground · " {reading(self.ground, "V")} }
                if let Some(power) = self.power {
                    dt { "HI" }
                    dd { "Supply · " {reading(power, "V")} }
                }
                if let Model::Driver { inverting, enable_active_high, ground_clamp, power_clamp, .. } = self.model {
                    dt { "DATA" }
                    dd { if inverting { "Inverting" } else { "Non-inverting" } }
                    if let Some(high) = enable_active_high {
                        dt { "EN" }
                        dd { if high { "Active high" } else { "Active low" } }
                    }
                    if let Some(volts) = ground_clamp {
                        dt { "GC" }
                        dd { "Low clamp · " {reading(volts, "V")} }
                    }
                    if let Some(volts) = power_clamp {
                        dt { "PC" }
                        dd { "High clamp · " {reading(volts, "V")} }
                    }
                }
                if let Model::Terminator { ground_reference: Some(volts), .. } = self.model {
                    dt { "GREF" }
                    dd { "Low reference · " {reading(volts, "V")} }
                }
            }
        }
    }

    fn render(&self) -> Element {
        let input = matches!(
            self.model,
            Model::Receiver
                | Model::Driver {
                    bidirectional: true,
                    ..
                }
        );
        rsx! {
            section {
                class: "ibis-info",
                aria_label: "Model details",
                h3 { "Connections" }
                {self.connections()}
                h3 { "Electrical values" }
                dl {
                    dt { "Pin resistance" }
                    dd { {reading(self.resistance, "Ω")} }
                    dt { "Pin inductance" }
                    dd { {reading(self.inductance, "H")} }
                    dt { "Pin capacitance" }
                    dd { {reading(self.capacitance, "F")} }
                    dt { "Die capacitance" }
                    dd { {reading(self.die_capacitance, "F")} }
                    if input {
                        if let Some(low) = self.input_low {
                            dt { "Input low" }
                            dd { {reading(low, "V")} }
                        }
                        if let Some(high) = self.input_high {
                            dt { "Input high" }
                            dd { {reading(high, "V")} }
                        }
                    }
                    if let Model::Driver { rise_seconds, fall_seconds, load_ohms, .. } = self.model {
                        dt { "Rise (20–80%)" }
                        dd { {reading(rise_seconds, "s")} }
                        dt { "Fall (80–20%)" }
                        dd { {reading(fall_seconds, "s")} }
                        dt { "Ramp test load" }
                        dd { {reading(load_ohms, "Ω")} }
                    }
                    if let Model::Terminator { rgnd, rpower, rac, cac, .. } = self.model {
                        for (name, value, unit) in [("Rgnd", rgnd, "Ω"), ("Rpower", rpower, "Ω"), ("Rac", rac, "Ω"), ("Cac", cac, "F")] {
                            if let Some(number) = value {
                                dt { "{name}" }
                                dd { {reading(number, unit)} }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

fn render(snapshot: &Snapshot, send: Callback<Message>) -> Element {
    let state = use_context::<Signal<Snapshot>>();
    let catalog = use_signal(|| Catalog::new(&snapshot.draft));
    let pick = use_signal(|| {
        catalog
            .peek()
            .component(&snapshot.draft, 0, Corner::Typical)
    });
    // Only the selection triggers inspection. A reply updates the preview
    // without initiating a second native request.
    use_effect(move || {
        let spec = catalog.peek().selection(&state.peek().draft, pick());
        send.call(Message::InspectQuery { spec });
    });
    use_effect(move || {
        let label = state
            .read()
            .details
            .as_ref()
            .map_or("Place model", |data| data.model.label());
        send.call(Message::LabelEvent { label });
    });
    let file = &snapshot.draft.file;
    rsx! {
        p {
            class: "ibis-file",
            title: "{file}",
            "{file}"
        }
        div {
            class: "ibis-columns",
            {controls(&snapshot.draft, state, catalog, pick)}
            if let Some(details) = &snapshot.details {
                {details.render()}
            } else {
                section {
                    class: "ibis-info",
                    role: "status",
                    if snapshot.failed { "Choose a supported model and corner." } else { "Checking model…" }
                }
            }
        }
        if let Some(details) = &snapshot.details {
            p { class: "ibis-hint", {details.model.hint()} }
        }
    }
}

fn controls(
    draft: &Draft,
    state: Signal<Snapshot>,
    catalog: Signal<Catalog>,
    mut pick: Signal<Pick>,
) -> Element {
    let selected = pick();
    let part = &draft.components[selected.component];
    let index = catalog.read();
    let choices = index.choices(draft, selected);
    let description = choices.get(selected.choice).map_or("", |choice| choice.1);
    rsx! {
        div {
            class: "ibis-choices",
            label {
                "Component"
                select {
                    value: "{selected.component}",
                    onmounted: focus,
                    onchange: move |event| {
                        if let Ok(component) = event.value().parse() {
                            pick.set(catalog.peek().component(&state.peek().draft, component, selected.corner));
                        }
                    },
                    for (i, item) in draft.components.iter().enumerate() {
                        option {
                            value: "{i}",
                            selected: i == selected.component,
                            "{item.name}"
                        }
                    }
                }
            }
            label {
                "Pin and signal"
                select {
                    value: "{selected.pin}",
                    onchange: move |event| {
                        if let Ok(pin) = event.value().parse() {
                            pick.set(catalog.peek().pin(&state.peek().draft, selected, pin));
                        }
                    },
                    for (i, pin) in part.pins.iter().enumerate() {
                        option {
                            value: "{i}",
                            selected: i == selected.pin,
                            "{pin.number} · {pin.signal}"
                        }
                    }
                }
            }
            label {
                "Model"
                select {
                    value: "{selected.choice}",
                    onchange: move |event| {
                        if let Ok(choice) = event.value().parse() {
                            pick.write().choice = choice;
                        }
                    },
                    for (i, (name, _)) in choices.into_iter().enumerate() {
                        option {
                            value: "{i}",
                            selected: i == selected.choice,
                            "{name}"
                            if let Some(kind) = index.types.get(name) { " · {kind}" }
                        }
                    }
                }
            }
            if !description.is_empty() {
                span { class: "ibis-description", "{description}" }
            }
            label {
                "Process corner"
                select {
                    value: selected.corner.value(),
                    onchange: move |event| {
                        pick.write().corner = match event.value().as_str() {
                            "minimum" => Corner::Minimum,
                            "maximum" => Corner::Maximum,
                            _ => Corner::Typical,
                        };
                    },
                    option { value: "typical", "Typical" }
                    option { value: "minimum", "Minimum" }
                    option { value: "maximum", "Maximum" }
                }
            }
        }
    }
}
