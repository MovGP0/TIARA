use super::Editor;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct AcInfo {
    control: String,
    target: String,
    nodes: Vec<String>,
    unit: String,
    draft: AcEvent,
}

#[derive(Clone, Deserialize, Serialize)]
struct AcEvent {
    node: String,
    frequency: String,
    magnitude: String,
    from: String,
    to: String,
}

crate::instrument_view!(AcOptimizationDialog, AcInfo, AcEvent, ac);

fn ac(view: &AcInfo, send: Callback<AcEvent>) -> Element {
    let editor = Editor::new(&view.draft, send);
    let node = &editor.draft.read().node;
    rsx! {
        p {
            "Control component: "
            strong { "{view.control}" }
            " · Target component: {view.target}"
        }
        label {
            class: "dialog-field",
            "Output voltage magnitude"
            select {
                value: "{node}",
                onchange: move |event| editor.change(|draft| draft.node=event.value()),
                for name in &view.nodes {
                    option {
                        value: "{name}",
                        selected: name==node,
                        "|V({name})|"
                    }
                }
            }
        }
        {editor.text("Frequency [Hz]", |d| &mut d.frequency, true, true, 256)}
        {editor.text("Voltage magnitude goal [V]", |d| &mut d.magnitude, false, true, 256)}
        {editor.text(&format!("Lower control value [{}]",view.unit), |d| &mut d.from, false, true, 256)}
        {editor.text(&format!("Upper control value [{}]",view.unit), |d| &mut d.to, false, true, 256)}
        p { "The search returns a suggested R, L or C value within these limits. Enter the suggested value in Properties to use it." }
        p { "The endpoint responses must bracket the voltage goal." }
    }
}

#[derive(Deserialize)]
struct TemperatureInfo {
    control: String,
    target: String,
    node: String,
    draft: ResistanceEvent,
}

#[derive(Clone, Deserialize, Serialize)]
struct ResistanceEvent {
    celsius: String,
    ppm: String,
    volts: String,
    from: String,
    to: String,
}

crate::instrument_view!(
    TemperatureOptimizationDialog,
    TemperatureInfo,
    ResistanceEvent,
    optimization
);

fn optimization(view: &TemperatureInfo, send: Callback<ResistanceEvent>) -> Element {
    let editor = Editor::new(&view.draft, send);
    rsx! {
        p {
            "Find a nominal resistance for "
            strong { "{view.control}" }
            " that brings V({view.node}) at {view.target} to the voltage goal."
        }
        {editor.text("Resistor temperature [°C]", |d| &mut d.celsius, true, true, 128)}
        {editor.text("Temperature coefficient TC1 [ppm/K]", |d| &mut d.ppm, false, true, 128)}
        {editor.text("Voltage goal [V]", |d| &mut d.volts, false, true, 128)}
        {editor.text("Lower resistance [Ω]", |d| &mut d.from, false, true, 128)}
        {editor.text("Upper resistance [Ω]", |d| &mut d.to, false, true, 128)}
        p { "The bounds refer to 27 °C. Only {view.control} changes temperature. The result is a suggestion and leaves the schematic unchanged." }
    }
}

#[derive(Clone, Deserialize, Serialize)]
struct TemperatureEvent {
    start: String,
    end: String,
    points: String,
}

crate::instrument_view!(
    TemperatureDialog,
    TemperatureEvent,
    TemperatureEvent,
    temperature
);

fn temperature(view: &TemperatureEvent, send: Callback<TemperatureEvent>) -> Element {
    let editor = Editor::new(view, send);
    rsx! {
        {editor.text("Start temperature [C]", |d| &mut d.start, true, false, 256)}
        {editor.text("End temperature [C]", |d| &mut d.end, false, false, 256)}
        {editor.text("Number of points", |d| &mut d.points, false, false, 256)}
    }
}
