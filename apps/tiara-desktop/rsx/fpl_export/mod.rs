use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(FplExport, Options, DraftEvent, render);

#[derive(Deserialize)]
struct Library {
    id: u64,
    label: String,
    groups: Vec<String>,
}

#[derive(Deserialize)]
struct Options {
    libraries: Vec<Library>,
    warnings: Vec<String>,
    footprint: String,
    pads: usize,
}

#[derive(Clone, Default)]
struct Draft {
    library: Option<u64>,
    name: String,
    group: Option<usize>,
    new_group: String,
    accepted: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Destination {
    library_id: Option<u64>,
    name: String,
    group: String,
}

#[derive(Serialize)]
struct DraftEvent {
    destination: Option<Destination>,
    issue: &'static str,
}

fn name_issue(text: &str) -> Option<&'static str> {
    if text.trim() != text {
        Some("Remove leading or trailing spaces.")
    } else if text.encode_utf16().count() > 255 || text.chars().any(char::is_control) {
        Some("Use up to 255 characters without control characters.")
    } else {
        None
    }
}

impl Draft {
    fn target<'a>(&self, options: &'a Options) -> Option<&'a Library> {
        options
            .libraries
            .iter()
            .find(|item| Some(item.id) == self.library)
    }

    fn validate(&self, options: &Options) -> DraftEvent {
        let name = if self.library.is_none() {
            &self.name[..]
        } else {
            ""
        };
        let group = self.group.map_or(self.new_group.as_str(), |index| {
            self.target(options)
                .and_then(|lib| lib.groups.get(index))
                .map_or("", String::as_str)
        });
        let issue = name_issue(name)
            .or_else(|| {
                if self.group.is_none() {
                    name_issue(group)
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let ready = issue.is_empty()
            && !group.is_empty()
            && (self.library.is_some() || !name.is_empty())
            && (options.warnings.is_empty() || self.accepted);
        DraftEvent {
            issue,
            destination: ready.then(|| Destination {
                library_id: self.library,
                name: name.into(),
                group: group.into(),
            }),
        }
    }
}

fn render(options: &Options, send: Callback<DraftEvent>) -> Element {
    let draft = use_signal(Draft::default);
    let model = use_context::<Signal<Options>>();
    let update = use_callback(move |next: Draft| {
        let mut state = draft;
        send.call(next.validate(&model.peek()));
        state.set(next);
    });
    let current = draft.read();
    let library = current.target(options);
    rsx! {
        div { class: "fpl-layout",
            div { class: "fpl-target",
                h3 { "Destination" }
                label {
                    "TINA footprint library"
                    select {
                        aria_label: "TINA footprint library",
                        onchange: move |event| {
                            let mut next = draft();
                            next.library = event.value().parse().ok();
                            next.group = next.target(&model.peek()).filter(|lib| !lib.groups.is_empty()).map(|_| 0);
                            next.accepted = false;
                            update.call(next);
                        },
                        option { value: "", selected: current.library.is_none(), "New library" }
                        for item in &options.libraries {
                            option { value: "{item.id}", selected: current.library == Some(item.id), "{item.label}" }
                        }
                    }
                }
                if current.library.is_none() {
                    label {
                        "Library name"
                        input {
                            autocomplete: "off",
                            maxlength: 255,
                            value: "{current.name}",
                            oninput: move |event| update.call(Draft { name: event.value(), ..draft() }),
                        }
                    }
                }
                if let Some(target) = library.filter(|item| !item.groups.is_empty()) {
                    label {
                        "Group"
                        select {
                            aria_label: "Group",
                            onchange: move |event| update.call(Draft { group: event.value().parse().ok(), ..draft() }),
                            for (index, group) in target.groups.iter().enumerate() {
                                option { value: "{index}", selected: current.group == Some(index), "{group}" }
                            }
                            option { value: "-1", selected: current.group.is_none(), "New group…" }
                        }
                    }
                }
                if current.group.is_none() {
                    label {
                        "New group name"
                        input {
                            autocomplete: "off",
                            maxlength: 255,
                            value: "{current.new_group}",
                            oninput: move |event| update.call(Draft { new_group: event.value(), ..draft() }),
                        }
                    }
                }
                p { "Save a new .fpl copy. The imported files stay unchanged. Import the saved copy to inspect it here." }
                if options.libraries.is_empty() {
                    p { "To extend an existing library, import its .fpl file in the Library manager first." }
                }
                if !options.warnings.is_empty() {
                    div { class: "conversion-warnings",
                        strong { "Conversion losses" }
                        ul { for warning in &options.warnings { li { "{warning}" } } }
                        label {
                            input {
                                r#type: "checkbox",
                                checked: current.accepted,
                                onchange: move |event| update.call(Draft { accepted: event.checked(), ..draft() }),
                            }
                            "I accept the listed losses"
                        }
                    }
                }
            }
            {preview(options)}
        }
    }
}

fn preview(options: &Options) -> Element {
    rsx! {
        section { class: "fpl-preview", aria_label: "Converted pads",
            h3 { "{options.footprint}" }
            p { "{options.pads} pads · TINA footprint · mm" }
            div { "data-rsx-slot": "preview" }
        }
    }
}
