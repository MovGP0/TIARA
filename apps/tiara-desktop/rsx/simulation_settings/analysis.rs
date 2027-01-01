use super::{Editor, focus};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    rows: Vec<Row>,
    draft: ParametersEvent,
    view_all: bool,
    netlist: bool,
    notice: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Real,
    Integer,
    Boolean,
    Choice,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    slot: usize,
    caption: String,
    kind: Kind,
    all_position: usize,
    main_position: Option<usize>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct ParametersEvent {
    values: Vec<String>,
    description: String,
    restore_defaults: bool,
}

crate::instrument_view!(AnalysisParametersDialog, Snapshot, ParametersEvent, render);

fn parameter(row: &Row, index: usize, first: bool, editor: Editor<ParametersEvent>) -> Element {
    let draft = editor.draft.read();
    let value = draft.values.get(index).map_or("", String::as_str);
    let options: &[(&str, &str)] = match row.kind {
        Kind::Boolean => &[("0", "No"), ("1", "Yes")],
        Kind::Choice => &[("1", "0"), ("2", "1"), ("3", "2")],
        Kind::Real | Kind::Integer => &[],
    };
    let change = move |event: FormEvent| editor.change(|next| next.values[index] = event.value());
    rsx! {
        label {
            key:"{row.slot}",
            class:"dialog-field",
            "{row.caption}"
            if options.is_empty() {
                input {
                    value,
                    inputmode:if matches!(row.kind,Kind::Integer) {"numeric"} else {"text"},
                    onmounted:move |event| if first {focus(event);},
                    oninput:change,
                }
            } else {
                select {
                    value,
                    onmounted:move |event| if first {focus(event);},
                    onchange:change,
                    if !options.iter().any(|(code,_)|*code==value) {
                        option {
                            value,
                            selected:true,
                            "{value}"
                        }
                    }
                    for &(code,label) in options {
                        option {
                            value:code,
                            selected:code==value,
                            "{label}"
                        }
                    }
                }
            }
        }
    }
}

fn render(view: &Snapshot, send: Callback<ParametersEvent>) -> Element {
    let editor = Editor::new(&view.draft, send);
    let draft = editor.draft.read();
    let mut rows: Vec<_> = view
        .rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let position = if view.view_all {
                row.all_position
            } else {
                row.main_position?
            };
            Some((position, index, row))
        })
        .collect();
    rows.sort_by_key(|&(position, _, _)| position);
    rsx! {
        if !view.notice.is_empty() {
            small {
                role:"status",
                "{view.notice}"
            }
        }
        if view.netlist {
            small {
                "These are editor settings. Only the first changed SPICE parameter updates an existing .OPTIONS or .TRAN line. Simulation supports TEMP, TNOM, GMIN, ABSTOL, VNTOL, RELTOL, PIVREL, PIVTOL, ITL1, ITL2, ITL4, CHGTOL and TRTOL on .OPTIONS."
            }
        }
        div {
            class:"analysis-parameters-grid",
            for (i,&(_,index,row)) in rows.iter().enumerate() {
                {parameter(row,index,i==0,editor)}
            }
        }
        label {
            class:"analysis-parameters-description",
            "Description"
            textarea {
                rows:3,
                value:"{draft.description}",
                oninput:move |event|editor.change(|next|next.description=event.value()),
            }
        }
    }
}
