use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

const PAGE_SIZE: usize = 100;

#[derive(Deserialize, Serialize)]
struct Library {
    name: String,
    revision: u64,
    count: usize,
    #[serde(default)]
    edited: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct Row {
    id: u64,
    name: String,
    library: String,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize, Serialize)]
struct Page {
    rows: Vec<Row>,
    total: usize,
}

#[derive(Deserialize)]
struct Change {
    name: String,
    id: Option<u64>,
}

#[derive(Deserialize)]
enum InventoryEvent {
    Configure { active: bool, group: String },
    Reload(Option<Change>),
    Libraries(Vec<Library>),
    Failed(String),
    Results(Page),
    SearchFailed(String),
    Select(Option<u64>),
    Reset(usize),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InventoryResponse<'a> {
    libraries: &'a [Library],
    library: Option<&'a Library>,
    target: Option<&'a Library>,
    selected: Option<&'a Row>,
    page: Option<&'a Page>,
    offset: usize,
    error: &'a str,
    pending: bool,
    load: Option<usize>,
    search: Option<&'a str>,
    change_group: Option<String>,
}

// The browser also uses this state to paginate its built-in model catalogue.
#[wasm_bindgen]
#[derive(Default)]
pub struct SymbolInventory {
    libraries: Vec<Library>,
    group: String,
    active: bool,
    change: Option<Change>,
    generation: usize,
    loading: bool,
    error: String,
    search_error: String,
    offset: usize,
    page: Option<Page>,
    selected: Option<u64>,
}

#[wasm_bindgen]
impl SymbolInventory {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dispatch(&mut self, input: &str) -> Result<String, JsError> {
        let change_group = self.apply(serde_json::from_str(input)?);
        Ok(serde_json::to_string(&self.response(change_group))?)
    }
}

impl SymbolInventory {
    fn reset(&mut self, offset: usize) {
        self.offset = offset;
        self.page = None;
        self.selected = None;
        self.search_error.clear();
    }

    fn refresh(&mut self) {
        self.reset(0);
        self.error.clear();
        self.generation += 1;
        self.loading = self.active;
    }

    fn apply(&mut self, event: InventoryEvent) -> Option<String> {
        match event {
            InventoryEvent::Configure { active, group } => {
                self.group = group;
                if self.active != active {
                    self.active = active;
                    self.refresh();
                }
            }
            InventoryEvent::Reload(change) => {
                self.libraries.clear();
                self.refresh();
                self.group = change
                    .as_ref()
                    .map_or_else(|| "*".into(), |entry| format!("library:{}", entry.name));
                self.change = change;
                return Some(self.group.clone());
            }
            InventoryEvent::Libraries(items) => {
                self.loading = false;
                self.libraries = items;
                if let Some(Change { name, id: Some(id) }) = self.change.take()
                    && let Some(library) = self.library(&name)
                    && let Some(index) = id
                        .checked_sub(library.revision)
                        .and_then(|v| usize::try_from(v).ok())
                    && index < library.count
                {
                    // Symbol ids in an unfiltered library are contiguous from its revision.
                    self.offset = index / PAGE_SIZE * PAGE_SIZE;
                    self.selected = Some(id);
                }
                if let Some(name) = self.group.strip_prefix("library:")
                    && self.library(name).is_none()
                {
                    self.group = "*".into();
                    return Some(self.group.clone());
                }
            }
            InventoryEvent::Failed(error) => {
                self.error = error;
                self.loading = false;
                self.change = None;
            }
            InventoryEvent::Results(page) => self.page = Some(page),
            InventoryEvent::SearchFailed(error) => self.search_error = error,
            InventoryEvent::Select(id) => self.selected = id,
            InventoryEvent::Reset(offset) => self.reset(offset),
        }
        None
    }

    fn library(&self, name: &str) -> Option<&Library> {
        self.libraries.iter().find(|item| item.name == name)
    }

    fn response(&self, change_group: Option<String>) -> InventoryResponse<'_> {
        let library = self
            .group
            .strip_prefix("library:")
            .and_then(|name| self.library(name));
        let selected = self
            .page
            .as_ref()
            .and_then(|page| page.rows.iter().find(|row| Some(row.id) == self.selected));
        let target = library.or_else(|| selected.and_then(|row| self.library(&row.library)));
        let search = self.active
            && !self.libraries.is_empty()
            && (library.is_some() || matches!(self.group.as_str(), "" | "*"));
        let error = if self.error.is_empty() {
            &self.search_error
        } else {
            &self.error
        };
        InventoryResponse {
            libraries: &self.libraries,
            library,
            target,
            selected,
            page: self.page.as_ref(),
            offset: self.offset,
            pending: error.is_empty() && (self.loading || (search && self.page.is_none())),
            error,
            load: self.loading.then_some(self.generation),
            search: (search && !self.loading)
                .then(|| library.map_or("", |item| item.name.as_str())),
            change_group,
        }
    }
}

#[derive(Deserialize)]
struct Rows {
    rows: Vec<Row>,
    selected: Option<u64>,
}

#[derive(Clone, Serialize)]
enum RowCommand {
    Choose(u64),
    Scroll,
}

crate::instrument_view!(ImportedRows, Rows, RowCommand, rows);

fn rows(view: &Rows, send: Callback<RowCommand>) -> Element {
    use_effect(use_reactive((&view.selected,), move |(selected,)| {
        if selected.is_some() {
            send.call(RowCommand::Scroll);
        }
    }));
    rsx! {
        for row in &view.rows {
            {row_button(row, view.selected == Some(row.id), send)}
        }
    }
}

fn row_button(row: &Row, selected: bool, send: Callback<RowCommand>) -> Element {
    let id = row.id;
    rsx! {
        button {
            key: "{id}",
            "aria-pressed": selected,
            onclick: move |_| send.call(RowCommand::Choose(id)),
            div { "data-rsx-slot": "circuit" }
            span {
                strong { "{row.name}" }
                small { "{row.library}" }
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    saved: usize,
    models: usize,
    offset: usize,
    built_in: usize,
}

#[derive(Clone, Serialize)]
struct PageCommand {
    offset: usize,
}

crate::instrument_view!(ImportedPages, Totals, PageCommand, pages);

fn pages(view: &Totals, send: Callback<PageCommand>) -> Element {
    let Totals {
        saved,
        models,
        offset,
        built_in,
    } = *view;
    // The catalogues paginate independently. Built-ins appear only once.
    let through = |count| built_in + saved.min(count) + models.min(count);
    let next = offset + PAGE_SIZE;
    let start = if offset == 0 { 1 } else { through(offset) + 1 };
    let end = through(next);
    let total = built_in + saved + models;
    rsx! {
        div {
            class: "model-pages",
            button {
                "aria-label": "Previous components",
                disabled: offset == 0,
                onclick: move |_| send.call(PageCommand { offset: offset.saturating_sub(PAGE_SIZE) }),
                "‹"
            }
            span {
                role: "status",
                "{start}–{end} of {total}"
            }
            button {
                "aria-label": "Next components",
                disabled: next >= saved.max(models),
                onclick: move |_| send.call(PageCommand { offset: next }),
                "›"
            }
        }
    }
}

#[derive(Deserialize)]
struct Field {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct Footprint {
    caption: String,
    #[serde(rename = "libraryDefault")]
    library_default: String,
    blocked: bool,
    busy: bool,
}

#[derive(Deserialize)]
struct Placement {
    mechanical: bool,
    supported: bool,
    package: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Symbol {
    available: bool,
    can_place: bool,
    library: Option<String>,
    format: Option<String>,
    pin_count: usize,
    name: String,
    fields: Vec<Field>,
    options: Vec<(usize, Vec<usize>)>,
    styles: Vec<String>,
    footprint: Footprint,
    placement: Placement,
    mechanical_hint: String,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
struct Selection {
    unit: usize,
    style: usize,
}

impl Symbol {
    fn styles_for(&self, unit: usize) -> &[usize] {
        self.options
            .iter()
            .find(|(number, _)| *number == unit)
            .map_or(&[], |(_, styles)| styles.as_slice())
    }

    fn select(&self, unit: usize, style: usize) -> Selection {
        let options = self.styles_for(unit);
        let style = if options.contains(&style) {
            style
        } else {
            options.first().copied().unwrap_or(1)
        };
        Selection { unit, style }
    }

    fn metadata(&self, choice: Selection) -> Vec<(String, String)> {
        let mut rows = vec![
            (
                "Library".into(),
                self.library.as_deref().unwrap_or("—").into(),
            ),
            ("Name".into(), self.name.clone()),
            ("Unit".into(), choice.unit.to_string()),
        ];
        if let Some(style) = self
            .styles
            .get(choice.style - 1)
            .filter(|name| !name.is_empty())
        {
            rows.push(("Body style".into(), style.clone()));
        }
        rows.push(("Footprint".into(), self.footprint.caption.clone()));
        if !self.placement.mechanical && !self.footprint.library_default.is_empty() {
            rows.push((
                "Library footprint".into(),
                self.footprint.library_default.clone(),
            ));
        }
        for Field { name, value } in &self.fields {
            if name.eq_ignore_ascii_case("footprint")
                || matches!(name.as_str(), "TIARA_Bonds" | "TIARA_PackageBonds")
                || matches!(value.as_str(), "" | "~")
            {
                continue;
            }
            let title = if name == "Reference" {
                "Library reference"
            } else {
                name
            };
            rows.push((title.to_owned(), value.clone()));
        }
        rows
    }

    fn advice(&self) -> Option<&str> {
        if self.format.as_deref() == Some("tld") && self.pin_count == 0 {
            Some("No matching DDB symbol. This catalogue record is available for inspection only.")
        } else if !self.can_place {
            Some("Open an editable TIARA draft to place symbols.")
        } else if !self.placement.supported {
            Some("Preview only. Inspect the pins for details.")
        } else if self.placement.mechanical {
            Some(&self.mechanical_hint)
        } else if self.placement.package {
            Some("Place starts a new package. Use Inspect to choose an existing package.")
        } else {
            None
        }
    }
}

#[derive(Clone, Serialize)]
enum PreviewCommand {
    Choose(Selection),
    Metadata(Vec<(String, String)>),
    Place(Selection),
    Inspect(Selection),
}

crate::instrument_view!(ImportedPreview, Symbol, PreviewCommand, preview);

fn preview(view: &Symbol, send: Callback<PreviewCommand>) -> Element {
    let mut selected = use_signal(|| view.select(view.options.first().map_or(1, |pair| pair.0), 0));
    let choice = selected();
    let options = view.styles_for(choice.unit);
    let metadata = view.metadata(choice);
    use_effect(use_reactive((&metadata,), move |(rows,)| {
        send.call(PreviewCommand::Metadata(rows));
    }));
    let units: Vec<_> = view
        .options
        .iter()
        .map(|(unit, _)| view.select(*unit, choice.style))
        .collect();
    rsx! {
        section {
            class: "model-details imported-preview",
            "aria-label": "Component details",
            div {
                class: "imported-selection",
                strong { "{view.name}" }
                div { "data-rsx-slot": "drawing" }
                if view.options.len() > 1 {
                    label {
                        class: "library-filter",
                        "Unit"
                        select {
                            value: "{choice.unit}",
                            onchange: move |event| {
                                if let Ok(unit) = event.value().parse::<usize>()
                                    && let Some(&next) = units.iter().find(|item| item.unit == unit)
                                {
                                    selected.set(next);
                                    send.call(PreviewCommand::Choose(next));
                                }
                            },
                            for (unit, _) in &view.options {
                                option {
                                    value: "{unit}",
                                    selected: *unit == choice.unit,
                                    "{unit}"
                                }
                            }
                        }
                    }
                }
                if options.len() > 1 {
                    label {
                        class: "library-filter",
                        "Body style"
                        select {
                            value: "{choice.style}",
                            onchange: move |event| {
                                if let Ok(style) = event.value().parse() {
                                    let next = Selection { style, ..choice };
                                    selected.set(next);
                                    send.call(PreviewCommand::Choose(next));
                                }
                            },
                            for &style in options {
                                option {
                                    value: "{style}",
                                    selected: style == choice.style,
                                    "{view.styles[style - 1]}"
                                }
                            }
                        }
                    }
                }
                div { "data-rsx-slot": "footprint" }
                div { "data-rsx-slot": "metadata" }
                if let Some(message) = view.advice() { p { "{message}" } }
            }
            div {
                class: "imported-actions",
                button {
                    disabled: !view.can_place || !view.placement.supported || view.footprint.blocked,
                    onclick: move |_| send.call(PreviewCommand::Place(choice)),
                    "Place symbol"
                }
                button {
                    disabled: !view.available || view.footprint.busy,
                    onclick: move |_| send.call(PreviewCommand::Inspect(choice)),
                    "Inspect…"
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Notice {
    error: String,
}

#[derive(Clone, Serialize)]
enum NoticeCommand {}

crate::instrument_view!(ImportedNotice, Notice, NoticeCommand, notice);

fn notice(view: &Notice, _: Callback<NoticeCommand>) -> Element {
    let loading = view.error.is_empty();
    rsx! {
        p {
            class: "library-message",
            role: if loading { "status" } else { "alert" },
            if loading { "Loading symbol…" } else { "{view.error}" }
        }
    }
}
