use super::Pin;
use dioxus::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
struct Snapshot {
    bonds: Option<Vec<Vec<String>>>,
    pins: Vec<Pin>,
}

crate::instrument_view!(PadBonds, Snapshot, (), render);

fn render(view: &Snapshot, _: Callback<()>) -> Element {
    let names: HashMap<_, _> = view
        .pins
        .iter()
        .map(|p| (&p.number, p.name.as_str()))
        .collect();
    let groups: Vec<_> = view
        .bonds
        .iter()
        .flatten()
        .filter_map(|group| {
            let labels = group
                .iter()
                .map(|number| {
                    let name = *names.get(number)?;
                    Some(if matches!(name, "" | "~") {
                        number.clone()
                    } else {
                        format!("{number} ({name})")
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(labels.join(" ↔ "))
        })
        .collect();
    if groups.is_empty() {
        return rsx! {};
    }
    rsx! {
        div {
            class: "pad-bonds",
            role: "group",
            aria_label: "Internal connections",
            strong { "Internally connected pads" }
            ul { for group in groups { li { "{group}" } } }
            small { "Wiring any pad in a group connects the entire group to that net." }
        }
    }
}
