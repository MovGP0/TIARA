//! Shared grading records and the report shown after a lesson.
mod supervisor;
mod table;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsValue;

use table::{Grade, grade_table};

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Exam,
    Training,
}

impl Mode {
    const fn label(&self) -> &'static str {
        match self {
            Self::Exam => "Examination",
            Self::Training => "Training",
        }
    }
}

#[derive(Deserialize)]
struct Report {
    title: String,
    student: String,
    mode: Mode,
    earned: f64,
    possible: f64,
    tasks: Vec<Grade>,
}

impl Report {
    fn submitted(&self) -> usize {
        self.tasks
            .iter()
            .filter(|task| task.answer.is_some())
            .count()
    }
}

thread_local! {
    static POINTS: js_sys::Function = {
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"maximumFractionDigits".into(), &2.into());
        js_sys::Intl::NumberFormat::new(&js_sys::Array::new(), &options).format()
    };
}

fn points(value: f64) -> String {
    POINTS.with(|format| {
        format
            .call1(&JsValue::UNDEFINED, &value.into())
            .ok()
            .and_then(|result| result.as_string())
            .unwrap_or_else(|| value.to_string())
    })
}

fn duration(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    report: Report,
    elapsed: u64,
    class_size: usize,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum ReportCommand {
    Review { code: String },
    Roster,
    Back,
}

#[derive(Deserialize)]
struct Unlock {}

crate::instrument_view!(LessonUnlock, Unlock, ReportCommand, unlock);
crate::instrument_view!(LessonResults, Summary, ReportCommand, results);

fn unlock(_: &Unlock, send: Callback<ReportCommand>) -> Element {
    let mut code = use_signal(String::new);
    rsx! {
        form {
            autocomplete: "off",
            onsubmit: move |event| {
                event.prevent_default();
                let password = std::mem::take(&mut *code.write());
                send.call(ReportCommand::Review { code: password });
            },
            header { h2 { "Session finished" } }
            div {
                class: "lesson-pad lesson-access",
                h3 { "Return this computer to your supervisor" }
                p {
                    class: "lesson-muted",
                    "This session is local. Review the report before closing TIARA or the results will be lost."
                }
                label {
                    "Supervisor code"
                    input {
                        r#type: "password",
                        autocomplete: "off",
                        required: true,
                        maxlength: "64",
                        "data-lesson-focus": "",
                        value: "{code}",
                        onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                        oninput: move |event| code.set(event.value()),
                    }
                }
                button {
                    class: "primary",
                    disabled: code.read().is_empty(),
                    span { "data-rsx-slot": "locked" }
                    "Review results"
                }
            }
        }
    }
}

fn results(summary: &Summary, send: Callback<ReportCommand>) -> Element {
    let report = &summary.report;
    let count = report.tasks.len();
    let submitted = report.submitted();
    let earned = points(report.earned);
    let elapsed = duration(summary.elapsed);
    rsx! {
        header {
            h2 { "Supervisor report · {report.title}" }
            strong { {report.mode.label()} }
        }
        div {
            class: "lesson-pad",
            div {
                class: "lesson-row",
                h3 { "{report.student}" }
                span { class: "toolbar-spacer" }
                span { "{submitted} of {count} submitted" }
                span {
                    class: "lesson-muted",
                    "· {elapsed}"
                }
                strong {
                    class: "lesson-score",
                    "{earned} / {report.possible} points"
                }
            }
            {grade_table(report)}
        }
        footer {
            small { "Export results from the class overview before ending the class." }
            span { class: "toolbar-spacer" }
            button {
                class: "primary",
                "data-lesson-focus": "",
                onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                onclick: move |_| send.call(ReportCommand::Roster),
                "Class overview"
            }
            if summary.class_size == 1 {
                button {
                    onclick: move |_| send.call(ReportCommand::Back),
                    "Back to task set"
                }
            }
        }
    }
}
