use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    bonds: Vec<Vec<(u64, String)>>,
    instance: Option<u64>,
}

#[derive(Serialize)]
enum PackageCommand {}

crate::instrument_view!(PackagePadsView, Snapshot, PackageCommand, render);

fn render(view: &Snapshot, _: Callback<PackageCommand>) -> Element {
    let instance = view.instance.filter(|&number| number != 0);
    rsx! {
        div {
            class:"pad-bonds",
            role:"group",
            aria_label:"Package connections",
            if let Some(number)=instance {strong {"Package #{number}"}}
            if view.bonds.is_empty() {
                strong {"Separate pads in one package"}
                small {"These units share a footprint. Their pads stay electrically separate."}
            } else {
                if instance.is_none() {strong {"Shared package pads"}}
                ul {
                    for group in &view.bonds {
                        li {{group.iter().map(|(unit,number)|format!("Unit {unit} pad {number}")).collect::<Vec<_>>().join(" ↔ ")}}
                    }
                }
                small {"Only placed units of the same package share these connections."}
            }
        }
    }
}
