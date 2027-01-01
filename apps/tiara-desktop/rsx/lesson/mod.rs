use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

pub const UNITS: [&str; 7] = ["V", "A", "Ohm", "W", "Hz", "F", "H"];

crate::instrument_view!(StudentInterpreter, Program, ProgramCommand, render);

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Dc,
    Ac,
}

#[derive(Deserialize)]
struct Program {
    kind: Kind,
    source: String,
    id: String,
}

#[derive(Serialize)]
#[serde(tag = "type", content = "source")]
enum ProgramCommand {
    EditCommand(String),
    RunCommand(String),
}

fn icon(path_data: &'static str) -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            "aria-hidden": "true",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.65",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: path_data }
        }
    }
}

fn render(program: &Program, send: Callback<ProgramCommand>) -> Element {
    let mut expanded = use_signal(|| !program.source.is_empty());
    let mut source = use_signal(|| program.source.clone());
    let id = &program.id;
    let (suffix, example) = match program.kind {
        Kind::Dc => ("", "v := 2 * 3\nResult(v [V])"),
        Kind::Ac => ("2", "peak := 6 / 2\nResult2(peak [V], 45 [deg])"),
    };
    let run = move || {
        if !source.read().trim().is_empty() {
            send.call(ProgramCommand::RunCommand(source.read().clone()));
        }
    };
    rsx! {
        section { class: "student-interpreter",
            button {
                aria_controls: "{id}",
                aria_expanded: "{expanded}",
                onclick: move |_| expanded.toggle(),
                {icon("M7 5H3v14h4 M17 5h4v14h-4 M8 12l3 3 5-6")}
                "Interpreter"
                span { class: "toolbar-spacer" }
                {icon("M8 5l7 7-7 7")}
            }
            div {
                id: "{id}",
                hidden: !expanded(),
                if expanded() {
                    textarea {
                        aria_label: "Interpreter program",
                        aria_describedby: "{id}-help",
                        rows: "6",
                        placeholder: example,
                        value: "{source}",
                        spellcheck: "false",
                        "autocorrect": "off",
                        "autocapitalize": "off",
                        onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                        oninput: move |event| {
                            source.set(event.value());
                            send.call(ProgramCommand::EditCommand(event.value()));
                        },
                        onkeydown: move |event| {
                            if event.key() == Key::Enter && !event.is_composing()
                                && event.modifiers().intersects(Modifiers::CONTROL | Modifiers::META)
                            {
                                event.prevent_default();
                                if !event.is_auto_repeating() { run(); }
                            }
                        },
                    }
                    small {
                        id: "{id}-help",
                        code { "Result{suffix}" }
                        " fills the fields above for review. "
                        code { "Submit{suffix}" }
                        " submits immediately."
                        if matches!(program.kind, Kind::Ac) { " Use [deg] or [rad] for phase." }
                    }
                    button {
                        r#type: "button",
                        "aria-keyshortcuts": "Control+Enter Meta+Enter",
                        disabled: source.read().trim().is_empty(),
                        onclick: move |_| run(),
                        {icon("M7 3l14 9-14 9z")}
                        "Run program"
                        span { class: "toolbar-spacer" }
                        kbd { "Ctrl+Enter" }
                    }
                }
            }
        }
    }
}
