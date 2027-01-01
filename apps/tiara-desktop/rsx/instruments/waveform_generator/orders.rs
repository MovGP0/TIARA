use super::{choice, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    selection: String,
    orders: Vec<(bool, String)>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    Selection(String),
    Enable(usize, bool),
}

crate::instrument_view!(WaveformOrders, Snapshot, Command, render);

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    rsx! {
        div { class:"gen-section",
            div { class:"gen-harmonics",
                {choice("Harmonic selection",&v.selection,&[("even","Even"),("odd","Odd"),("all","All"),("custom","Custom")],false,send,Command::Selection)}
                small { "Amplitude and levels above set the fundamental. The highest active harmonic is limited to 25 MHz." }
            }
            div { class:"gen-order gen-order-head", span { "Order" } span { "Frequency" } span { "Vpp" } span { "Phase" } }
            for (i,(active,frequency)) in v.orders.iter().enumerate() {
                div { class:"gen-order","data-active":active.to_string(),
                    label {
                        input { r#type:"checkbox", checked:*active,disabled:v.selection!="custom",aria_label:"H{i+2} enabled",
                            onchange:move |event| send.call(Command::Enable(i,event.checked())) }
                        "H{i+2}"
                    }
                    span { "{frequency}" }
                    {slot(&format!("order{i}"))}
                }
            }
        }
    }
}
