use super::units::{Distance, precision};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bounds {
    size: [f64; 3],
    bottom: f64,
    warnings: Vec<String>,
    has_pads: bool,
    hidden: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Reference {
    Pending,
    Changed,
    Verified,
}

#[derive(Deserialize)]
struct Snapshot {
    allow: bool,
    reference: Reference,
    loading: bool,
    error: String,
    result: Option<Bounds>,
    unit: Distance,
    revision: u64,
}

#[derive(Serialize)]
enum AlignmentCommand {
    Allow,
    Resize(f64),
}

crate::instrument_view!(ModelAlignmentView, Snapshot, AlignmentCommand, render);

fn render(view: &Snapshot, send: Callback<AlignmentCommand>) -> Element {
    let axis = use_signal(|| 0_usize);
    let mut size = use_signal(String::new);
    use_effect(use_reactive((&view.revision, &view.unit), move |_| {
        size.set(String::new());
    }));
    let verified = matches!(view.reference, Reference::Verified);
    if !view.allow {
        return rsx! {
            div {class:"fe-replace",
                button {
                    r#type:"button",
                    disabled:matches!(view.reference,Reference::Pending),
                    onclick:move |_|send.call(AlignmentCommand::Allow),
                    "Preview alignment"
                }
                span {"Read this model reference"}
            }
        };
    }
    if matches!(view.reference, Reference::Changed) {
        return rsx! {p {role:"alert","Check the model reference in KiCad source."}};
    }
    if !view.error.is_empty() {
        return rsx! {p {role:"alert","{view.error}"}};
    }
    let unit = view.unit;
    rsx! {
        section {
            class:"fe-alignment",
            aria_label:"3D alignment",
            if view.loading && verified {p {role:"status","Checking model alignment…"}}
            if let Some(result)=&view.result {
                {controls(result,unit,axis,size,view.loading || !verified,send)}
            }
        }
    }
}

fn controls(
    result: &Bounds,
    unit: Distance,
    mut axis: Signal<usize>,
    mut size: Signal<String>,
    hidden: bool,
    send: Callback<AlignmentCommand>,
) -> Element {
    let current = axis();
    let dimensions = result.size.map(|v| precision(unit.distance(v), 6));
    let [x, y, z] = dimensions;
    let bottom = precision(unit.distance(result.bottom), 6);
    let ratio = size
        .read()
        .parse::<f64>()
        .ok()
        .map(|n| n * unit.factor() / result.size[current])
        .filter(|n| n.is_finite() && *n > 0.0);
    rsx! {
        div {hidden:hidden,
            div {class:"fe-heading",
                strong {"3D alignment"}
                span {if result.has_pads {"Pads at Z = 0"} else {"No pad guides"}}
            }
            div {"data-rsx-slot":"viewport"}
            div {class:"fe-model-size",
                span {"Size {x} × {y} × {z} {unit.label()}"}
                span {"Min Z {bottom} {unit.label()}"}
            }
            div {class:"fe-row fe-resize",
                select {
                    aria_label:"Size axis",
                    value:"{current}",
                    onchange:move |event| {
                        if let Ok(index @ 0..=2) = event.value().parse::<usize>() {
                            axis.set(index);
                            size.set(String::new());
                        }
                    },
                    for (index,label) in ["X","Y","Z"].into_iter().enumerate() {
                        option {
                            value:"{index}",
                            selected:index==current,
                            disabled:result.size[index]==0.0,
                            "{label} size"
                        }
                    }
                }
                input {
                    aria_label:"Target size ({unit.label()})",
                    r#type:"number",
                    step:"any",
                    min:"0",
                    placeholder:"{dimensions[current]}",
                    value:"{size}",
                    oninput:move |event|size.set(event.value()),
                }
                span {"{unit.label()}"}
                button {
                    r#type:"button",
                    disabled:ratio.is_none(),
                    title:"Resize all axes to match the selected extent after rotation",
                    onclick:move |_|if let Some(value) = ratio {send.call(AlignmentCommand::Resize(value));},
                    "Scale uniformly"
                }
            }
            if result.hidden {p {"This model is hidden by default. It is shown here for alignment."}}
            for warning in &result.warnings {p {role:"alert","{warning}"}}
        }
    }
}
