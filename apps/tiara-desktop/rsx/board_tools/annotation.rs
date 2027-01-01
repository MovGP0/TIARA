use std::collections::{BTreeMap, BTreeSet};

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use super::{Point, xy};

crate::instrument_view!(BackAnnotation, Board, ReferenceCommand, back);
crate::instrument_view!(ForwardAnnotation, Summary, (), forward);

#[derive(Deserialize)]
struct Board {
    name: String,
    complete: String,
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    reference: String,
    value: String,
    footprint: String,
}

#[derive(PartialEq, Eq, Clone, Serialize)]
struct ReferenceCommand {
    changes: BTreeMap<String, String>,
    problem: &'static str,
    disabled: bool,
}

fn validate(changes: &BTreeMap<String, String>, parts: &[Part]) -> &'static str {
    let targets: BTreeSet<_> = changes
        .values()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    if targets.iter().any(|name| {
        name.len() > 128
            || !name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            || matches!(name.as_str(), "circuit" | "components")
    }) {
        "Use a letter first, then letters, numbers, underscores or hyphens. Circuit and Components are reserved."
    } else if parts
        .iter()
        .any(|p| targets.contains(&p.reference.to_ascii_lowercase()))
    {
        "A reference is already in use. Choose an unused name for each part."
    } else if targets.len() != changes.len() {
        "Two parts have the same new reference."
    } else {
        ""
    }
}

fn back(board: &Board, send: Callback<ReferenceCommand>) -> Element {
    let mut values = use_signal(BTreeMap::<String, String>::new);
    let mut filter = use_signal(String::new);
    let edits = values.read();
    let changes = edits
        .iter()
        .filter(|(old, next)| old != next)
        .map(|(old, next)| (old.clone(), next.clone()))
        .collect();
    let problem = validate(&changes, &board.parts);
    let command = ReferenceCommand {
        disabled: !problem.is_empty() || changes.is_empty(),
        problem,
        changes,
    };
    use_effect(use_reactive((&command,), move |(update,)| {
        send.call(update);
    }));
    let needle = filter.read().trim().to_lowercase();
    let shown: Vec<_> = board
        .parts
        .iter()
        .filter(|p| {
            [&p.reference, &p.value, &p.footprint]
                .into_iter()
                .chain(edits.get(&p.reference))
                .any(|field| field.to_lowercase().contains(&needle))
        })
        .collect();
    rsx! {
        if !board.complete.is_empty() {
            p { role: "status", "{board.complete}" }
            p { "The current board is unchanged. After importing the references, open the new .tiara-pcb file from the updated schematic." }
        } else {
            strong { "{board.name}" }
            p { "Rename parts in a new board copy. Choose an unused .ban filename to create both the reference changes and a matching .tiara-pcb file beside it. Import the .ban before making further schematic edits." }
            input {
                r#type: "search",
                aria_label: "Find component",
                placeholder: "Find reference, value or footprint",
                value: "{filter}",
                onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                oninput: move |event| filter.set(event.value()),
                onkeydown: move |event| if event.key() == Key::Enter { event.prevent_default(); },
            }
            div { class: "pcb-rename-list",
                for part in &shown {
                    {rename(part, values)}
                }
                if shown.is_empty() { p { "No matching components." } }
            }
            section {
                h3 { "Changes" span { "{command.changes.len()}" } }
                ul {
                    for (old, next) in &command.changes {
                        {
                            let name = old.clone();
                            rsx! {
                                li { key: "{old}",
                                    "{old} → {next}"
                                    button {
                                        r#type: "button",
                                        aria_label: "Reset {old}",
                                        onclick: move |_| { values.write().remove(&name); },
                                        "Reset"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn rename(part: &Part, mut edits: Signal<BTreeMap<String, String>>) -> Element {
    let reference = part.reference.clone();
    let values = edits.read();
    let value = values.get(&reference).unwrap_or(&part.reference);
    rsx! {
        label { key: "{part.reference}",
            b { "{part.reference}" }
            span { "{part.value}" small { "{part.footprint}" } }
            input {
                aria_label: "New reference for {part.reference}",
                value: "{value}",
                maxlength: "128",
                oninput: move |event| { edits.write().insert(reference.clone(), event.value()); },
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    name: String,
    added: Vec<String>,
    removed: Vec<String>,
    footprints: Vec<Change>,
    values: Vec<Change>,
    pads: Vec<Connection>,
    renamed_nets: Vec<Rename>,
    removed_tracks: Vec<usize>,
    removed_rules: Vec<String>,
    removed_copper: Vec<Copper>,
}

#[derive(Deserialize)]
struct Change {
    reference: String,
    before: String,
    after: String,
}

#[derive(Deserialize)]
struct Connection {
    reference: String,
    number: String,
    before: Option<String>,
    after: Option<String>,
}

#[derive(Deserialize)]
struct Rename {
    before: String,
    after: String,
}

#[derive(Deserialize)]
struct Copper {
    net: String,
    layer: String,
    width: f64,
    start: Point,
    end: Point,
}

fn removed(summary: &Summary) -> String {
    let items = [
        (summary.removed.len(), "component"),
        (summary.removed_tracks.len(), "track"),
        (summary.removed_rules.len(), "net rule"),
    ]
    .into_iter()
    .filter(|(count, _)| *count != 0)
    .map(|(count, noun)| format!("{count} {noun}{}", if count == 1 { "" } else { "s" }))
    .collect::<Vec<_>>();
    match items.as_slice() {
        [first, second] => format!("{first} and {second}"),
        [first, second, third] => format!("{first}, {second}, and {third}"),
        _ => items.join(""),
    }
}

fn rows(title: &str, entries: &[Element]) -> Element {
    rsx! {
        if !entries.is_empty() {
            section {
                h3 { "{title}" span { "{entries.len()}" } }
                ul {
                    for row in entries { li { {row.clone()} } }
                }
            }
        }
    }
}

fn plain(title: &str, entries: &[String]) -> Element {
    let items: Vec<_> = entries.iter().map(|entry| rsx! { "{entry}" }).collect();
    rows(title, &items)
}

fn forward(summary: &Summary, _: Callback<()>) -> Element {
    let warning = removed(summary);
    let copper: Vec<_> = summary
        .removed_copper
        .iter()
        .zip(&summary.removed_tracks)
        .map(|(track, index)| {
            rsx! {
                b { "#{index + 1} · {track.net}" }
                " {track.layer} · {track.width} mm · {xy(track.start)} → {xy(track.end)}"
            }
        })
        .collect();
    let footprints: Vec<_> = summary
        .footprints
        .iter()
        .map(|item| {
            rsx! {
                b { "{item.reference}" }
                " {item.before}"
                if item.before == item.after { " · changed pad set" } else { " → {item.after}" }
            }
        })
        .collect();
    let values: Vec<_> = summary
        .values
        .iter()
        .map(|item| {
            rsx! {
                b { "{item.reference}" }
                " {item.before} → {item.after}"
            }
        })
        .collect();
    let nets: Vec<_> = summary
        .renamed_nets
        .iter()
        .map(|item| {
            rsx! {
                "{item.before} → {item.after}"
            }
        })
        .collect();
    let pads: Vec<_> = summary
        .pads
        .iter()
        .map(|item| {
            let before = item.before.as_deref().unwrap_or("Unconnected");
            let after = item.after.as_deref().unwrap_or("Unconnected");
            rsx! {
                b { "{item.reference}.{item.number}" }
                " {before} → {after}"
            }
        })
        .collect();
    rsx! {
        strong { "{summary.name}" }
        p { "Review the changes from the active schematic. Save the updated board under a new name to keep the original." }
        if !warning.is_empty() {
            p { class: "pcb-sync-warning",
                "The updated copy removes {warning}. Review the affected nets before routing."
            }
        }
        {rows("Tracks to remove", &copper)}
        {plain("Net rules to remove", &summary.removed_rules)}
        {plain("Components to remove", &summary.removed)}
        {plain("New components to place", &summary.added)}
        {rows("Footprints to replace", &footprints)}
        {rows("Values", &values)}
        {rows("Renamed nets", &nets)}
        {rows("Pad connections", &pads)}
    }
}
