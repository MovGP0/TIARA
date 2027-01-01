use super::count;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(MultisimLive, Snapshot, ReferencesCommand, render);

#[derive(Deserialize)]
struct Pin {
    name: String,
    number: String,
    net: Option<usize>,
}

#[derive(Deserialize)]
struct Part {
    guid: String,
    kind: String,
    reference: String,
    symbol: String,
    parameters: Vec<(String, Option<String>)>,
    pins: Vec<Pin>,
}

#[derive(Deserialize)]
struct Report {
    name: String,
    components: Vec<Part>,
    nets: Vec<String>,
    connectors: Vec<(String, String)>,
}

impl Report {
    fn net_name(&self, index: usize) -> String {
        let name = self
            .nets
            .get(index)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("Unnamed");
        format!("#{} · {name}", index + 1)
    }
}

#[derive(Deserialize)]
struct Snapshot {
    report: Report,
    saved: Option<String>,
    reset: u64,
}

#[derive(Serialize)]
struct ReferencesCommand {
    edits: Vec<(String, String)>,
}

#[derive(Default)]
struct Editor {
    query: String,
    selected: usize,
    net: Option<usize>,
    edits: Vec<(String, String)>,
}

impl Editor {
    fn edited(&self, part: &Part) -> Option<&str> {
        self.edits
            .iter()
            .find(|(id, _)| id == &part.guid)
            .map(|(_, value)| value.as_str())
    }

    fn reference<'a>(&'a self, part: &'a Part) -> &'a str {
        self.edited(part).unwrap_or(&part.reference)
    }

    fn change(&mut self, guid: &str, original: &str, label: String) -> ReferencesCommand {
        if label == original {
            self.edits.retain(|(id, _)| id != guid);
        } else if let Some((_, value)) = self.edits.iter_mut().find(|(id, _)| id == guid) {
            *value = label;
        } else {
            self.edits.push((guid.to_owned(), label));
        }
        ReferencesCommand {
            edits: self.edits.clone(),
        }
    }

    const fn select(&mut self, index: usize) {
        self.selected = index;
        self.net = None;
    }

    fn matches(&self, report: &Report) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        report
            .components
            .iter()
            .enumerate()
            .filter(|(_, part)| {
                query.is_empty()
                    || [
                        part.reference.as_str(),
                        self.reference(part),
                        &part.kind,
                        &part.guid,
                    ]
                    .iter()
                    .any(|text| text.to_lowercase().contains(&query))
            })
            .map(|(index, _)| index)
            .collect()
    }
}

fn render(view: &Snapshot, send: Callback<ReferencesCommand>) -> Element {
    let report = &view.report;
    let mut editor = use_signal(Editor::default);
    use_effect(use_reactive((&view.reset,), move |_| {
        editor.write().edits.clear();
    }));
    let state = editor.read();
    let matches = state.matches(report);
    let first = matches.first().copied();
    let selected = if matches.contains(&state.selected) {
        Some(state.selected)
    } else {
        first
    };
    let status = if let Some(file) = view.saved.as_deref().filter(|file| !file.is_empty()) {
        format!("Saved {file}")
    } else if state.edits.is_empty() {
        "Original references".into()
    } else {
        format!("Edited references · {}", state.edits.len())
    };
    let components = count(report.components.len(), "component");
    let nets = count(report.nets.len(), "net");
    let connectors = count(report.connectors.len(), "connector");
    rsx! {
        div {class:"msjs-summary",
            strong {"{report.name}"}
            span {"{components} · {nets} · {connectors}"}
        }
        p {"Inspect wiring and renumber references in a new file. Your schematic stays open."}
        if !report.connectors.is_empty() {
            details {class:"msjs-warning",
                summary {"Connector wiring is unverified. Copies preserve the original connectors."}
                ul {
                    for (guid,kind) in &report.connectors {
                        li {"{kind} · {guid}"}
                    }
                }
            }
        }
        div {class:"msjs-grid",
            div {class:"msjs-index",
                input {
                    aria_label:"Find component",
                    r#type:"search",
                    placeholder:"Find component",
                    value:"{state.query}",
                    onmounted:move |event|async move {let _=event.set_focus(true).await;},
                    oninput:move |event|editor.write().query=event.value(),
                    onkeydown:move |event|{
                        if event.key()==Key::Enter {
                            event.prevent_default();
                            if let Some(index)=first { editor.write().select(index); }
                        }
                    },
                }
                nav {aria_label:"Multisim components",
                    for &index in &matches {
                        {entry(&report.components[index],index,selected==Some(index),editor)}
                    }
                    if matches.is_empty() {p {"No matching components"}}
                }
            }
            section {aria_label:"Component and network details",
                if let Some(index)=selected {
                    {details(report,&report.components[index],editor,send)}
                }
                {trace(report,editor)}
            }
        }
        div {role:"status","{status}"}
    }
}

fn entry(part: &Part, index: usize, selected: bool, mut editor: Signal<Editor>) -> Element {
    let state = editor.read();
    let edited = state.edited(part);
    let label = edited
        .filter(|text| !text.is_empty())
        .unwrap_or(&part.reference);
    rsx! {
        button {
            key:"{part.guid}",
            r#type:"button",
            aria_pressed:selected,
            onclick:move |_|editor.write().select(index),
            strong {"{label}"}
            " {part.kind}"
            if edited.is_some() {small {" from {part.reference}"}}
        }
    }
}

fn details(
    report: &Report,
    part: &Part,
    mut editor: Signal<Editor>,
    send: Callback<ReferencesCommand>,
) -> Element {
    let guid = part.guid.clone();
    let original = part.reference.clone();
    let state = editor.read();
    let reference = state.reference(part);
    rsx! {
        h3 {"{part.kind}"}
        small {"Symbol {part.symbol} · ID {part.guid}"}
        label {
            "Reference "
            input {
                aria_label:"Reference",
                value:"{reference}",
                spellcheck:"false",
                oninput:move |event|{
                    let command=editor.write().change(&guid,&original,event.value());
                    send.call(command);
                },
            }
        }
        small {"Original {part.reference}. Change the numeric suffix only."}
        if !part.parameters.is_empty() {
            dl {
                for (name,value) in &part.parameters {
                    div {
                        dt {"{name}"}
                        dd {{value.as_deref().unwrap_or("No string value")}}
                    }
                }
            }
        }
        table {
            thead {tr {th {"Terminal"} th {"Symbol pin"} th {"Net"}}}
            tbody {
                for pin in &part.pins {
                    tr {
                        td {"{pin.name}"}
                        td {"{pin.number}"}
                        td {
                            if let Some(net)=pin.net {
                                button {
                                    r#type:"button",
                                    onclick:move |_|editor.write().net=Some(net),
                                    "{report.net_name(net)}"
                                }
                            } else {"Unconnected"}
                        }
                    }
                }
            }
        }
    }
}

fn trace(report: &Report, mut editor: Signal<Editor>) -> Element {
    let state = editor.read();
    let value = state.net.map_or_else(String::new, |net| net.to_string());
    let members = report
        .components
        .iter()
        .enumerate()
        .flat_map(|(index, part)| {
            part.pins
                .iter()
                .filter(|pin| pin.net.is_some() && pin.net == state.net)
                .map(move |pin| (index, part, pin))
        })
        .collect::<Vec<_>>();
    let empty = members.is_empty();
    rsx! {
        label {
            "Trace a net"
            select {
                value,
                onchange:move |event|editor.write().net=event.value().parse().ok(),
                option {value:"","Select a net"}
                for index in 0..report.nets.len() {
                    option {
                        value:"{index}",
                        "{report.net_name(index)}"
                    }
                }
            }
        }
        if state.net.is_some() {
            div {class:"msjs-members",
                for (index,part,pin) in members {
                    button {
                        r#type:"button",
                        onclick:move |_|{
                            let mut draft=editor.write();
                            draft.query.clear();
                            draft.selected=index;
                        },
                        "{state.reference(part)} · {pin.name}"
                    }
                }
                if empty {
                    "No component terminals"
                }
            }
        }
    }
}
