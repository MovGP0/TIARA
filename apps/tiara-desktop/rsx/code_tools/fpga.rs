use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(FpgaProjectDialog, Project, ProjectEvent, render);
crate::instrument_view!(FpgaSaved, Files, DismissCommand, saved);

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Target {
    Ucf,
    Xdc,
    Qsf,
}

impl Target {
    const fn extension(self) -> &'static str {
        match self {
            Self::Ucf => "ucf",
            Self::Xdc => "xdc",
            Self::Qsf => "qsf",
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum Vendor {
    #[serde(rename = "mnExportToISE")]
    Ise,
    #[serde(rename = "mnExportToVivado")]
    Vivado,
    #[serde(rename = "mnExportToQuartus")]
    Quartus,
}

#[derive(Deserialize)]
struct Port {
    name: String,
    input: bool,
}

#[derive(Deserialize)]
struct Tool {
    target: Target,
    name: String,
    available: bool,
}

#[derive(Deserialize)]
struct Project {
    id: String,
    command: Option<Vendor>,
    ports: Vec<Port>,
    tools: Vec<Tool>,
}

#[derive(Clone, Serialize)]
struct Draft {
    entity: String,
    locations: Vec<String>,
    target: Target,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum ProjectEvent {
    DraftEvent {
        title: &'static str,
        submit: &'static str,
        draft: Draft,
    },
}

enum Edit {
    Entity(String),
    Format(String),
    Location(usize, String),
}

fn ports(project: &Project, draft: &Draft, edit: Callback<Edit>) -> Element {
    rsx! {
        p { id: "{project.id}-pins", "Enter one board pin location for every port." }
        div {
            class: "fpga-ports",
            table {
                aria_label: "Port assignments",
                aria_describedby: "{project.id}-pins",
                thead {
                    tr {
                        th { "Port" }
                        th { "Direction" }
                        th { "Pin location" }
                    }
                }
                tbody {
                    for (index, port) in project.ports.iter().enumerate() {
                        tr {
                            key: "{port.name}",
                            th { scope: "row", "{port.name}" }
                            td { if port.input { "Input" } else { "Output" } }
                            td {
                                input {
                                    aria_label: "Pin for {port.name}",
                                    aria_required: "true",
                                    value: "{draft.locations[index]}",
                                    spellcheck: "false",
                                    autocomplete: "off",
                                    oninput: move |event| edit.call(Edit::Location(index, event.value())),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn form(project: &Project, draft: &Draft, edit: Callback<Edit>) -> Element {
    let target = draft.target;
    let extension = target.extension();
    let format = extension.to_ascii_uppercase();
    let vendor = project.command.is_some();
    let tool = project.tools.iter().find(|item| item.target == target);
    rsx! {
        div {
            class: "fpga-body",
            div {
                class: "fpga-target",
                label {
                    "Entity name"
                    input {
                        "data-fpga-entity": "true",
                        aria_required: "true",
                        spellcheck: "false",
                        autocomplete: "off",
                        value: "{draft.entity}",
                        onmounted: focus,
                        oninput: move |event| edit.call(Edit::Entity(event.value())),
                    }
                }
                label {
                    "Constraint format"
                    select {
                        value: extension,
                        disabled: vendor,
                        onchange: move |event| edit.call(Edit::Format(event.value())),
                        for option in [Target::Ucf, Target::Xdc, Target::Qsf] {
                            option {
                                value: option.extension(),
                                selected: option == target,
                                {option.extension().to_ascii_uppercase()}
                            }
                        }
                    }
                }
            }
            p {
                class: "fpga-hint",
                aria_live: "polite",
                if let Some(tool) = tool {
                    "{tool.name}"
                    if tool.available { " found." } else { " not found." }
                } else {
                    "No tool reported for {format}."
                }
                " Tools are optional for file creation."
                if vendor { " TIARA will not launch the application." }
            }
            {ports(project, draft, edit)}
            div {
                class: "fpga-pair",
                strong { if vendor { "Suggested names" } else { "New files" } }
                code { "{draft.entity}.vhd" }
                code { "{draft.entity}.{extension}" }
            }
            p {
                class: "fpga-hint",
                if vendor {
                    "Save the VHDL source first, then the {format} pin assignments. Choose each filename separately. Cancel either dialog to skip only that file."
                } else {
                    "Choose a folder for both files."
                }
                " Existing files will never be overwritten."
            }
        }
    }
}

fn render(project: &Project, send: Callback<ProjectEvent>) -> Element {
    let (title, target) = match project.command {
        Some(Vendor::Ise) => ("Export to Xilinx ISE", Target::Ucf),
        Some(Vendor::Vivado) => ("Export to Xilinx Vivado", Target::Xdc),
        Some(Vendor::Quartus) => ("Export to Intel Quartus", Target::Qsf),
        None => ("Create VHD & UCF File", Target::Ucf),
    };
    let submit = if project.command.is_some() {
        "Save files…"
    } else {
        "Save to folder…"
    };
    let mut draft = use_signal(|| Draft {
        entity: "tiara_top".into(),
        locations: vec![String::new(); project.ports.len()],
        target,
    });
    let notify = move |draft| {
        send.call(ProjectEvent::DraftEvent {
            title,
            submit,
            draft,
        });
    };
    use_effect(move || notify(draft.peek().clone()));
    let edit = use_callback(move |change| {
        let mut values = draft.write();
        match change {
            Edit::Entity(name) => values.entity = name,
            Edit::Location(index, pin) => values.locations[index] = pin,
            Edit::Format(extension) => {
                values.target = match extension.as_str() {
                    "xdc" => Target::Xdc,
                    "qsf" => Target::Qsf,
                    _ => Target::Ucf,
                };
            }
        }
        notify(values.clone());
    });
    form(project, &draft.read(), edit)
}

#[derive(Deserialize)]
struct Files {
    vhdl: Option<String>,
    constraints: Option<String>,
    warning: Option<String>,
}

#[derive(Serialize)]
enum DismissCommand {
    Dismiss,
}

fn saved(files: &Files, send: Callback<DismissCommand>) -> Element {
    let warning = files.warning.as_deref().filter(|s| !s.is_empty());
    rsx! {
        div {
            class: "notice fpga-saved",
            role: "status",
            aria_label: "Saved FPGA files",
            div {
                strong { "Saved FPGA files" }
                if let Some(path) = files.vhdl.as_deref().filter(|s| !s.is_empty()) {
                    code { "{path}" }
                } else { span { "VHDL file skipped." } }
                if let Some(path) = files.constraints.as_deref().filter(|s| !s.is_empty()) {
                    code { "{path}" }
                } else if warning.is_some() {
                    span { "Constraint file not saved." }
                } else { span { "Constraint file skipped." } }
                if let Some(message) = warning {
                    span { class: "fpga-warning", "{message}" }
                }
            }
            button {
                r#type: "button",
                aria_label: "Dismiss FPGA files",
                onclick: move |_| send.call(DismissCommand::Dismiss),
                "×"
            }
        }
    }
}
