use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Stage {
    Author,
    Student,
    Finished,
    Report,
    Supervisor,
}

#[derive(Deserialize)]
struct Snapshot {
    stage: Option<Stage>,
    busy: bool,
    setup: bool,
    title: String,
    error: String,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Training,
    Exam,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum SessionCommand {
    Cancel,
    Start {
        mode: Mode,
        student: String,
        code: String,
    },
}

crate::instrument_view!(Lessons, Snapshot, SessionCommand, render);

fn render(state: &Snapshot, send: Callback<SessionCommand>) -> Element {
    rsx! {
        fieldset {
            disabled:state.busy,
            if state.stage.is_none() {
                header {
                    h2 {if state.busy {"Opening task sets…"}else{"Task sets"}}
                    button {
                        onclick:move |_|send.call(SessionCommand::Cancel),
                        "Close"
                    }
                }
            }
            if state.stage==Some(Stage::Author) {
                div {
                    hidden:state.setup,
                    div {"data-rsx-slot":"author"}
                }
            }
            if state.setup {
                Setup {
                    title:state.title.clone(),
                    send,
                }
            }
            if state.stage==Some(Stage::Student) {div {"data-rsx-slot":"student"}}
            if state.stage==Some(Stage::Supervisor) {div {"data-rsx-slot":"supervisor"}}
            if state.stage==Some(Stage::Finished) {div {"data-rsx-slot":"unlock"}}
            if state.stage==Some(Stage::Report) {div {"data-rsx-slot":"results"}}
        }
        if !state.error.is_empty() {
            p {
                class:"dialog-error",
                role:"alert",
                "{state.error}"
            }
        }
    }
}

#[component]
fn Setup(title: String, send: Callback<SessionCommand>) -> Element {
    let mut name = use_signal(String::new);
    let mut code = use_signal(String::new);
    let mut mode = use_signal(|| Mode::Training);
    let student = name.read().trim().to_owned();
    let exam = mode() == Mode::Exam;
    let valid = !student.is_empty()
        && (4..=64).contains(&code.read().chars().count())
        && !code.read().contains(char::is_whitespace);
    rsx! {
        form {
            autocomplete:"off",
            onsubmit:move |event|{
                event.prevent_default();
                if valid {
                    send.call(SessionCommand::Start{mode:mode(),student:student.clone(),code:code()});
                }
            },
            header {h2 {"Start session"}}
            div {
                class:"lesson-pad lesson-access",
                h3 {"{title}"}
                label {
                    "Student name"
                    input {
                        "data-lesson-focus":"",
                        value:"{name}",
                        maxlength:"100",
                        required:true,
                        onmounted:move |event|async move {let _=event.set_focus(true).await;},
                        oninput:move |event|name.set(event.value()),
                    }
                }
                label {
                    "Mode"
                    select {
                        value:if exam {"exam"}else{"training"},
                        onchange:move |event|mode.set(if event.value()=="exam"{Mode::Exam}else{Mode::Training}),
                        option { value:"training", "Training" }
                        option { value:"exam", "Examination" }
                    }
                }
                p {
                    class:"lesson-muted",
                    if exam {"The student sees submission status only. The supervisor can review scores after the session."}
                    else {"The student sees feedback after each submission."}
                }
                label {
                    "Set supervisor code"
                    input {
                        r#type:"password",
                        autocomplete:"new-password",
                        value:"{code}",
                        minlength:"4",
                        maxlength:"64",
                        required:true,
                        oninput:move |event|code.set(event.value()),
                    }
                }
                p {
                    class:"lesson-muted",
                    "Use 4 to 64 characters without spaces. Keep this code to unlock the report and return to the editor. This is a local exercise. Closing TIARA ends the session."
                }
            }
            footer {
                span {class:"toolbar-spacer"}
                button {
                    r#type:"button",
                    onclick:move |_|send.call(SessionCommand::Cancel),
                    "Back"
                }
                button {
                    class:"primary",
                    disabled:!valid,
                    if exam {"Start exam"}else{"Start training"}
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Confirmation {
    finish: bool,
    submitted: Vec<bool>,
}
crate::instrument_view!(LessonConfirmation, Confirmation, (), confirm);

fn confirm(state: &Confirmation, _: Callback<()>) -> Element {
    let remaining = state
        .submitted
        .iter()
        .filter(|&&submitted| !submitted)
        .count();
    let count = state.submitted.len();
    rsx! {
        p {
            if state.finish {
                if remaining>0 {"{remaining} of {count} tasks unanswered. "}
                "Your last submitted answers will be final. Return the computer to your supervisor."
            }else{
                "Changes to this task set since the last save will be lost."
            }
        }
    }
}

#[derive(Deserialize)]
struct Access {
    code: String,
}
#[derive(Serialize)]
struct CodeEvent {
    code: String,
}
crate::instrument_view!(LessonAccess, Access, CodeEvent, access);
fn access(state: &Access, send: Callback<CodeEvent>) -> Element {
    rsx! {
        label {
            class:"dialog-field",
            "Supervisor code"
            input {
                r#type:"password",
                autocomplete:"off",
                maxlength:"64",
                required:true,
                value:"{state.code}",
                onmounted:move |event|async move {let _=event.set_focus(true).await;},
                oninput:move |event|send.call(CodeEvent{code:event.value()}),
            }
        }
        p {"The timer pauses in the class overview. Your circuit changes are kept. Unsubmitted answers are discarded."}
    }
}
