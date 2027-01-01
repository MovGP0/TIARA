use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

crate::instrument_view!(SystemVerilogDialog, Bench, Command, render);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Draft {
    source: String,
    top: String,
    end_time: String,
    dirty: bool,
}

#[derive(Deserialize)]
struct Bench {
    draft: Draft,
    label: String,
    replacing: bool,
    notice: String,
    report: Option<String>,
    success: bool,
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The adapter uses explicit command tags"
)]
enum Command {
    LoadCommand,
    SaveCommand,
    ResetCommand,
    KeepCommand,
    ReplaceCommand,
    TopCommand { value: String },
    EndTimeCommand { value: String },
    JumpCommand { line: usize, column: usize },
}

fn toolbar(bench: &Bench, send: Callback<Command>) -> Element {
    let draft = &bench.draft;
    rsx! {
        div {
            class: "sv-tools",
            button {
                r#type: "button",
                disabled: bench.replacing,
                onclick: move |_| send.call(Command::LoadCommand),
                "Load .sv…"
            }
            button {
                r#type: "button",
                disabled: bench.replacing,
                title: "Save source as .sv (Ctrl+S)",
                onclick: move |_| send.call(Command::SaveCommand),
                "Save as…"
            }
            button {
                r#type: "button",
                disabled: bench.replacing,
                onclick: move |_| send.call(Command::ResetCommand),
                "Reset to example"
            }
            span { class: "toolbar-spacer" }
            label {
                "Top module"
                input {
                    value: "{draft.top}",
                    spellcheck: "false",
                    placeholder: "Automatic",
                    oninput: move |event| send.call(Command::TopCommand { value: event.value() }),
                }
            }
            label {
                "End time [s]"
                input {
                    value: "{draft.end_time}",
                    spellcheck: "false",
                    maxlength: "256",
                    aria_invalid: draft.end_time.trim().is_empty().to_string(),
                    oninput: move |event| send.call(Command::EndTimeCommand { value: event.value() }),
                }
            }
        }
        if bench.replacing {
            div {
                role: "alert",
                class: "sv-confirm",
                "Replace the unsaved source?"
                button {
                    r#type: "button",
                    onclick: move |_| send.call(Command::KeepCommand),
                    "Keep editing"
                }
                button {
                    r#type: "button",
                    onclick: move |_| send.call(Command::ReplaceCommand),
                    "Replace source"
                }
            }
        }
    }
}

fn line_numbers(source: &str) -> String {
    let mut numbers = String::from("1");
    let mut line = 1_usize;
    let mut previous_cr = false;
    for byte in source.bytes() {
        if byte == b'\r' || (byte == b'\n' && !previous_cr) {
            line += 1;
            let _ = write!(numbers, "\n{line}");
        }
        previous_cr = byte == b'\r';
    }
    numbers
}

fn diagnostics(report: &str) -> Vec<(usize, usize)> {
    let mut locations = Vec::new();
    for fragment in report
        .to_ascii_lowercase()
        .split("systemverilog line ")
        .skip(1)
    {
        let Some((line, rest)) = fragment.split_once(", column ") else {
            continue;
        };
        let Some((column, _)) = rest.split_once(':') else {
            continue;
        };
        if let (Ok(line), Ok(column)) = (line.parse(), column.parse())
            && !locations.contains(&(line, column))
        {
            locations.push((line, column));
        }
    }
    locations
}

fn report(bench: &Bench, send: Callback<Command>) -> Element {
    rsx! {
        div {
            div {
                class: "sv-heading",
                "Run report"
            }
            section {
                class: "sv-report",
                aria_label: "Run report",
                aria_live: "polite",
                if let Some(text) = &bench.report {
                    pre {
                        role: if bench.success { "status" } else { "alert" },
                        "{text}"
                    }
                    for (line, column) in diagnostics(text) {
                        button {
                            key: "{line}-{column}",
                            r#type: "button",
                            onclick: move |_| send.call(Command::JumpCommand { line, column }),
                            "Go to line {line}, column {column}"
                        }
                    }
                } else if bench.draft.source.trim().is_empty() {
                    p { "Enter SystemVerilog source." }
                } else if bench.draft.end_time.trim().is_empty() {
                    p { "Enter an end time." }
                } else {
                    p { "Run the bench to see $display output and assertion results." }
                }
            }
        }
    }
}

fn render(bench: &Bench, send: Callback<Command>) -> Element {
    let notice = if bench.draft.dirty {
        "Unsaved edits"
    } else {
        &bench.notice
    };
    let numbers = line_numbers(&bench.draft.source);
    rsx! {
        {toolbar(bench, send)}
        div {
            class: "sv-workspace",
            div {
                div {
                    class: "sv-heading",
                    label {
                        r#for: "{bench.label}",
                        "SystemVerilog source"
                    }
                    span { "{notice}" }
                }
                div {
                    class: "sv-code",
                    div {
                        class: "sv-lines",
                        "aria-hidden": "true",
                        pre { "{numbers}" }
                    }
                    div { "data-rsx-slot": "source" }
                }
            }
            {report(bench, send)}
        }
        p {
            class: "sv-hint",
            "Press F5 to run. Close keeps the source in this window. Save as a .sv file to keep it after exit."
        }
    }
}
