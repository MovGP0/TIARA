mod chooser;
mod picker;

use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Mapping {
    number: String,
    #[serde(default)]
    indices: Vec<usize>,
    #[serde(default)]
    reserved: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PadCheck {
    pin_numbers: usize,
    copper_numbers: usize,
    unnumbered_pins: usize,
    unnumbered_copper: usize,
    external_pins: Option<Vec<String>>,
    external_pin_error: Option<String>,
    mapping: Option<Vec<Mapping>>,
    missing: Vec<String>,
    extra: Vec<String>,
    ambiguous: Vec<String>,
    non_copper: Vec<String>,
}

#[derive(Deserialize)]
struct Comparison {
    library: String,
    name: String,
    record: Option<u64>,
    check: PadCheck,
    note: Option<String>,
}

#[derive(Serialize)]
enum ResultCommand {}

crate::instrument_view!(FootprintResultView, Comparison, ResultCommand, result);

fn numbers(label: &str, values: &[String]) -> Element {
    numbers_text(label, values.len(), &values.join(", "))
}

fn numbers_text(label: &str, count: usize, text: &str) -> Element {
    rsx! {
        if count > 16 {
            details {
                summary {"{label} ({count})"}
                "{text}"
            }
        } else if count > 0 {div {"{label} · {text}"}}
    }
}

fn result(view: &Comparison, _: Callback<ResultCommand>) -> Element {
    comparison(view)
}

fn comparison(view: &Comparison) -> Element {
    let check = &view.check;
    let mapping = check.mapping.as_deref().unwrap_or_default();
    let external = check.external_pins.as_deref().unwrap_or_default();
    let reserved: Vec<_> = mapping
        .iter()
        .filter(|p| p.reserved)
        .map(|p| p.number.as_str())
        .collect();
    let repeated: Vec<_> = mapping
        .iter()
        .filter(|p| p.indices.len() > 1)
        .map(|p| p.number.as_str())
        .collect();
    rsx! {
        div {
            role:"status",
            class:"pad-result",
            "data-match":check.mapping.is_some().to_string(),
            strong {
                if check.mapping.is_none() {"No complete pin mapping"}
                else if external.is_empty() {"Pin and pad numbers match"}
                else {"PCB pin and pad numbers match"}
            }
            div {
                "{view.library}:{view.name}"
                if let Some(record)=view.record {" · #{record}"}
            }
            small {"Whole package · {check.pin_numbers} pin numbers · {check.copper_numbers} copper pad numbers"}
            if let Some(note)=&view.note {div {role:"note","{note}"}}
            if check.pin_numbers==0 {div {"No numbered pins to compare"}}
            if let Some(error)=check.external_pin_error.as_ref().filter(|e|!e.is_empty()) {div {"{error}"}}
            {numbers("Wire separately off the PCB",external)}
            {numbers("Missing pads",&check.missing)}
            {numbers("Extra pads",&check.extra)}
            {numbers("Ambiguous pins",&check.ambiguous)}
            {numbers_text("Reserved no-connects",reserved.len(),&reserved.join(", "))}
            {numbers_text("Multiple pads per number",repeated.len(),&repeated.join(", "))}
            {numbers("Ignored mechanical or non-copper pads",&check.non_copper)}
            if check.unnumbered_pins>0 {div {"Unnumbered pins · {check.unnumbered_pins}"}}
            if check.unnumbered_copper>0 {div {"Ignored unnumbered copper pads · {check.unnumbered_copper}"}}
            if check.mapping.is_some() {small {"Verify pin functions, orientation and mechanical fit separately."}}
        }
    }
}

#[derive(Deserialize)]
struct CheckSnapshot {
    linked: Option<u64>,
    candidate: Option<u64>,
    result: Option<Comparison>,
    issue: Option<String>,
    busy: bool,
    error: String,
}

#[derive(Serialize)]
enum ComparisonCommand {
    OpenCommand(u64),
    ClearCommand,
}

crate::instrument_view!(FootprintCheckView, CheckSnapshot, ComparisonCommand, check);

fn open_footprint(event: &MouseEvent, id: u64, send: Callback<ComparisonCommand>) {
    // Opening the part may unmount this slot before its click reaches the
    // slot boundary. Keep the parent library's event IDs out of this click.
    event.stop_propagation();
    event.as_web_event().stop_propagation();
    send.call(ComparisonCommand::OpenCommand(id));
}

fn check(view: &CheckSnapshot, send: Callback<ComparisonCommand>) -> Element {
    let mut opened = use_signal(|| false);
    let picking = opened();
    rsx! {
        div {class:"footprint-check",
            if !view.error.is_empty() {div {role:"alert","{view.error}"}}
            if view.busy {small {"Comparing footprint…"}}
            else {
                if view.candidate.is_some() {small {"Comparison only · The symbol’s footprint is unchanged."}}
                if let Some(result)=&view.result {{comparison(result)}}
                else if let Some(issue)=view.issue.as_ref().filter(|s|!s.is_empty()) {p {"{issue}"}}
                div {class:"pad-actions",
                    if let Some(id)=view.candidate {
                        button {
                            r#type:"button",
                            onclick:move |event| open_footprint(&event, id, send),
                            "View candidate"
                        }
                        button {
                            r#type:"button",
                            onclick:move |_|send.call(ComparisonCommand::ClearCommand),
                            "Clear comparison"
                        }
                    } else if let Some(id)=view.linked {
                        button {
                            r#type:"button",
                            onclick:move |event| open_footprint(&event, id, send),
                            "View linked footprint"
                        }
                    }
                    button {
                        r#type:"button",
                        aria_expanded:picking.to_string(),
                        onclick:move |_|opened.set(!picking),
                        if picking {"Cancel search"} else {"Compare footprint…"}
                    }
                }
                if picking {div {"data-rsx-slot":"picker"}}
            }
        }
    }
}
