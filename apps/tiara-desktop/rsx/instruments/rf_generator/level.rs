use super::{choice, key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    unit: String,
    enabled: bool,
    blocked: bool,
    error: String,
    offset: usize,
    count: usize,
    rows: Vec<(String, f64)>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    File(super::FileCommand),
    Unit(String),
    Flatness,
    Previous,
    Next,
    Clear,
}

crate::instrument_view!(RfLevel, Snapshot, Command, render);

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let count = v.count;
    let units = &[
        ("dbm", "dBm"),
        ("dbmv", "dBmV"),
        ("dbuv", "dBµV"),
        ("volts", "Volts RMS"),
        ("watts", "Watts"),
    ];
    rsx! {
        {slot("level")}
        section { class: "rf-group", aria_label: "RF level", flex_basis: "100%", min_width: "0",
            div { class: "bench-keys",
                {choice("Level unit", &v.unit, units, v.blocked, send, Command::Unit)}
                {super::file_picker("flatness",v.blocked,send,Command::File)}
                {key("Flatness", v.blocked || count == 0, Some(v.enabled), send, Command::Flatness)}
            }
            if !v.error.is_empty() { span { role: "alert", "{v.error}" } }
            if count == 0 {
                small { "Load frequency and correction pairs (Hz, dB) or a numbered RIGOL list." }
            } else {
                table { aria_label: "Flatness list",
                    thead { tr { th { "Point" } th { "Frequency" } th { "Correction" } } }
                    tbody {
                        for (i,(frequency, correction)) in v.rows.iter().enumerate() {
                            tr {
                                td { "{v.offset + i + 1}" }
                                td { "{frequency}" }
                                td { if *correction > 0.0 { "+" } "{correction} dB" }
                            }
                        }
                    }
                }
                if count > 6 {
                    div { class: "bench-keys",
                        {key("Previous points", v.offset == 0, None, send, Command::Previous)}
                        small { "{count} points" }
                        {key("Next points", v.offset + v.rows.len() >= count, None, send, Command::Next)}
                    }
                }
                div { class: "bench-keys",
                    small { if v.enabled { "UF on · Output corrected. Display stays nominal." } else { "UF off · List loaded." } }
                    {key("Clear list", v.blocked, None, send, Command::Clear)}
                }
            }
        }
    }
}
