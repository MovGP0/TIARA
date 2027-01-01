use std::collections::{BTreeMap, BTreeSet};

use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};

crate::instrument_view!(PcbWizard, Snapshot, WizardCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    view: View,
    busy: bool,
    active: bool,
    error: String,
    draft: Option<Draft>,
    response: Option<Response>,
}

#[derive(Deserialize)]
struct View {
    name: String,
    revision: u64,
    setup: Setup,
    projects: Vec<Project>,
    template: Option<Template>,
    footprints: Vec<Footprint>,
    message: Option<String>,
}

#[derive(Deserialize)]
struct Project {
    name: String,
    matching: bool,
    format: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Template {
    name: String,
    width: f64,
    height: f64,
    auto_place: Option<bool>,
    auto_route: Option<bool>,
    rules: Option<Rules>,
}

#[derive(Deserialize)]
struct Rules {
    layers: usize,
    grid: f64,
    clearance: f64,
    width: f64,
    classes: Vec<NetClass>,
}

#[derive(Deserialize)]
struct NetClass {
    name: String,
    width: f64,
}

#[derive(Deserialize)]
struct Footprint {
    name: String,
    ready: bool,
    source: Option<String>,
    issue: Option<String>,
    #[serde(default)]
    choices: Vec<Choice>,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
struct Choice {
    id: usize,
    label: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Unit {
    Mm,
    Inch,
}

impl Unit {
    const fn factor(self) -> f64 {
        match self {
            Self::Mm => 1.0,
            Self::Inch => 25.4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Setup {
    width: f64,
    height: f64,
    unit: Unit,
    template: bool,
    auto_place: bool,
    auto_route: bool,
}

#[derive(Clone, PartialEq, Deserialize, Serialize)]
struct Draft {
    existing: bool,
    all: bool,
    selected: Option<usize>,
    show_assignments: bool,
    filter: String,
    setup: Setup,
    width: String,
    height: String,
    picked: BTreeMap<String, Choice>,
    expanded: BTreeSet<String>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum WizardCommand {
    Persist {
        draft: Draft,
    },
    Close,
    Start {
        project: Option<usize>,
        #[serde(flatten)]
        setup: Setup,
    },
    PreviewForward {
        project: usize,
    },
    OpenProject,
    Browse,
    Footprint {
        name: String,
    },
    SelectFootprint {
        name: String,
        id: usize,
    },
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
struct Response {
    revision: u64,
    request: AcknowledgedCommand,
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum AcknowledgedCommand {
    OpenProject,
    Browse,
    SelectFootprint { name: String, id: usize },
}

fn significant(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$e}")
        .parse::<f64>()
        .unwrap_or(value)
        .to_string()
}

fn dimension(value: f64) -> String {
    if value.is_finite() && value > 0.0 {
        significant(value, 11)
    } else {
        String::new()
    }
}

impl Draft {
    fn new(setup: Setup) -> Self {
        Self {
            existing: false,
            all: false,
            selected: None,
            show_assignments: false,
            filter: String::new(),
            width: dimension(setup.width),
            height: dimension(setup.height),
            setup,
            picked: BTreeMap::new(),
            expanded: BTreeSet::new(),
        }
    }

    fn set_template(&mut self, enabled: bool, source: Option<&Template>) {
        self.setup.template = enabled;
        if let Some(template) = source.filter(|_| enabled) {
            self.setup.auto_place = template.auto_place.unwrap_or(self.setup.auto_place);
            self.setup.auto_route = template.auto_route.unwrap_or(self.setup.auto_route);
            self.width = dimension(template.width / self.setup.unit.factor());
            self.height = dimension(template.height / self.setup.unit.factor());
        }
    }

    fn acknowledge(&mut self, response: &AcknowledgedCommand, view: &View) {
        match response {
            AcknowledgedCommand::OpenProject => {
                self.all = !view.projects.first().is_some_and(|p| p.matching);
                self.selected = Some(0);
            }
            AcknowledgedCommand::Browse => {
                if view.template.is_some() {
                    self.set_template(true, view.template.as_ref());
                }
            }
            AcknowledgedCommand::SelectFootprint { name, id } => {
                if self.picked.get(name).is_some_and(|choice| choice.id == *id) {
                    self.picked.remove(name);
                    self.expanded.remove(name);
                }
            }
        }
    }

    fn convert(&mut self, unit: Unit) {
        let factor = self.setup.unit.factor() / unit.factor();
        self.width = dimension(self.width.parse::<f64>().unwrap_or_default() * factor);
        self.height = dimension(self.height.parse::<f64>().unwrap_or_default() * factor);
        self.setup.unit = unit;
    }

    fn dimensions(&self) -> Option<[f64; 2]> {
        let size = [
            self.width.parse::<f64>().ok()?,
            self.height.parse::<f64>().ok()?,
        ];
        size.iter()
            .all(|v| (1.0..=2000.0).contains(&(v * self.setup.unit.factor())))
            .then_some(size)
    }

    const fn automation_error(&self) -> bool {
        self.setup.auto_route && !self.setup.auto_place
    }

    fn project(&self, view: &View) -> Option<usize> {
        let mut available = view
            .projects
            .iter()
            .enumerate()
            .filter(|(_, item)| self.all || item.matching)
            .map(|(index, _)| index);
        let first = available.next();
        available
            .find(|index| Some(*index) == self.selected)
            .or(first)
    }

    fn start(&self, view: &View) -> Option<WizardCommand> {
        let project = if self.existing {
            Some(self.project(view)?)
        } else {
            if self.automation_error() || (self.setup.template && view.template.is_none()) {
                return None;
            }
            None
        };
        let [width, height] = self.dimensions().or_else(|| {
            self.existing
                .then_some([view.setup.width, view.setup.height])
        })?;
        Some(WizardCommand::Start {
            project,
            setup: Setup {
                width,
                height,
                ..self.setup
            },
        })
    }
}

fn render(snapshot: &Snapshot, send: Callback<WizardCommand>) -> Element {
    let model = use_context::<Signal<Snapshot>>();
    let mut draft = use_signal(|| {
        snapshot
            .draft
            .clone()
            .unwrap_or_else(|| Draft::new(snapshot.view.setup))
    });
    use_effect(move || {
        let state = draft.read();
        if model.peek().draft.as_ref() != Some(&*state) {
            send.call(WizardCommand::Persist {
                draft: state.clone(),
            });
        }
    });
    let response = snapshot
        .response
        .as_ref()
        .filter(|r| r.revision == snapshot.view.revision)
        .cloned();
    use_effect(use_reactive((&response,), move |(response,)| {
        if let Some(result) = response {
            draft
                .write()
                .acknowledge(&result.request, &model.peek().view);
        }
    }));

    let state = draft.read();
    let view = &snapshot.view;
    let active = snapshot.active;
    let busy = snapshot.busy;
    let project = state.project(view);
    let compare = project.filter(|&index| {
        let item = &view.projects[index];
        state.existing && item.matching && item.format == "tiara"
    });
    let disabled = busy || state.start(view).is_none();
    rsx! {
        form {
            class: "pcb-wizard",
            tabindex: "-1",
            onkeydown: move |event| {
                if !active { return; }
                let key = event.key();
                let shortcut = event.modifiers().intersects(Modifiers::CONTROL | Modifiers::META);
                if key == Key::Escape && !event.as_web_event().repeat() {
                    event.prevent_default();
                    send.call(WizardCommand::Close);
                }
                if key == Key::F5 || (shortcut && matches!(key.to_string().to_lowercase().as_str(), "n" | "o" | "s" | "p")) {
                    event.prevent_default();
                }
            },
            onsubmit: move |event| {
                event.prevent_default();
                let current = model.read();
                if !current.busy && let Some(start) = draft.read().start(&current.view) {
                    send.call(start);
                }
            },
            fieldset {
                class: "dialog-fields",
                disabled: busy,
                {projects(snapshot, draft, send, project, compare)}
                {outline(view, draft, send, model)}
                if !state.existing || (compare.is_some() && state.show_assignments) {
                    {footprints(&view.footprints, draft, send, model)}
                }
                if let Some(message) = view.message.as_deref().filter(|s| !s.is_empty()) {
                    small { role: "status", "{message}" }
                }
            }
            if !snapshot.error.is_empty() {
                p {
                    class: "dialog-error",
                    role: "alert",
                    "{snapshot.error}"
                }
            }
            footer {
                button {
                    r#type: "button",
                    disabled: busy,
                    onclick: move |_| send.call(WizardCommand::Close),
                    "Cancel"
                }
                button {
                    r#type: "submit",
                    class: "primary",
                    disabled,
                    if busy { "Running…" } else { "OK" }
                }
            }
        }
    }
}

fn projects(
    snapshot: &Snapshot,
    mut draft: Signal<Draft>,
    send: Callback<WizardCommand>,
    project: Option<usize>,
    compare: Option<usize>,
) -> Element {
    let state = draft.read();
    let active = snapshot.active;
    let existing = state.existing;
    let show = state.show_assignments;
    let selected = project.map_or_else(String::new, |index| index.to_string());
    rsx! {
        section {
            h3 { "{snapshot.view.name}" }
            div { class: "pcb-row",
                for (value, label) in [(false, "Start new project"), (true, "Modify existing project")] {
                    label {
                        input {
                            r#type: "radio",
                            name: "project",
                            checked: existing == value,
                            onmounted: move |event| async move {
                                if active && existing == value {
                                    let _ = event.set_focus(true).await;
                                }
                            },
                            onchange: move |_| draft.write().existing = value,
                        }
                        "{label}"
                    }
                }
            }
            fieldset {
                disabled: !existing,
                class: "pcb-row",
                select {
                    aria_label: "Existing project",
                    value: "{selected}",
                    onchange: move |event| draft.write().selected = event.value().parse().ok(),
                    if project.is_none() {
                        option { value: "", "No matching projects" }
                    }
                    for (index, item) in snapshot.view.projects.iter().enumerate() {
                        if state.all || item.matching {
                            option {
                                value: "{index}",
                                selected: project == Some(index),
                                "{item.name}"
                                if item.format == "tpc" { " (legacy)" }
                            }
                        }
                    }
                }
                button {
                    r#type: "button",
                    onclick: move |_| send.call(WizardCommand::OpenProject),
                    "Open project…"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: state.all,
                        onchange: move |event| {
                            let mut next = draft.write();
                            next.all = event.checked();
                            next.selected = None;
                        },
                    }
                    "Show all projects"
                }
            }
            if let Some(index) = compare {
                div { class: "pcb-row",
                    button {
                        r#type: "button",
                        onclick: move |_| send.call(WizardCommand::PreviewForward { project: index }),
                        "Compare schematic…"
                    }
                    button {
                        r#type: "button",
                        aria_expanded: "{show}",
                        onclick: move |_| draft.write().show_assignments = !show,
                        if show { "Hide footprints" } else { "Choose footprints…" }
                    }
                }
                small { "Compare before updating a changed schematic. OK opens an exact match." }
            }
        }
    }
}

fn outline(
    view: &View,
    mut draft: Signal<Draft>,
    send: Callback<WizardCommand>,
    model: Signal<Snapshot>,
) -> Element {
    let state = draft.read();
    let template = state.setup.template;
    let unit = state.setup.unit;
    rsx! {
        fieldset { disabled: state.existing,
            legend { "Board outline" }
            div { class: "pcb-row",
                for (enabled, label) in [(false, "No template"), (true, "Use board template")] {
                    label {
                        input {
                            r#type: "radio",
                            name: "dimensions",
                            checked: template == enabled,
                            onchange: move |_| draft.write().set_template(enabled, model.peek().view.template.as_ref()),
                        }
                        "{label}"
                    }
                }
                button {
                    r#type: "button",
                    disabled: !template,
                    onclick: move |_| send.call(WizardCommand::Browse),
                    "Browse…"
                }
            }
            if template {
                if let Some(source) = &view.template {
                    small { "{source.name}" }
                    if let Some(rules) = &source.rules { {summary(rules)} }
                } else {
                    small { "Choose a TIARA board template (.tiaratemplate) or a rectangular .tpc outline." }
                }
            }
            div { class: "pcb-row pcb-size",
                label {
                    "Board width"
                    input {
                        r#type: "number",
                        step: "any",
                        value: "{state.width}",
                        oninput: move |event| draft.write().width = event.value(),
                    }
                }
                label {
                    "Board height"
                    input {
                        r#type: "number",
                        step: "any",
                        value: "{state.height}",
                        oninput: move |event| draft.write().height = event.value(),
                    }
                }
                label {
                    "Units"
                    select {
                        value: if unit == Unit::Mm { "mm" } else { "inch" },
                        onchange: move |event| draft.write().convert(if event.value() == "mm" { Unit::Mm } else { Unit::Inch }),
                        option { value: "mm", selected: unit == Unit::Mm, "mm" }
                        option { value: "inch", selected: unit == Unit::Inch, "inch" }
                    }
                }
            }
            if !state.existing && state.dimensions().is_none() {
                small { role: "alert", "Board width and height must each be between 1 and 2,000 mm." }
            }
            div { class: "pcb-row",
                label {
                    input {
                        r#type: "checkbox",
                        checked: state.setup.auto_place,
                        onchange: move |event| draft.write().setup.auto_place = event.checked(),
                    }
                    "Autoplacement"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: state.setup.auto_route,
                        onchange: move |event| draft.write().setup.auto_route = event.checked(),
                    }
                    "Autorouting"
                }
            }
            if !state.existing && state.automation_error() {
                small { role: "alert", "Enable autoplacement to route a new board, or route it after manual placement." }
            }
        }
    }
}

fn summary(rules: &Rules) -> Element {
    let layers = match rules.layers {
        1 => "1 · Front",
        2 => "2 · Front and back",
        4 => "4 · Front, back and two inner planes",
        _ => "",
    };
    let classes = rules
        .classes
        .iter()
        .map(|class| format!("{} {} mm", class.name, significant(class.width, 9)))
        .collect::<Vec<_>>()
        .join(", ");
    let grid = significant(rules.grid, 9);
    let clearance = significant(rules.clearance, 9);
    let width = significant(rules.width, 9);
    rsx! {
        div { class: "pcb-template-summary",
            strong { "{layers}" }
            span { "Grid {grid} mm · Clearance {clearance} mm · Track width {width} mm" }
            if !classes.is_empty() { span { "Classes · {classes}" } }
        }
    }
}

impl Footprint {
    fn visible(&self) -> bool {
        !self.ready
            || !self.choices.is_empty()
            || self.source.as_ref().is_some_and(|s| !s.is_empty())
            || self.issue.as_ref().is_some_and(|s| !s.is_empty())
    }

    fn matches(&self, needle: &str) -> bool {
        needle.is_empty()
            || std::iter::once(&self.name)
                .chain(self.source.iter())
                .chain(self.issue.iter())
                .chain(self.choices.iter().map(|choice| &choice.label))
                .any(|value| value.to_lowercase().contains(needle))
    }
}

fn footprints(
    items: &[Footprint],
    mut draft: Signal<Draft>,
    send: Callback<WizardCommand>,
    model: Signal<Snapshot>,
) -> Element {
    let state = draft.read();
    let mut visible: Vec<_> = items.iter().filter(|item| item.visible()).collect();
    visible.sort_by_key(|item| item.ready);
    let missing = visible.iter().take_while(|item| !item.ready).count();
    let selectable = visible[..missing]
        .iter()
        .any(|item| !item.choices.is_empty());
    let can_filter = visible.len() > 6;
    let has_assignments = !visible.is_empty();
    if can_filter {
        let needle = state.filter.trim().to_lowercase();
        visible.retain(|item| item.matches(&needle));
    }
    let count = items.len();
    rsx! {
        section {
            if state.existing {
                small { "Choose footprints for new or changed packages. Existing pad geometry is kept for unchanged packages." }
            }
            h3 {
                "Footprints "
                span { "{count - missing} of {count} ready" }
            }
            if missing > 0 {
                small {
                    if selectable { "Use a matching FPL record or choose a KiCad .kicad_mod file." }
                    else { "Choose the matching KiCad .kicad_mod file for each missing footprint." }
                }
            }
            if can_filter {
                input {
                    r#type: "search",
                    aria_label: "Filter footprints",
                    placeholder: "Filter by footprint or source",
                    value: "{state.filter}",
                    oninput: move |event| draft.write().filter = event.value(),
                    onkeydown: move |event| if event.key() == Key::Enter { event.prevent_default(); },
                }
            }
            if has_assignments {
                div { class: "pcb-assignments",
                    for item in &visible { {assignment(item, draft, send, model)} }
                    if visible.is_empty() { small { "No matching footprints." } }
                }
            }
        }
    }
}

fn assignment(
    item: &Footprint,
    mut draft: Signal<Draft>,
    send: Callback<WizardCommand>,
    model: Signal<Snapshot>,
) -> Element {
    let state = draft.read();
    let name = &item.name;
    let toggle = name.clone();
    let choose = name.clone();
    let apply = name.clone();
    let expanded = state.expanded.contains(name);
    let selected = state
        .picked
        .get(name)
        .filter(|choice| item.choices.contains(choice));
    let value = selected.map_or_else(String::new, |choice| choice.id.to_string());
    let id = selected.map(|choice| choice.id);
    rsx! {
        div {
            key: "{name}",
            class: "pcb-assignment",
            role: "group",
            aria_label: "{name}",
            div { class: "pcb-assignment-text",
                strong { "{name}" }
                if let Some(source) = item.source.as_deref().filter(|s| !s.is_empty()) {
                    small { "{source}" }
                }
                if let Some(issue) = item.issue.as_deref().filter(|s| !s.is_empty()) {
                    small { class: "pcb-assignment-issue", "{issue}" }
                }
            }
            if item.ready {
                div { class: "pcb-assignment-ready",
                    "Ready"
                    if !item.choices.is_empty() {
                        button {
                            r#type: "button",
                            aria_expanded: "{expanded}",
                            aria_label: "Change record for {name}",
                            onclick: move |_| {
                                let mut next = draft.write();
                                if !next.expanded.remove(&toggle) { next.expanded.insert(toggle.clone()); }
                            },
                            if expanded { "Hide" } else { "Change…" }
                        }
                    }
                }
            } else {
                button {
                    r#type: "button",
                    aria_label: "Choose footprint {name}",
                    title: "Choose a KiCad .kicad_mod file",
                    onclick: move |_| send.call(WizardCommand::Footprint { name: toggle.clone() }),
                    "Choose…"
                }
            }
            if (!item.ready || expanded) && !item.choices.is_empty() {
                div { class: "pcb-record",
                    select {
                        aria_label: "FPL record for {name}",
                        value: "{value}",
                        title: selected.map(|choice| choice.label.clone()),
                        onchange: move |event| {
                            let current = model.peek();
                            let option = event.value().parse::<usize>().ok().and_then(|index| {
                                current.view.footprints.iter().find(|f| f.name == choose)?
                                    .choices.iter().find(|choice| choice.id == index)
                            });
                            let mut next = draft.write();
                            if let Some(choice) = option {
                                next.picked.insert(choose.clone(), choice.clone());
                            } else {
                                next.picked.remove(&choose);
                            }
                        },
                        option { value: "", selected: id.is_none(), "Select an FPL record…" }
                        for choice in &item.choices {
                            option {
                                value: "{choice.id}",
                                selected: id == Some(choice.id),
                                "{choice.label}"
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        aria_label: "Use record for {name}",
                        disabled: id.is_none(),
                        onclick: move |_| if let Some(id) = id {
                            send.call(WizardCommand::SelectFootprint { name: apply.clone(), id });
                        },
                        "Use record"
                    }
                }
            }
        }
    }
}
