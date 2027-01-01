use super::{Part, TraceCommand};
use dioxus::prelude::*;
use serde::Deserialize;

crate::instrument_view!(ProteusGateTables, Snapshot, TraceCommand, render);

#[derive(Deserialize)]
struct Gate {
    device: usize,
    nets: [usize; 3],
    inputs: [bool; 2],
    probe: bool,
    table: [bool; 4],
}

#[derive(Deserialize)]
struct Snapshot {
    gates: Vec<Gate>,
    devices: Vec<Part>,
}

fn render(view: &Snapshot, send: Callback<TraceCommand>) -> Element {
    let count = view.gates.len();
    rsx! {
        details {
            open:true,
            class:"proteus-table",
            summary {"Gate truth tables ({count})"}
            table {aria_label:"Gate truth tables",
                caption {"Each button shows the net number and its logic level. Select a net to trace its connections."}
                thead {tr {
                    for label in ["Gate","D0","D1","Q","Saved probe","00","01","10","11"] {
                        th {scope:"col","{label}"}
                    }
                }}
                tbody {
                    for gate in &view.gates {
                        {row(gate,&view.devices[gate.device],send)}
                    }
                }
            }
        }
    }
}

fn row(gate: &Gate, part: &Part, send: Callback<TraceCommand>) -> Element {
    let reference = if part.reference.is_empty() {
        format!("Device {}", gate.device + 1)
    } else {
        part.reference.clone()
    };
    let [a, b] = gate.inputs;
    let vector = 2 * usize::from(a) + usize::from(b);
    let q = gate.table[vector];
    let pins = ["D0", "D1", "Q"].into_iter().zip(gate.nets).zip([a, b, q]);
    rsx! {
        tr {
            th {scope:"row","{reference} · {part.device}"}
            for ((pin,net),value) in pins {
                td {
                    button {
                        r#type:"button",
                        aria_label:"Trace {reference} {pin} net {net+1}",
                        onclick:move |_|send.call(TraceCommand{net}),
                        "#{net+1} · {u8::from(value)}"
                    }
                }
            }
            td {
                em {"{u8::from(gate.probe)}"}
                if gate.probe!=q {span {class:"proteus-gap","Saved probe differs from Q {u8::from(q)}"}}
            }
            for (index,value) in gate.table.into_iter().enumerate() {
                if index==vector {
                    td {aria_current:"true",strong {"{u8::from(value)}"}}
                } else {td {"{u8::from(value)}"}}
            }
        }
    }
}
