use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    report: Report,
    busy: bool,
    help_available: bool,
    error: String,
    title: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    session: String,
    summary: String,
    rows: Vec<Row>,
    options: Options,
    has_issues: bool,
}
#[derive(Deserialize)]
struct Row {
    message: String,
    kind: String,
    ids: Vec<usize>,
}
#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct Options {
    automatic: bool,
    show_warnings: bool,
    recurse: bool,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum RulesCommand {
    Select { index: usize },
    Options { options: Options },
    Close,
    Recheck,
    Help,
    Focus,
}
crate::instrument_view!(ElectricalRulesWindow, Snapshot, RulesCommand, render);

fn render(state: &Snapshot, send: Callback<RulesCommand>) -> Element {
    let report = &state.report;
    let busy = state.busy;
    let mut selected = use_signal(|| None::<(String, usize)>);
    let initial = use_hook(|| report.session.clone());
    let first = report.rows.iter().position(|row| !row.ids.is_empty());
    rsx! {
        header {
            class:"rules-window-heading",
            tabindex:"0",
            aria_label:"Move Electric Rules Check",
            h2 {
                id:"{state.title}",
                "Electric Rules Check"
            }
            button {
                r#type:"button",
                aria_label:"Close Electric Rules Check",
                disabled:busy,
                onclick:move |_|send.call(RulesCommand::Close),
                "×"
            }
        }
        p {
            class:"rules-summary",
            role:"status",
            "{report.summary}"
        }
        ol {
            class:"rules-results",
            aria_label:"Electrical rules results",
            for (index,row) in report.rows.iter().enumerate() {
                {
                    let session=report.session.clone();
                    let pressed=selected.read().as_ref().is_some_and(|(key,i)|*key==session&&*i==index);
                    let focus=!busy && initial==session && first==Some(index);
                    rsx!{
                        li {
                            key:"{session}:{index}",
                            "data-rule-kind":"{row.kind}",
                            button {
                                r#type:"button",
                                "data-erc-result":"",
                                disabled:busy||row.ids.is_empty(),
                                aria_pressed:"{pressed}",
                                onmounted:move |event|async move {if focus {let _=event.set_focus(true).await;}},
                                onclick:move |_| {
                                    selected.set(Some((session.clone(),index)));
                                    send.call(RulesCommand::Select{index});
                                },
                                ondoubleclick:move |_|send.call(RulesCommand::Focus),
                                "{row.message}"
                            }
                        }
                    }
                }
            }
        }
        if report.has_issues {
            p {
                class:"rules-instruction",
                "Click an error or warning to highlight its schematic targets."
            }
        }
        {options(state,send)}
        if !state.error.is_empty() {
            p {
                class:"dialog-error",
                role:"alert",
                "{state.error}"
            }
        }
        {footer(state,send)}
    }
}

fn footer(state: &Snapshot, send: Callback<RulesCommand>) -> Element {
    let busy = state.busy;
    rsx! {
        footer {
            button {
                r#type:"button",
                disabled:busy,
                onclick:move |_|send.call(RulesCommand::Recheck),
                "Re-check"
            }
            button {
                r#type:"button",
                disabled:busy||!state.help_available,
                onclick:move |_|send.call(RulesCommand::Help),
                "Help"
            }
            button {
                r#type:"button",
                disabled:busy,
                onclick:move |_|send.call(RulesCommand::Focus),
                "Focus schematic"
            }
            span {class:"toolbar-spacer"}
            button {
                r#type:"button",
                disabled:busy,
                onclick:move |_|send.call(RulesCommand::Close),
                "Close"
            }
        }
    }
}

fn options(state: &Snapshot, send: Callback<RulesCommand>) -> Element {
    let options = state.report.options;
    rsx! {
        fieldset {
            disabled:state.busy,
            class:"rules-options",
            label {
                input {
                    r#type:"checkbox",
                    checked:options.automatic,
                    onchange:move |event|send.call(RulesCommand::Options{options:Options{automatic:event.checked(),..options}}),
                }
                "Automatic ERC"
            }
            label {
                input {
                    r#type:"checkbox",
                    checked:options.show_warnings,
                    disabled:!options.automatic,
                    onchange:move |event|send.call(RulesCommand::Options{options:Options{show_warnings:event.checked(),..options}}),
                }
                "Show on Warnings"
            }
            label {
                input {
                    r#type:"checkbox",
                    checked:options.recurse,
                    onchange:move |event|send.call(RulesCommand::Options{options:Options{recurse:event.checked(),..options}}),
                }
                "Multi-level ERC"
            }
        }
    }
}
