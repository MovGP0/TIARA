//! Filter editor. The host owns the persisted draft, imported DTB and native jobs.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Deserialize)]
struct Snapshot {
    settings: Draft,
    bands: Vec<Band>,
    custom: Amplifier,
    revision: u32,
    checked: bool,
    stored: bool,
    pending: Option<Job>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Job {
    Check,
    Load,
    Macro,
    Dtb,
}

#[derive(Deserialize)]
struct Band {
    id: String,
    title: String,
    labels: Vec<String>,
    edges: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Draft {
    selectivity: String,
    approximation: String,
    realisation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    amplifier: Option<Amplifier>,
    series_first: bool,
    pass_db: String,
    stop_db: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pass_db2: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stop_db2: Option<String>,
    edges: Vec<String>,
    resistance: String,
    capacitance: String,
    start_hz: String,
    stop_hz: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Amplifier {
    Ideal,
    Standard,
    Spice {
        model: String,
        #[serde(flatten)]
        pins_and_source: serde_json::Map<String, serde_json::Value>,
    },
}

#[derive(Serialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
enum FilterCommand {
    Change(Box<Draft>),
    Open,
    Save,
    Dtb,
    Reset,
}

crate::instrument_view!(FilterDesignDialog, Snapshot, FilterCommand, render);

#[derive(Clone, Copy)]
enum Field {
    Selectivity,
    Approximation,
    Pass,
    Stop,
    SecondPass,
    SecondStop,
    Edge(usize),
    StartHz,
    StopHz,
    Realisation,
    Branch,
    Resistance,
    Capacitance,
    Model,
    EditModel,
}

type Edit = Callback<(Field, String)>;

fn editor(view: &Snapshot, send: Callback<FilterCommand>) -> Edit {
    // Restore the last custom amplifier when switching models within one document.
    let saved = use_hook(|| Rc::new(RefCell::new(None::<(u32, Amplifier)>)));
    let revision = view.revision;
    let defaults = view
        .bands
        .iter()
        .map(|b| (b.id.clone(), b.edges.clone()))
        .collect::<Vec<_>>();
    let custom = view.custom.clone();
    let draft = view.settings.clone();
    use_callback(move |(field, value): (Field, String)| {
        let mut next = draft.clone();
        if matches!(field, Field::Realisation | Field::Model)
            && let Some(amplifier @ Amplifier::Spice { .. }) = next.amplifier.take()
        {
            *saved.borrow_mut() = Some((revision, amplifier));
        }
        match field {
            Field::Selectivity => {
                let Some((_, edges)) = defaults.iter().find(|(id, _)| id == &value) else {
                    return;
                };
                next.selectivity = value;
                next.edges.clone_from(edges);
                next.pass_db2 = None;
                next.stop_db2 = None;
            }
            Field::Approximation => next.approximation = value,
            Field::Pass => next.pass_db = value,
            Field::Stop => next.stop_db = value,
            Field::SecondPass => next.pass_db2 = Some(value),
            Field::SecondStop => next.stop_db2 = Some(value),
            Field::Edge(i) => {
                if let Some(edge) = next.edges.get_mut(i) {
                    *edge = value;
                }
            }
            Field::StartHz => next.start_hz = value,
            Field::StopHz => next.stop_hz = value,
            Field::Branch => next.series_first = value == "series",
            Field::Resistance => next.resistance = value,
            Field::Capacitance => next.capacitance = value,
            Field::Realisation => {
                next.amplifier = (value == "opamp").then_some(Amplifier::Ideal);
                next.realisation = if value == "passive" {
                    if next.approximation == "inversechebyshev" {
                        next.approximation = "butterworth".into();
                    }
                    "passive"
                } else {
                    "active"
                }
                .into();
            }
            Field::Model => {
                next.amplifier = Some(match value.as_str() {
                    "ideal" => Amplifier::Ideal,
                    "standard" => Amplifier::Standard,
                    "spice" => saved
                        .borrow()
                        .as_ref()
                        .filter(|(id, _)| *id == revision)
                        .map_or_else(|| custom.clone(), |(_, amp)| amp.clone()),
                    _ => return,
                });
            }
            Field::EditModel => {}
        }
        send.call(FilterCommand::Change(Box::new(next)));
    })
}

fn input(label: &str, value: &str, placeholder: Option<&str>, field: Field, edit: Edit) -> Element {
    rsx! {
        label {
            "{label}"
            input {
                value,
                placeholder,
                autocomplete:"off",
                spellcheck:"false",
                oninput:move |event|edit.call((field,event.value())),
            }
        }
    }
}

fn limits(draft: &Draft, bands: &[Band], edit: Edit) -> Element {
    let bandstop = draft.selectivity == "bandstop";
    let band = bandstop || draft.selectivity == "bandpass";
    let pass = if bandstop {
        "Passband 1 loss (dB)"
    } else {
        "Passband loss (dB)"
    };
    let stop = if band {
        "Stopband 1 loss (dB)"
    } else {
        "Stopband loss (dB)"
    };
    let selected = bands.iter().find(|b| b.id == draft.selectivity);
    rsx! {
        label {
            "Selectivity"
            select {
                value:"{draft.selectivity}",
                onmounted:move |event|{spawn(async move {let _=event.set_focus(true).await;});},
                onchange:move |event|edit.call((Field::Selectivity,event.value())),
                for choice in bands {
                    option {
                        value:"{choice.id}",
                        selected:choice.id==draft.selectivity,
                        "{choice.title}"
                    }
                }
            }
        }
        label {
            "Approximation"
            select {
                value:"{draft.approximation}",
                onchange:move |event|edit.call((Field::Approximation,event.value())),
                for (id,title) in [("butterworth","Butterworth"),("chebyshev","Chebyshev I"),("elliptic","Elliptic"),("inversechebyshev","Inverse Chebyshev")]{
                    if id!="inversechebyshev"||draft.realisation=="active"{
                        option {
                            value:id,
                            selected:draft.approximation==id,
                            "{title}"
                        }
                    }
                }
            }
        }
        {input(pass,&draft.pass_db,None,Field::Pass,edit)}
        {input(stop,&draft.stop_db,None,Field::Stop,edit)}
        if bandstop{
            {input("Passband 2 loss (dB)",draft.pass_db2.as_deref().unwrap_or_default(),Some(&draft.pass_db),Field::SecondPass,edit)}
        }
        if band{
            {input("Stopband 2 loss (dB)",draft.stop_db2.as_deref().unwrap_or_default(),Some(&draft.stop_db),Field::SecondStop,edit)}
            p {"Leave the second limit blank to match the first. Synthesis uses the stricter limit of each pair."}
        }
        h3 {"Band edges"}
        if let Some(selected)=selected{
            for (index,(label,value)) in selected.labels.iter().zip(&draft.edges).enumerate(){
                {input(&format!("{label} edge (Hz)"),value,None,Field::Edge(index),edit)}
            }
        }
        {input("Sweep start (Hz)",&draft.start_hz,None,Field::StartHz,edit)}
        {input("Sweep stop (Hz)",&draft.stop_hz,None,Field::StopHz,edit)}
    }
}

fn choice(field: Field, value: &str, options: &[(&str, &str)], edit: Edit) -> Element {
    rsx! {
        select {
            value,
            onchange:move |event|edit.call((field,event.value())),
            for &(id,title) in options{
                option {
                    value:id,
                    selected:value==id,
                    "{title}"
                }
            }
        }
    }
}

fn implementation(draft: &Draft, checked: bool, edit: Edit) -> Element {
    let mode = if draft.amplifier.is_some() {
        "opamp"
    } else {
        draft.realisation.as_str()
    };
    let branch = if draft.series_first {
        "series"
    } else {
        "shunt"
    };
    let capacitance = if draft.amplifier.is_some() {
        "Integrator capacitance (F)"
    } else {
        "Gyrator capacitance (F)"
    };
    rsx! {
        h3 {"Implementation"}
        label {
            "Realisation"
            {choice(
                Field::Realisation,
                mode,
                &[("passive","Passive LC"),("active","Active Gm-C"),("opamp","Active op-amp")],
                edit,
            )}
        }
        label {
            "First branch"
            {choice(
                Field::Branch,
                branch,
                &[("series","Series"),("shunt","Shunt")],
                edit,
            )}
        }
        {input("Source resistance (Ω)",&draft.resistance,None,Field::Resistance,edit)}
        if draft.realisation=="active"{
            {input(capacitance,&draft.capacitance,None,Field::Capacitance,edit)}
            if draft.amplifier.is_none(){
                p {"Ideal transconductance sources and capacitors replace the inductors."}
            }
        }
        if let Some(amp)=&draft.amplifier{
            {amplifier(amp,checked,edit)}
        }
        if matches!(draft.approximation.as_str(),"elliptic"|"inversechebyshev"){
            p {"Matched terminations use an odd prototype order up to 9. Band filters double that order."}
        }
    }
}

fn amplifier(amp: &Amplifier, checked: bool, edit: Edit) -> Element {
    let model = match amp {
        Amplifier::Ideal => "ideal",
        Amplifier::Standard => "standard",
        Amplifier::Spice { .. } => "spice",
    };
    rsx! {
        label {
            class:"filter-model",
            "Op-amp model"
            {choice(
                Field::Model,
                model,
                &[("ideal","Ideal"),("standard","Standard"),("spice","Custom SPICE")],
                edit,
            )}
        }
        p {
            "Four op-amps simulate each inductor."
            if matches!(amp,Amplifier::Ideal){
                " Ideal amplifiers have unlimited gain and bandwidth."
            }else if matches!(amp,Amplifier::Standard){
                " The single-pole model has a DC gain of 100,000 and a 10 MHz gain-bandwidth product."
            }
        }
        if checked{
            if let Amplifier::Spice{model,..}=amp{
                div {
                    class:"filter-tools",
                    strong {"{model}"}
                    button {
                        r#type:"button",
                        onclick:move |_|edit.call((Field::EditModel,String::new())),
                        "Edit model"
                    }
                }
            }
        }
    }
}

fn render(view: &Snapshot, send: Callback<FilterCommand>) -> Element {
    let edit = editor(view, send);
    let loading = view.pending == Some(Job::Load);
    let empty = !view.checked
        && !view.stored
        && !matches!(view.settings.amplifier, Some(Amplifier::Spice { .. }));
    rsx! {
        section {
            class:"filter-inputs",
            aria_label:"Filter settings",
            aria_busy:"{loading}",
            div {
                class:"filter-tools filter-files",
                button {
                    r#type:"button",
                    title:"Open TIARA JSON or a legacy DTB file",
                    onclick:move |_|send.call(FilterCommand::Open),
                    "Load settings"
                }
                button {
                    r#type:"button",
                    title:"Download TIARA JSON",
                    onclick:move |_|send.call(FilterCommand::Save),
                    "Save settings"
                }
                button {
                    r#type:"button",
                    class:"filter-save-dtb",
                    disabled:view.pending.is_some(),
                    onclick:move |_|send.call(FilterCommand::Dtb),
                    if view.pending==Some(Job::Dtb) {"Saving…"} else {"Save DTB"}
                }
                button {
                    r#type:"button",
                    onclick:move |_|send.call(FilterCommand::Reset),
                    "Reset"
                }
            }
            p {"Load JSON or DTB. Use Save settings for JSON with circuit options, or Save DTB for filter limits and coefficients."}
            {limits(&view.settings,&view.bands,edit)}
            {implementation(&view.settings,view.checked,edit)}
        }
        if empty {
            section {
                class:"filter-empty",
                role:"status",
                h3 {if view.pending==Some(Job::Check){"Calculating response…"}else{"Filter preview"}}
                p {"Choose Check to calculate gain, phase and component values. You can also download the SPICE netlist."}
                p {"Build opens an editable circuit. Download a .tsm macro to reuse the filter in another schematic."}
                p {"Enter positive losses and increasing edge frequencies. Values accept SI prefixes, such as 10k or 10 kHz."}
            }
        }
    }
}
