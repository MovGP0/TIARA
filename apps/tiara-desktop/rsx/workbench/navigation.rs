use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Editor {
    Schematic,
    Python,
    Flowchart,
    Pcb,
    Gerber,
    Source,
}

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent native, viewer and board capabilities"
)]
struct Title {
    editor: Editor,
    name: Option<String>,
    wordmark: String,
    sun: String,
    opening: bool,
    preview: bool,
    #[serde(default)]
    disabled: bool,
    native: bool,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum NavigationCommand {
    Schematic,
    Gerber,
    OpenGerber,
    Pcb,
    ToggleTheme,
}

crate::instrument_view!(WorkbenchTitle, Title, NavigationCommand, title);

fn title(view: &Title, send: Callback<NavigationCommand>) -> Element {
    let name = match view.editor {
        Editor::Python => "Python Shell",
        Editor::Schematic => "Circuit workbench",
        _ => view.name.as_deref().unwrap_or_default(),
    };
    let flow = view.editor == Editor::Flowchart;
    rsx! {
        header {
            class:"title-bar",
            img {class:"brand", src:"{view.wordmark}", alt:"TIARA"}
            if matches!(view.editor,Editor::Python|Editor::Schematic) {
                span {"data-rsx-slot":"menu"}
            } else {
                nav {
                    class:"board-nav",
                    "aria-label":if flow {"Flowchart tools"}else{"Board tools"},
                    button {onclick:move |_|send.call(NavigationCommand::Schematic),"Schematic"}
                    if view.editor==Editor::Source {
                        button {onclick:move |_|send.call(NavigationCommand::Gerber),"Gerber Viewer"}
                    }
                    if view.editor==Editor::Pcb {
                        button {
                            disabled:view.opening,
                            onclick:move |_|send.call(NavigationCommand::OpenGerber),
                            if view.preview {"Gerber Viewer"} else {"Open Gerber…"}
                        }
                    } else if !flow {
                        button {
                            disabled:view.disabled,
                            onclick:move |_|send.call(NavigationCommand::Pcb),
                            "PCB Design"
                        }
                    }
                }
            }
            span {class:"title-divider"}
            span {class:"project-title","{name}"}
            if view.editor==Editor::Schematic {span {class:"draft-badge","DRAFT"}}
            div {
                class:"title-actions",
                button {
                    "aria-label":"Toggle theme",
                    title:"Toggle theme",
                    onclick:move |_|send.call(NavigationCommand::ToggleTheme),
                    {icon(&view.sun)}
                }
            }
        }
        if !view.native {
            div {class:"preview-banner","Layout preview · Start the Tauri desktop to edit, open, save, and solve circuits."}
        }
    }
}

fn icon(data: &str) -> Element {
    rsx! {
        svg {
            class:"icon",
            view_box:"0 0 24 24",
            "aria-hidden":"true",
            fill:"none",
            stroke:"currentColor",
            stroke_width:"1.65",
            stroke_linecap:"round",
            stroke_linejoin:"round",
            path {d:"{data}"}
        }
    }
}

#[derive(Deserialize)]
struct Rail {
    brand: String,
    library: (bool, String),
    templates: (bool, String),
    groups: (bool, String),
    results: (bool, String),
}

#[derive(Serialize, Copy, Clone)]
#[serde(rename_all = "camelCase")]
enum PanelCommand {
    Library,
    Templates,
    Groups,
    Results,
}

crate::instrument_view!(WorkbenchRail, Rail, PanelCommand, rail);

fn rail(view: &Rail, send: Callback<PanelCommand>) -> Element {
    let buttons = [
        (PanelCommand::Library, "Component library", &view.library),
        (PanelCommand::Templates, "Templates", &view.templates),
        (PanelCommand::Groups, "Groups", &view.groups),
        (PanelCommand::Results, "Results panel", &view.results),
    ];
    rsx! {
        nav {
            class:"activity-rail",
            "aria-label":"Tool windows",
            for (command,label,(pressed,path)) in buttons {
                button {
                    key:"{label}",
                    "aria-label":label,
                    title:label,
                    "aria-pressed":"{pressed}",
                    onclick:move |_|send.call(command),
                    {icon(path)}
                }
            }
            span {class:"rail-spacer"}
            img {src:"{view.brand}", width:"24",height:"24",alt:""}
        }
    }
}
