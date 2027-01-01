mod session;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    name: String,
    key: Option<String>,
    semantic_id: Option<String>,
    kind: Option<String>,
    native_kind: Option<String>,
    category: Option<String>,
    #[serde(default)]
    variants: Vec<Self>,
}

impl Entry {
    fn basic(id: &str, name: &str, kind: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: Some(kind.into()),
            ..Self::default()
        }
    }

    fn artwork(&self) -> &str {
        self.semantic_id.as_ref().unwrap_or(&self.id)
    }
}

#[derive(Clone, Default, Deserialize)]
struct Group {
    id: String,
    name: String,
    #[serde(default)]
    imported: bool,
    registration: Option<String>,
    entries: Vec<Entry>,
}

impl Group {
    fn label(&self) -> String {
        self.registration
            .as_ref()
            .filter(|s| !s.is_empty())
            .map_or_else(
                || self.name.clone(),
                |registration| format!("{} · {registration}", self.name),
            )
    }
}

#[derive(Deserialize)]
struct Basic {
    name: String,
    kind: String,
    measurement: Option<String>,
    group: Option<String>,
    value: String,
}

impl Basic {
    fn entry(&self) -> Entry {
        Entry::basic(&format!("basic-{}", self.kind), &self.name, &self.kind)
    }
}

#[derive(Deserialize)]
struct Inventory {
    reference: Vec<String>,
    groups: Vec<Group>,
    palette: Vec<Basic>,
    aliases: BTreeMap<String, Vec<String>>,
    icons: BTreeMap<String, String>,
    reasons: BTreeMap<String, String>,
    installed: bool,
    native: bool,
}

fn caption(name: &str) -> String {
    name.to_ascii_lowercase()
        .trim_start_matches("id_group_")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

impl Inventory {
    fn fallback(&self) -> Vec<Group> {
        self.reference
            .iter()
            .enumerate()
            .filter(|(_, name)| self.native || name.as_str() != "Meters")
            .map(|(index, name)| {
                let entries = match name.as_str() {
                    "Sources" if self.native => vec![
                        Entry::basic("id_component_voltage_generator", "Voltage generator", "VG"),
                        Entry::basic("id_component_current_generator", "Current generator", "IG"),
                    ],
                    "Meters" => vec![Entry::basic("id_component_speaker", "Speaker", "Speaker")],
                    _ if index == 0 => self
                        .palette
                        .iter()
                        .filter(|item| item.measurement.is_none() && item.group.is_none())
                        .map(Basic::entry)
                        .collect(),
                    _ => Vec::new(),
                };
                Group {
                    id: format!("reference-{index}"),
                    name: name.clone(),
                    entries,
                    ..Group::default()
                }
            })
            .collect()
    }

    fn built_in(&self) -> Vec<Group> {
        let captions: BTreeMap<_, _> = self
            .reference
            .iter()
            .map(|name| (caption(name), name))
            .collect();
        let mut groups: Vec<_> = self
            .groups
            .iter()
            .filter(|group| !group.imported)
            .cloned()
            .collect();
        if groups.is_empty() {
            groups = self.fallback();
        }
        // Keep installed artwork and keys while showing each rail in one group only.
        let mut rails = BTreeMap::new();
        for group in &mut groups {
            if let Some(name) = captions
                .get(&caption(&group.id))
                .or_else(|| captions.get(&caption(&group.name)))
            {
                group.name.clone_from(name);
            }
            group.entries.retain(|entry| {
                if let Some(kind) = &entry.kind
                    && self
                        .palette
                        .iter()
                        .any(|item| item.kind == *kind && item.group.is_some())
                {
                    rails.insert(kind.clone(), entry.clone());
                    return false;
                }
                true
            });
        }
        let terminals = ["Power", "Ground"].map(|name| {
            let mut entries: Vec<_> = self
                .palette
                .iter()
                .filter(|item| item.group.as_deref() == Some(name))
                .map(|item| rails.remove(&item.kind).unwrap_or_else(|| item.entry()))
                .collect();
            entries.sort_by_key(|item| item.kind.as_deref() != Some("GND"));
            Group {
                id: format!("rails:{name}"),
                name: name.into(),
                entries,
                ..Group::default()
            }
        });
        let instruments = Group {
            id: "instruments".into(),
            name: "Instruments".into(),
            entries: self
                .palette
                .iter()
                .filter(|item| item.measurement.is_some())
                .map(Basic::entry)
                .collect(),
            ..Group::default()
        };
        let index = groups.len().min(1);
        groups.splice(index..index, terminals.into_iter().chain([instruments]));
        groups
    }

    fn description(&self, kind: &str) -> &str {
        match kind {
            "VG" => "Unit step · 1 V",
            "IG" => "Unit step · 1 A",
            "Speaker" => "8 Ω · Audio off",
            "D" => "Model required",
            _ => self
                .palette
                .iter()
                .find(|item| item.kind == kind)
                .map(|item| item.measurement.as_ref().unwrap_or(&item.value).as_str())
                .filter(|value| !value.is_empty())
                .unwrap_or("Reference node"),
        }
    }

    fn matches(&self, item: &Entry, origin: &str, terms: &[&str]) -> bool {
        if terms.is_empty() {
            return true;
        }
        let mut words = vec![item.name.as_str(), item.artwork(), origin];
        if let Some(kind) = &item.kind {
            words.extend([kind.as_str(), self.description(kind)]);
            if let Some(group) = self
                .palette
                .iter()
                .find(|p| p.kind == *kind)
                .and_then(|p| p.group.as_ref())
            {
                words.push(group);
                if matches!(kind.as_str(), "PowerRail" | "GND")
                    && let Some(aliases) = self.aliases.get(group)
                {
                    words.extend(aliases.iter().map(String::as_str));
                }
            }
        }
        words.extend(item.variants.iter().map(|entry| entry.name.as_str()));
        let search = words.join(" ").to_lowercase();
        terms.iter().all(|term| search.contains(term))
    }
}

#[derive(Clone, Deserialize, Serialize)]
struct Model {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    pins: Vec<String>,
    id: u64,
    name: String,
    maker: String,
    category: String,
    reason: String,
}

#[derive(Default, Deserialize, Serialize)]
struct Preview {
    notices: Option<Vec<String>>,
    busy: bool,
    error: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Editability, pending requests and content availability vary independently"
)]
struct Browser {
    inventory: Inventory,
    editable: bool,
    tool: String,
    group: String,
    text: String,
    categories: Option<Vec<String>>,
    libraries: Vec<(String, String)>,
    models: Vec<Model>,
    model: Option<Model>,
    component: Option<Entry>,
    family: Option<Entry>,
    preview: Preview,
    saved_total: usize,
    model_total: usize,
    offset: usize,
    pending: bool,
    saved_error: String,
    error: String,
    initial: bool,
    has_basic: bool,
}

#[derive(Deserialize, Serialize)]
enum BrowserCommand {
    Search(String),
    Group(String),
    Category(String),
    Choose {
        component: Box<Entry>,
        family: Option<Box<Entry>>,
        tool: String,
    },
    Variant(String),
    Model(u64),
    PlaceComponent,
    PlaceModel,
    Count(usize),
    ResetGroup,
}

type Dispatch = Callback<BrowserCommand>;

crate::instrument_view!(ComponentBrowser, Browser, BrowserCommand, render);

fn matching_entries<'a>(
    view: &Browser,
    groups: &'a [Group],
    selected: &str,
) -> Vec<(&'a Entry, String)> {
    let query = view.text.to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let mut entries = Vec::new();
    for group in groups {
        if selected != "*" && group.id != selected {
            continue;
        }
        let origin = if group.imported {
            group.label()
        } else {
            String::new()
        };
        for item in &group.entries {
            if view.inventory.matches(item, &origin, &terms) {
                entries.push((item, origin.clone()));
            }
        }
    }
    entries
}

fn render(view: &Browser, send: Dispatch) -> Element {
    let inventory = &view.inventory;
    let mut groups = inventory.built_in();
    let split = groups.len();
    groups.extend(
        inventory
            .groups
            .iter()
            .filter(|group| group.imported)
            .cloned(),
    );
    let current = groups
        .iter()
        .find(|group| group.id == view.group)
        .unwrap_or(&groups[0]);
    let all = view.group == "*" || (view.group.is_empty() && !view.libraries.is_empty());
    let local = view.group.starts_with("library:");
    let category = view.group.strip_prefix("model:");
    let invalid = view.initial
        && !view.group.is_empty()
        && !all
        && !local
        && category.map_or_else(
            || current.id != view.group,
            |name| {
                view.categories
                    .as_ref()
                    .is_none_or(|items| !name.is_empty() && !items.iter().any(|item| item == name))
            },
        );
    use_effect(use_reactive((&invalid,), move |(invalid,)| {
        if invalid {
            send.call(BrowserCommand::ResetGroup);
        }
    }));
    let selected = if all {
        "*"
    } else if local || category.is_some() {
        &view.group
    } else {
        &current.id
    };
    let entries = matching_entries(view, &groups, selected);
    let count = entries.len();
    use_effect(use_reactive((&count,), move |(count,)| {
        send.call(BrowserCommand::Count(count));
    }));
    let registered = inventory.groups.iter().any(|group| !group.imported);
    rsx! {
        div { class: "search-field",
            div { "data-rsx-slot": "search" }
            input {
                "aria-label": "Find components",
                placeholder: "Find a component…",
                maxlength: 200,
                value: "{view.text}",
                oninput: move |event| send.call(BrowserCommand::Search(event.value())),
            }
        }
        {filter(view, &groups, split, selected, send)}
        {results(view, &entries, all, send)}
        if !view.pending && (view.saved_total > 0 || view.model_total > 0) {
            div { "data-rsx-slot": "pages" }
        }
        div { "data-rsx-slot": "savedPreview" }
        if let Some(item) = &view.component {
            {component_details(view, item, send)}
        }
        if let Some(model) = &view.model {
            {model_details(view, model, send)}
        }
        if !view.error.is_empty() {
            p { class: "library-message", role: "alert", "{view.error}" }
        }
        if !local && !all && category.is_none() {
            div { class: "library-foot",
                span { class: "status-dot" }
                if current.imported { " Imported registration" }
                else if registered { " Installed component library" }
                else { " TIARA basic symbols" }
                p {
                    if current.imported { "{current.registration.as_ref().unwrap_or(&current.name)}" }
                    else if inventory.installed || groups.len() > split { "Choose All components to search every group." }
                    else { "No installed component library was found." }
                }
            }
        }
    }
}

fn filter(
    view: &Browser,
    groups: &[Group],
    split: usize,
    selected: &str,
    send: Dispatch,
) -> Element {
    rsx! {
        label { class: "library-filter", "Group"
            select {
                "aria-label": "Component group",
                value: "{selected}",
                onchange: move |event| send.call(BrowserCommand::Group(event.value())),
                option { value: "*", selected: selected == "*", "All components" }
                optgroup { label: "Built-in",
                    for group in &groups[..split] {
                        option { value: "{group.id}", selected: group.id == selected, "{group.name}" }
                    }
                }
                if split < groups.len() {
                    optgroup { label: "Imported registrations",
                        for group in &groups[split..] {
                            option { value: "{group.id}", selected: group.id == selected, "{group.label()}" }
                        }
                    }
                }
                if let Some(categories) = &view.categories {
                    optgroup { label: "Model categories",
                        option { value: "model:", selected: selected == "model:", "All models" }
                        for category in categories {
                            option {
                                value: "model:{category}",
                                selected: selected.strip_prefix("model:") == Some(category.as_str()),
                                "{category}"
                            }
                        }
                    }
                }
                if !view.libraries.is_empty() {
                    optgroup { label: "Libraries",
                        for (id, name) in &view.libraries {
                            option { value: "{id}", selected: id == selected, "{name}" }
                        }
                    }
                }
            }
        }
    }
}

fn results(view: &Browser, entries: &[(&Entry, String)], all: bool, send: Dispatch) -> Element {
    rsx! {
        div {
            class: "palette model-list",
            role: "group",
            "aria-label": "Component results",
            "aria-busy": view.pending,
            if view.offset == 0 {
                for (entry, origin) in entries {
                    {row(view, entry, if all { origin } else { "" }, send)}
                }
            }
            div { "data-rsx-slot": "savedRows" }
            for item in &view.models {
                button {
                    key: "model:{item.id}",
                    "aria-label": "{item.name}",
                    "aria-pressed": view.model.as_ref().is_some_and(|model| model.id == item.id),
                    onclick: {
                        let id = item.id;
                        move |_| send.call(BrowserCommand::Model(id))
                    },
                    div { "data-rsx-slot": "circuit" }
                    span {
                        strong { "{item.name}" }
                        small { if item.maker.is_empty() { "{item.category}" } else { "{item.maker}" } }
                    }
                }
            }
            if !view.saved_error.is_empty() {
                p { class: "library-message", role: "alert", "{view.saved_error}" }
            }
            if view.pending {
                p { class: "library-message", role: "status", "Searching…" }
            } else if view.saved_error.is_empty() && view.error.is_empty() && entries.is_empty()
                && view.saved_total == 0 && view.model_total == 0 {
                p { class: "library-message",
                    if view.text.is_empty() { "This group has no installed components." }
                    else { "No matching components in this group." }
                }
            }
        }
    }
}

fn row(view: &Browser, item: &Entry, origin: &str, send: Dispatch) -> Element {
    let kind = item.kind.as_deref();
    let active = view.component.as_ref();
    let selected = kind.map_or_else(
        || {
            active.is_some_and(|entry| entry.id == item.id)
                || view
                    .family
                    .as_ref()
                    .is_some_and(|entry| entry.id == item.id)
        },
        |kind| {
            view.tool == kind
                && active
                    .is_none_or(|entry| entry.kind.as_deref() != Some(kind) || entry.id == item.id)
        },
    );
    let reason = if item.category.is_some() && view.categories.is_none() {
        Some("No catalogue models are available.")
    } else {
        kind.and_then(|key| view.inventory.reasons.get(key).map(String::as_str))
    };
    let disabled = reason.is_some() || (kind.is_some() && !view.editable);
    let entry = item.clone();
    rsx! {
        button {
            "data-component-id": "{item.id}",
            "aria-pressed": selected,
            disabled,
            title: reason,
            onclick: move |_| {
                if let Some(category) = &entry.category {
                    send.call(BrowserCommand::Category(format!("model:{category}")));
                } else {
                    send.call(BrowserCommand::Choose {
                        component: Box::new(entry.variants.first().unwrap_or(&entry).clone()),
                        family: (!entry.variants.is_empty()).then(|| Box::new(entry.clone())),
                        tool: entry.kind.as_deref().unwrap_or("select").into(),
                    });
                }
            },
            if let Some(icon) = view.inventory.icons.get(item.artwork()) {
                img { class: "component-icon", src: "{icon}", alt: "" }
            } else if let Some(key) = kind {
                div { "data-rsx-slot": "symbol:{key}" }
            } else {
                div { "data-rsx-slot": "circuit" }
            }
            span {
                strong { "{item.name}" }
                if let Some(key) = kind {
                    small { "{view.inventory.description(key)}" }
                }
                if !origin.is_empty() { small { "{origin}" } }
            }
            if kind == Some("GND") {
                kbd { "G" }
            } else if let Some(key) = kind.filter(|key| key.len() == 1) {
                kbd { "{key}" }
            }
        }
    }
}

fn symbol(view: &Browser, component: Option<&Entry>, model: Option<&Model>) -> Element {
    let preview = &view.preview;
    rsx! {
        if preview.busy { p { role: "status", "Loading symbol…" } }
        if let Some(notices) = &preview.notices {
            div {
                class: "model-symbol-preview",
                "aria-label": if model.is_some() { "Model symbol preview" } else { "Component symbol preview" },
                "data-component-id": component.map(|item| item.id.as_str()),
                "data-model-id": model.map(|item| item.id.to_string()),
                div { "data-rsx-slot": "preview" }
            }
            for notice in notices { p { "{notice}" } }
        }
        if let Some(item) = model.filter(|item| !item.reason.is_empty()) {
            p { "{item.reason}" }
        }
        if !preview.error.is_empty() { p { role: "alert", "{preview.error}" } }
    }
}

fn component_details(view: &Browser, item: &Entry, send: Dispatch) -> Element {
    let unsupported =
        view.inventory.native && item.native_kind.as_deref().is_none_or(str::is_empty);
    rsx! {
        section { class: "model-details", "aria-label": "Component details",
            strong { "{item.name}" }
            if item.kind.is_some() {
                if view.has_basic {
                    div {
                        class: "model-symbol-preview",
                        "aria-label": "Component symbol preview",
                        div { "data-rsx-slot": "basic" }
                    }
                }
                div { "data-rsx-slot": "metadata" }
            } else {
                if let Some(family) = &view.family {
                    label { class: "library-filter", "Variant"
                        select {
                            "aria-label": "Component variant",
                            value: "{item.id}",
                            onchange: move |event| send.call(BrowserCommand::Variant(event.value())),
                            for variant in &family.variants {
                                option { value: "{variant.id}", selected: variant.id == item.id, "{variant.name}" }
                            }
                        }
                    }
                }
                {symbol(view, Some(item), None)}
                if unsupported { p { "Registry component placement into native TSC is not supported yet." } }
                button {
                    disabled: !view.editable || unsupported || view.preview.busy || view.preview.notices.is_none()
                        || item.key.as_deref().is_none_or(str::is_empty),
                    onclick: move |_| send.call(BrowserCommand::PlaceComponent),
                    "Place component"
                }
                if view.preview.notices.is_some() { div { "data-rsx-slot": "metadata" } }
            }
        }
    }
}

fn model_details(view: &Browser, item: &Model, send: Dispatch) -> Element {
    rsx! {
        section { class: "model-details", "aria-label": "Model details",
            strong { "{item.name}" }
            {symbol(view, None, Some(item))}
            if view.inventory.native { p { "Catalogue model placement into native TSC is not supported yet." } }
            button {
                disabled: !view.editable || view.inventory.native || view.preview.busy || view.preview.notices.is_none(),
                onclick: move |_| send.call(BrowserCommand::PlaceModel),
                "Place model"
            }
            div { "data-rsx-slot": "metadata" }
        }
    }
}
